use crate::fs::bitmap::bgra_from_hbitmap;
use crate::fs::enumerate::FileStamp;
use crate::fs::file_op::Wake;
use crate::fs::thumbnail::ThumbnailCache;
use gpui::RenderImage;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use windows::Win32::Graphics::Gdi::{DeleteObject, HBITMAP};
use windows::Win32::UI::Controls::{HIMAGELIST, ILD_TRANSPARENT, ImageList_GetIcon};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};

const MAX_RETRIES_PER_KEY: u8 = 3;
const MAX_RETRIES_PER_FRAME: u8 = 2;

type Key = (isize, i32);
type Pixels = Option<(u32, u32, Vec<u8>)>;
type Channels = (Sender<Key>, Receiver<(Key, Pixels)>);

/// 시스템 이미지 리스트의 아이콘을 GPUI 이미지로 내준다 (FR-5).
/// 셸 호출(`ImageList_GetIcon`·GDI 읽기)은 전용 워커가 하고, 화면 스레드는 결과로 이미지만 만든다
pub struct IconImages {
    by_key: HashMap<Key, Option<Arc<RenderImage>>>,
    pending: HashSet<Key>,
    retries: HashMap<Key, u8>,
    channels: Option<Channels>,
    wake: Wake,
    requests_sent: usize,
    retried_this_frame: u8,
    deferred: bool,
}

impl IconImages {
    pub fn new(wake: Wake) -> IconImages {
        IconImages {
            by_key: HashMap::new(),
            pending: HashSet::new(),
            retries: HashMap::new(),
            channels: None,
            wake,
            requests_sent: 0,
            retried_this_frame: 0,
            deferred: false,
        }
    }

    /// 그 아이콘의 이미지 — 아직 없으면 워커에 청하고 `None`(그 자리는 아이콘 없이 그린다)
    pub fn get(&mut self, himl: HIMAGELIST, index: i32) -> Option<Arc<RenderImage>> {
        let key = (himl.0, index);
        if index < 0 || self.pending.contains(&key) {
            return None;
        }
        match self.by_key.get(&key) {
            Some(Some(image)) => return Some(image.clone()),
            Some(None) => {
                let tried = self.retries.entry(key).or_insert(0);
                if *tried >= MAX_RETRIES_PER_KEY {
                    return None;
                }
                if self.retried_this_frame >= MAX_RETRIES_PER_FRAME {
                    self.deferred = true;
                    return None;
                }
                *tried += 1;
                self.retried_this_frame += 1;
            }
            None => {}
        }
        if self.channels.is_none() {
            self.channels = spawn_converter(self.wake.clone());
        }
        if let Some((requests, _)) = &self.channels
            && requests.send(key).is_ok()
        {
            self.requests_sent += 1;
            self.pending.insert(key);
        }
        None
    }

    /// 워커가 끝낸 것을 거둔다 — 새로 받은 것이 있으면 참
    pub fn pump(&mut self) -> bool {
        let Some((_, results)) = &self.channels else {
            return false;
        };
        let mut got = Vec::new();
        let mut lost = false;
        loop {
            match results.try_recv() {
                Ok(result) => got.push(result),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    lost = true;
                    break;
                }
            }
        }
        if lost {
            self.channels = None;
            self.pending.clear();
        }
        let any = !got.is_empty();
        for (key, pixels) in got {
            self.pending.remove(&key);
            let image = pixels.and_then(|(w, h, bgra)| render_image(w, h, bgra));
            if image.is_some() {
                self.retries.remove(&key);
            }
            self.by_key.insert(key, image);
        }
        any
    }

    pub fn has_pending(&self) -> bool {
        !self.pending.is_empty()
    }

    pub fn begin_frame(&mut self) {
        self.retried_this_frame = 0;
        self.deferred = false;
    }

    pub fn retry_deferred(&self) -> bool {
        self.deferred
    }
}

fn spawn_converter(wake: Wake) -> Option<Channels> {
    let (request_tx, request_rx) = channel::<Key>();
    let (result_tx, result_rx) = channel();
    std::thread::Builder::new()
        .name("icon-image".into())
        .spawn(move || {
            for (himl, index) in request_rx {
                let pixels = icon_pixels(HIMAGELIST(himl), index);
                if result_tx.send(((himl, index), pixels)).is_err() {
                    break;
                }
                wake();
            }
        })
        .ok()?;
    Some((request_tx, result_rx))
}

fn icon_pixels(himl: HIMAGELIST, index: i32) -> Pixels {
    if index < 0 {
        return None;
    }
    let _guard = crate::fs::icons::shell_guard();
    // SAFETY: 이미지 리스트에서 얻은 아이콘 사본은 이 블록을 벗어나기 전에 해제한다
    unsafe {
        let hicon = ImageList_GetIcon(himl, index, ILD_TRANSPARENT);
        if hicon.is_invalid() {
            return None;
        }
        let pixels = hicon_pixels(hicon);
        let _ = DestroyIcon(hicon);
        pixels
    }
}

/// # Safety
/// 유효한 HICON 에만 부른다 — 얻은 GDI 개체는 이 함수에서 해제한다
unsafe fn hicon_pixels(hicon: HICON) -> Pixels {
    // SAFETY: 호출부가 유효한 HICON 을 넘긴다. GetIconInfo 가 준 비트맵 사본은 여기서 지운다
    unsafe {
        let mut info = ICONINFO::default();
        GetIconInfo(hicon, &mut info).ok()?;
        let result = color_bitmap_pixels(info.hbmColor);
        if !info.hbmColor.is_invalid() {
            let _ = DeleteObject(info.hbmColor.into());
        }
        if !info.hbmMask.is_invalid() {
            let _ = DeleteObject(info.hbmMask.into());
        }
        result
    }
}

fn color_bitmap_pixels(hbm: HBITMAP) -> Pixels {
    let (width, height, pixels) = bgra_from_hbitmap(hbm)?;
    Some((width as u32, height as u32, straight_bgra(pixels)))
}

/// GDI 가 준 BGRA 를 GPUI 이미지 바이트(BGRA, 스트레이트 알파)로 고른다.
/// 알파를 쓰지 않는 비트맵은 통째로 불투명으로 되살린다 — 픽셀마다 판정하면 진짜 투명한 자리까지 메운다
pub fn straight_bgra(mut pixels: Vec<u8>) -> Vec<u8> {
    let opaque_bitmap = pixels.as_chunks::<4>().0.iter().all(|px| px[3] == 0);
    for px in pixels.as_chunks_mut::<4>().0.iter_mut() {
        let a = px[3];
        if opaque_bitmap {
            px[3] = 255;
            continue;
        }
        if a == 0 {
            px.copy_from_slice(&[0, 0, 0, 0]);
            continue;
        }
        let unmul = |c: u8| ((c as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8;
        px[0] = unmul(px[0]);
        px[1] = unmul(px[1]);
        px[2] = unmul(px[2]);
    }
    pixels
}

#[derive(Default)]
pub struct ThumbImages {
    by_path: HashMap<PathBuf, (FileStamp, Arc<RenderImage>)>,
}

impl ThumbImages {
    pub fn get(&mut self, path: &Path, cache: &ThumbnailCache) -> Option<Arc<RenderImage>> {
        let (Some(stamp), Some(pixels)) = (cache.stamp_of(path), cache.peek(path)) else {
            self.by_path.remove(path);
            return None;
        };
        if let Some((held, image)) = self.by_path.get(path)
            && *held == stamp
        {
            return Some(image.clone());
        }
        let image = thumbnail_image(pixels)?;
        self.by_path
            .insert(path.to_path_buf(), (stamp, image.clone()));
        Some(image)
    }

    pub fn sync(&mut self, cache: &ThumbnailCache) {
        self.by_path.retain(|path, _| cache.has_image(path));
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.by_path.len()
    }
}

pub fn gdi_image(width: i32, height: i32, bgra: Vec<u8>) -> Option<Arc<RenderImage>> {
    if width <= 0 || height <= 0 {
        return None;
    }
    render_image(width as u32, height as u32, straight_bgra(bgra))
}

pub fn thumbnail_image(pixels: &crate::fs::thumbnail::ThumbnailImage) -> Option<Arc<RenderImage>> {
    let bgra = pixels
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|[r, g, b, a]| [*b, *g, *r, *a])
        .collect();
    render_image(pixels.width as u32, pixels.height as u32, bgra)
}

fn render_image(width: u32, height: u32, bgra: Vec<u8>) -> Option<Arc<RenderImage>> {
    let buffer = image::RgbaImage::from_raw(width, height, bgra)?;
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn images() -> IconImages {
        IconImages::new(Arc::new(|| {}))
    }

    fn settle(images: &mut IconImages, index: i32, ok: bool) {
        let key = (0, index);
        images.pending.remove(&key);
        let image = ok.then(|| render_image(1, 1, vec![0, 0, 0, 255])).flatten();
        images.by_key.insert(key, image);
    }

    #[test]
    fn 한_번_실패한_아이콘도_다음_프레임에_다시_시도한다() {
        let mut images = images();
        settle(&mut images, 3, false);
        images.begin_frame();
        assert!(images.get(HIMAGELIST(0), 3).is_none());
        assert_eq!(
            images.requests_sent, 1,
            "실패한 아이콘을 다시 청하지 않았다"
        );
    }

    #[test]
    fn 늘_실패하는_아이콘은_세_번_뒤_재시도를_멈춘다() {
        let mut images = images();
        settle(&mut images, 3, false);
        for _ in 0..6 {
            images.begin_frame();
            images.get(HIMAGELIST(0), 3);
            settle(&mut images, 3, false);
        }
        assert_eq!(images.requests_sent, usize::from(MAX_RETRIES_PER_KEY));
    }

    #[test]
    fn 성공한_아이콘은_다시_변환하지_않는다() {
        let mut images = images();
        settle(&mut images, 3, true);
        images.begin_frame();
        assert!(images.get(HIMAGELIST(0), 3).is_some());
        assert_eq!(images.requests_sent, 0);
    }

    #[test]
    fn 재시도는_프레임당_두_번까지만_한다() {
        let mut images = images();
        for index in 1..=4 {
            settle(&mut images, index, false);
        }
        images.begin_frame();
        for index in 1..=4 {
            images.get(HIMAGELIST(0), index);
        }
        assert_eq!(
            images.requests_sent, 2,
            "한 프레임에 재시도를 너무 많이 했다"
        );
        assert!(
            images.retry_deferred(),
            "밀린 재시도가 다음 프레임을 청하지 않는다"
        );
        images.begin_frame();
        for index in 1..=4 {
            images.get(HIMAGELIST(0), index);
        }
        assert_eq!(
            images.requests_sent, 4,
            "다음 프레임에 남은 재시도를 하지 않았다"
        );
    }

    #[test]
    fn 재시도가_처음_보는_아이콘을_굶기지_않는다() {
        let mut images = images();
        for index in 1..=3 {
            settle(&mut images, index, false);
        }
        images.begin_frame();
        for index in 1..=3 {
            images.get(HIMAGELIST(0), index);
        }
        images.get(HIMAGELIST(0), 9);
        assert!(
            images.pending.contains(&(0, 9)),
            "재시도에 밀려 처음 보는 아이콘을 청하지 않았다"
        );
    }

    fn cache_with(path: &Path, stamp: FileStamp) -> ThumbnailCache {
        let mut cache = ThumbnailCache::new();
        accept(&mut cache, path, stamp);
        cache
    }

    fn accept(cache: &mut ThumbnailCache, path: &Path, stamp: FileStamp) {
        cache.accept_for_test_stamped(
            path.to_path_buf(),
            stamp,
            Some(crate::fs::thumbnail::ThumbnailImage {
                width: 2,
                height: 2,
                rgba: vec![255; 16],
            }),
        );
    }

    #[test]
    fn 같은_썸네일을_두_번_올리지_않는다() {
        let path = Path::new(r"C:\사진.jpg");
        let cache = cache_with(path, FileStamp::default());
        let mut thumbs = ThumbImages::default();
        let first = thumbs.get(path, &cache).expect("그림이 없다");
        let second = thumbs.get(path, &cache).expect("그림이 없다");
        assert!(Arc::ptr_eq(&first, &second), "같은 그림을 다시 만들었다");
    }

    #[test]
    fn 같은_경로의_그림이_바뀌면_텍스처도_다시_올린다() {
        let path = Path::new(r"C:\사진.jpg");
        let mut cache = cache_with(path, FileStamp::default());
        let mut thumbs = ThumbImages::default();
        let old = thumbs.get(path, &cache).expect("그림이 없다");
        accept(
            &mut cache,
            path,
            FileStamp {
                size: 9,
                modified: 9,
            },
        );
        let new = thumbs.get(path, &cache).expect("그림이 없다");
        assert!(!Arc::ptr_eq(&old, &new), "내용이 바뀌었는데 옛 그림을 썼다");
    }

    #[test]
    fn 픽셀이_축출되면_텍스처도_버린다() {
        let path = Path::new(r"C:\사진.jpg");
        let mut cache = cache_with(path, FileStamp::default());
        let mut thumbs = ThumbImages::default();
        assert!(thumbs.get(path, &cache).is_some());
        cache.clear();
        thumbs.sync(&cache);
        assert_eq!(thumbs.len(), 0, "픽셀이 사라졌는데 그림이 남았다");
        assert!(thumbs.get(path, &cache).is_none());
    }

    #[test]
    fn 처음_보는_아이콘은_워커에_청하고_그_자리에서_변환하지_않는다() {
        let mut images = images();
        assert!(images.get(HIMAGELIST(0), 3).is_none());
        assert_eq!(images.requests_sent, 1);
        assert!(images.has_pending());
        assert!(images.get(HIMAGELIST(0), 3).is_none());
        assert_eq!(images.requests_sent, 1, "기다리는 동안 다시 청하지 않는다");
    }

    #[test]
    fn 음수_인덱스는_청하지_않는다() {
        let mut images = images();
        assert!(images.get(HIMAGELIST(0), -1).is_none());
        assert_eq!(images.requests_sent, 0);
    }

    #[test]
    fn 알파를_안_쓰는_비트맵은_불투명으로_되살린다() {
        assert_eq!(straight_bgra(vec![10, 20, 30, 0]), vec![10, 20, 30, 255]);
        assert_eq!(
            straight_bgra(vec![10, 20, 30, 0, 50, 50, 50, 128]),
            vec![0, 0, 0, 0, 100, 100, 100, 128]
        );
    }
}
