use super::*;
use eframe::egui;

/// (이미지 리스트, 인덱스) → egui 텍스처 캐시.
/// 같은 확장자 행이 수천 개여도 텍스처는 아이콘 종류 수만큼만 만들어진다.
///
/// **키에 이미지 리스트를 포함한다** — 아이콘 인덱스는 크기와 무관하게 같은 체계라
/// 인덱스만 키로 쓰면 16px 텍스처가 256px 자리에 그대로 나온다(그 반대도 마찬가지).
/// 보기 모드마다 다른 크기를 쓰므로 이 구분이 없으면 모드를 바꿔도 아이콘 크기가 안 바뀐다
pub struct IconTextures {
    pub(super) by_key: HashMap<(isize, i32), Option<egui::TextureHandle>>,
    /// 이번 프레임에 만든 수 — 한 프레임에 몰리면 렌더가 수 초 멈춘다(PoC 실측 3096ms)
    pub(super) created_this_frame: usize,
    /// 이번 프레임에 **다시** 시도한 수 — 처음 보는 아이콘의 몫과 따로 센다
    pub(super) retried_this_frame: usize,
    /// 이번 프레임에 변환을 시도한 수(성공·실패·재시도 모두) — 첫 시도는 시간 예산과 무관하다
    pub(super) attempted_this_frame: usize,
    /// 이번 프레임의 변환에 쓴 시간 — `MAX_NEW_TEXTURE_TIME`과 견준다
    pub(super) spent_this_frame: Duration,
    /// 실패한 인덱스별 재시도 횟수. 성공하면 지운다 — 늘 실패하는 자리를 키당 상한으로 끊는다
    pub(super) retries: HashMap<(isize, i32), u8>,
    /// 변환을 어디서 하는가 — 앱은 워커, 다른 모듈의 시험 하네스는 그 자리
    pub(super) converter: Converter,
    /// 워커에 맡기고 아직 텍스처로 올리지 않은 키 — 같은 키를 두 번 맡기지 않는다
    pub(super) pending: HashSet<(isize, i32)>,
    /// 워커가 돌려줬으나 이번 프레임 예산에 밀려 아직 올리지 못한 결과
    pub(super) ready: VecDeque<((isize, i32), Option<egui::ColorImage>)>,
    /// 워커에 맡긴 횟수 — 대기 중 재요청이 없는지 시험이 본다
    #[cfg(test)]
    pub(super) requests_sent: usize,
}

/// 아이콘 변환(HICON → RGBA)을 어디서 하는가.
///
/// **UI 스레드에서 하지 않는 것이 기본이다** — 새 아이콘 변환 한 번이 20~115ms 걸렸다
/// (2026-09-28 실측, 첫 호출·처음 보는 exe 아이콘). 워커는 처음 맡길 때 띄우고, 띄우지 못했거나
/// 사라지면 그 자리 변환으로 돌아간다 — 아이콘이 영영 비는 것보다 느린 편이 낫다
pub(super) enum Converter {
    /// 그 자리에서 변환한다 — 시험 하네스와 워커를 쓸 수 없을 때
    Inline,
    NotStarted,
    Running(ConvertChannels),
}

/// 변환 워커와 잇는 통로 — `HIMAGELIST`는 `isize`로 넘긴다(시스템 이미지 리스트는 프로세스 전역이다)
pub(super) struct ConvertChannels {
    requests: Sender<(isize, i32)>,
    results: Receiver<((isize, i32), Option<egui::ColorImage>)>,
}

/// 아이콘·썸네일 텍스처 옵션 — **밉맵을 함께 만든다**.
///
/// 이 그림들은 늘 줄여 그린다(예: 256px 점보 아이콘 → 큰 아이콘 보기의 96px).
/// 밉맵이 없으면 축소가 원본 텍셀 넷만 섞어 계단·모아레가 남는다(화면에서 "자글자글"하게
/// 보이던 원인). 밉맵을 만들어 두면 셸이 그러듯 여러 단계를 거쳐 부드럽게 줄어든다.
/// 실제로 만드는 것은 glow 백엔드다(`egui_glow`의 `generate_mipmap`) — 이 앱의 백엔드가 그것이다
pub(super) const IMAGE_TEXTURE: egui::TextureOptions = egui::TextureOptions {
    magnification: egui::TextureFilter::Linear,
    minification: egui::TextureFilter::Linear,
    wrap_mode: egui::TextureWrapMode::ClampToEdge,
    mipmap_mode: Some(egui::TextureFilter::Linear),
};

impl Default for IconTextures {
    fn default() -> IconTextures {
        IconTextures::new()
    }
}

impl IconTextures {
    pub fn new() -> IconTextures {
        IconTextures {
            by_key: HashMap::new(),
            created_this_frame: 0,
            retried_this_frame: 0,
            attempted_this_frame: 0,
            spent_this_frame: Duration::ZERO,
            retries: HashMap::new(),
            converter: Converter::NotStarted,
            pending: HashSet::new(),
            ready: VecDeque::new(),
            #[cfg(test)]
            requests_sent: 0,
        }
    }

    /// 시험 하네스용 — 변환을 그 자리에서 한다. 트리·목록 그리기를 재는 시험이 프레임 반복을
    /// 스레드 타이밍에 기대지 않게 한다
    #[cfg(test)]
    pub fn inline() -> IconTextures {
        IconTextures {
            converter: Converter::Inline,
            ..IconTextures::new()
        }
    }

    /// 워커가 변환 중인 아이콘이 남았는가 — 앱이 다시 그릴지 정하는 데 쓴다
    pub fn has_pending(&self) -> bool {
        !self.pending.is_empty()
    }

    /// 워커에 맡긴 변환 수 — 대기 중 같은 키를 다시 맡기지 않는지 시험이 본다
    #[cfg(test)]
    pub(super) fn requests_sent(&self) -> usize {
        self.requests_sent
    }

    /// 프레임 시작 시 호출 — 프레임당 생성·재시도 상한을 초기화한다.
    /// `retries`는 **키의 이력**이라 프레임 경계로 지우지 않는다
    pub fn begin_frame(&mut self) {
        self.created_this_frame = 0;
        self.retried_this_frame = 0;
        self.attempted_this_frame = 0;
        self.spent_this_frame = Duration::ZERO;
    }

    /// 인덱스에 해당하는 텍스처.
    ///
    /// **한 번 실패한 인덱스도 다시 시도한다** — 셸 경합 같은 일시적 실패가 영구가 되지
    /// 않게 하기 위함이다. 재시도는 둘로 제한한다: 프레임당 `MAX_FAILED_RETRIES_PER_FRAME`회
    /// (처음 보는 아이콘의 몫을 잠식하지 않게) · 키당 `MAX_RETRIES_PER_KEY`회(늘 실패하는
    /// 자리가 그 예산을 영구 점유하지 않게). 그래서 실패 키가 여럿이면 한 프레임에는 앞쪽
    /// 몇 개만 차례가 오지만, 앞쪽이 키 상한으로 비켜 주므로 뒤쪽도 몇 프레임 뒤 차례를 받는다
    pub fn get(
        &mut self,
        ctx: &egui::Context,
        himl: HIMAGELIST,
        index: i32,
    ) -> Option<&egui::TextureHandle> {
        let key = (himl.0, index);
        self.collect_results();
        self.upload_ready(ctx);
        // 워커가 변환 중인 키는 처음 보는 것도 실패한 것도 아니다 — 다시 맡기지 않는다
        let waiting = self.pending.contains(&key);
        let entry = self.by_key.get(&key);
        let unseen = entry.is_none() && !waiting;
        let known_failure = matches!(entry, Some(None)) && !waiting;

        if unseen {
            // 상한(개수·시간)을 넘으면 이번 프레임에는 만들지 않는다 — 캐시에 넣지도 않으므로
            // 다음 프레임에 재시도된다. 그 프레임의 첫 시도는 시간 예산과 무관하다
            let within_time =
                self.attempted_this_frame == 0 || self.spent_this_frame < MAX_NEW_TEXTURE_TIME;
            if self.created_this_frame < MAX_NEW_TEXTURES_PER_FRAME && within_time {
                self.convert_into(ctx, himl, index, key);
            }
        } else if known_failure {
            let tried = self.retries.get(&key).copied().unwrap_or(0);
            if tried < MAX_RETRIES_PER_KEY && self.retried_this_frame < MAX_FAILED_RETRIES_PER_FRAME
            {
                self.retried_this_frame += 1;
                self.retries.insert(key, tried + 1);
                self.convert_into(ctx, himl, index, key);
            }
        }
        self.by_key.get(&key).and_then(|h| h.as_ref())
    }

    /// 변환을 맡기거나(워커) 그 자리에서 한다.
    ///
    /// 음수 인덱스는 셸에 닿기 전에 실패하므로 워커를 거치지 않는다. 워커를 띄우지 못하면
    /// 그 자리 변환으로 돌아간다
    pub(super) fn convert_into(
        &mut self,
        ctx: &egui::Context,
        himl: HIMAGELIST,
        index: i32,
        key: (isize, i32),
    ) {
        if index >= 0 && self.dispatch(key) {
            return;
        }
        let started = Instant::now();
        let image = icon_to_image(himl, index);
        self.store(ctx, key, image, started);
    }

    /// 워커에 맡긴다 — 맡겼으면 참, 워커를 쓸 수 없으면 거짓
    pub(super) fn dispatch(&mut self, key: (isize, i32)) -> bool {
        if matches!(self.converter, Converter::NotStarted) {
            self.converter = spawn_converter().map_or(Converter::Inline, Converter::Running);
        }
        let Converter::Running(channels) = &self.converter else {
            return false;
        };
        if channels.requests.send(key).is_err() {
            self.converter = Converter::Inline;
            return false;
        }
        #[cfg(test)]
        {
            self.requests_sent += 1;
        }
        self.pending.insert(key);
        true
    }

    /// 워커가 돌려준 결과를 받아 둔다 — 올리는 것은 `upload_ready`가 예산 안에서 한다.
    ///
    /// 워커가 사라졌으면(채널 끊김) 받지 못한 키의 대기를 풀고 그 자리 변환으로 돌아간다 —
    /// 남겨 두면 그 아이콘은 다시 맡겨지지도 않고 앱은 영영 다시 그리기를 청한다
    pub(super) fn collect_results(&mut self) {
        let Converter::Running(channels) = &self.converter else {
            return;
        };
        let mut lost = false;
        loop {
            match channels.results.try_recv() {
                Ok(result) => self.ready.push_back(result),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    lost = true;
                    break;
                }
            }
        }
        if lost {
            self.converter = Converter::Inline;
            let ready = &self.ready;
            self.pending
                .retain(|key| ready.iter().any(|(done, _)| done == key));
        }
    }

    /// 받아 둔 결과를 텍스처로 올린다 — 처음 보는 아이콘과 같은 개수·시간 예산 안에서
    pub(super) fn upload_ready(&mut self, ctx: &egui::Context) {
        while !self.ready.is_empty()
            && self.created_this_frame < MAX_NEW_TEXTURES_PER_FRAME
            && (self.attempted_this_frame == 0 || self.spent_this_frame < MAX_NEW_TEXTURE_TIME)
        {
            let Some((key, image)) = self.ready.pop_front() else {
                break;
            };
            self.pending.remove(&key);
            self.store(ctx, key, image, Instant::now());
        }
    }

    /// 변환 결과를 캐시에 담는다 — 실패도 `None`으로 담아 다음 프레임이 재시도 대상으로 알아본다.
    /// 성공하면 텍스처를 올리고 `created_this_frame`을 올리며 재시도 이력을 지운다.
    /// 성공·실패와 무관하게 시도 수와 `started`부터 걸린 시간을 이번 프레임 몫에 더한다 —
    /// 시험 빌드의 그 자리 변환에서는 `icon_to_image`의 셸 잠금 대기도 여기 섞이지만, 첫 시도는
    /// 예산과 무관해 진행은 멈추지 않는다
    pub(super) fn store(
        &mut self,
        ctx: &egui::Context,
        key: (isize, i32),
        image: Option<egui::ColorImage>,
        started: Instant,
    ) {
        let handle = image.map(|img| {
            self.created_this_frame += 1;
            ctx.load_texture(format!("icon{}_{}", key.0, key.1), img, IMAGE_TEXTURE)
        });
        self.attempted_this_frame += 1;
        self.spent_this_frame += started.elapsed();
        if handle.is_some() {
            self.retries.remove(&key);
        }
        self.by_key.insert(key, handle);
    }
}

/// 아이콘 변환 워커를 띄운다 — 스레드를 만들지 못하면 `None`(부르는 쪽이 그 자리 변환으로 간다).
///
/// 요청 통로가 닫히면(캐시가 버려지면) 끝난다. 셸 잠금은 `icon_to_image`가 안에서 잡으므로
/// 여기서 다시 잡지 않는다(재진입 데드락 — `fs::icons::SHELL_LOCK` 주석)
pub(super) fn spawn_converter() -> Option<ConvertChannels> {
    let (request_tx, request_rx) = channel::<(isize, i32)>();
    let (result_tx, result_rx) = channel();
    std::thread::Builder::new()
        .name("icon-tex".into())
        .spawn(move || {
            for (himl, index) in request_rx {
                let image = icon_to_image(HIMAGELIST(himl), index);
                if result_tx.send(((himl, index), image)).is_err() {
                    break;
                }
            }
        })
        .ok()?;
    Some(ConvertChannels {
        requests: request_tx,
        results: result_rx,
    })
}

/// 경로별 썸네일 텍스처 (FR-24).
///
/// 픽셀은 `fs::thumbnail`이 만들고 여기서는 **텍스처로 올리기만** 한다.
/// 매 프레임 `sync`가 픽셀 캐시와 항목 집합을 맞춘다 — 픽셀이 LRU로 축출되면 그 텍스처도
/// 함께 버려야 NFR-9 상한이 GPU 쪽에서도 지켜지고, 프레임 상한에 걸려 못 올린 것도
/// 다음 프레임에 실제로 다시 시도된다
pub struct ThumbnailTextures {
    /// 올린 텍스처와 **그 픽셀을 만든 내용의 도장** — 도장이 픽셀 캐시와 다르면 다시 올린다
    pub(super) by_path: HashMap<PathBuf, (crate::fs::enumerate::FileStamp, egui::TextureHandle)>,
    pub(super) created_this_frame: usize,
}

impl Default for ThumbnailTextures {
    fn default() -> ThumbnailTextures {
        ThumbnailTextures::new()
    }
}

impl ThumbnailTextures {
    pub fn new() -> ThumbnailTextures {
        ThumbnailTextures {
            by_path: HashMap::new(),
            created_this_frame: 0,
        }
    }

    /// 픽셀 캐시와 항목 집합을 맞춘다 — 프레임마다 한 번 부른다.
    ///
    /// ① 픽셀이 사라진(축출된) 텍스처를 버리고 ② 아직 안 올라간 것을 상한까지 올린다.
    /// **`poll`이 돌려준 "방금 도착한 것"만 보면 안 된다** — 상한에 걸려 건너뛴 경로는
    /// 그 목록에 다시 나오지 않아 영영 형식 아이콘으로 남는다
    pub fn sync(&mut self, ctx: &egui::Context, cache: &ThumbnailCache) {
        self.created_this_frame = 0;
        // 픽셀이 축출된 텍스처는 GPU에서도 놓는다 (NFR-9)
        self.by_path.retain(|path, _| cache.has_image(path));
        for path in cache.ready_paths() {
            if self.created_this_frame >= MAX_NEW_THUMBS_PER_FRAME {
                break;
            }
            let Some(stamp) = cache.stamp_of(&path) else {
                continue;
            };
            // **같은 도장으로 이미 올라가 있으면 건너뛴다.** 도장이 다르면 같은 이름의 파일이 새
            // 내용으로 바뀐 것이라 갈아 올린다 — 이번 프레임 상한에 걸리면 다음 프레임까지 옛
            // 텍스처가 남는다(형식 아이콘으로 떨어지지 않는다)
            if self
                .by_path
                .get(&path)
                .is_some_and(|(held, _)| *held == stamp)
            {
                continue;
            }
            if let Some(image) = cache.peek(&path) {
                self.upload(ctx, &path, stamp, image);
            }
        }
    }

    /// 준비된 썸네일을 텍스처로 올린다 — 같은 경로의 옛 텍스처는 갈아 끼운다
    pub(super) fn upload(
        &mut self,
        ctx: &egui::Context,
        path: &Path,
        stamp: crate::fs::enumerate::FileStamp,
        image: &ThumbnailImage,
    ) {
        let color =
            egui::ColorImage::from_rgba_unmultiplied([image.width, image.height], &image.rgba);
        let handle = ctx.load_texture(
            format!("thumb{}", path.to_string_lossy()),
            color,
            IMAGE_TEXTURE,
        );
        self.created_this_frame += 1;
        self.by_path.insert(path.to_path_buf(), (stamp, handle));
    }

    pub fn get(&self, path: &Path) -> Option<&egui::TextureHandle> {
        self.by_path.get(path).map(|(_, handle)| handle)
    }

    /// 폴더를 떠날 때 — 픽셀 캐시와 함께 비운다 (NFR-9)
    pub fn clear(&mut self) {
        self.by_path.clear();
    }

    /// 올라간 텍스처 수 — 상한 검증용
    pub fn len(&self) -> usize {
        self.by_path.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_path.is_empty()
    }
}

/// 이미지 리스트의 아이콘 하나를 RGBA 이미지로 변환한다.
/// 실패(잘못된 인덱스·비트맵 조회 실패 등)하면 None — 호출부는 아이콘 없이 그린다.
pub(super) fn icon_to_image(himl: HIMAGELIST, index: i32) -> Option<egui::ColorImage> {
    if index < 0 {
        return None;
    }
    // `ImageList_GetIcon`도 프로세스 전역 셸 상태를 만진다 — 조기 반환 뒤에 잡는다
    let _guard = crate::fs::icons::shell_guard();
    // 안전성: 이미지 리스트에서 아이콘 사본을 얻고, 이 함수를 벗어나기 전에 반드시 해제한다.
    // 중간 실패 경로에서도 DestroyIcon이 호출되도록 결과를 받아 마지막에 정리한다
    unsafe {
        let hicon = ImageList_GetIcon(himl, index, ILD_TRANSPARENT);
        if hicon.is_invalid() {
            return None;
        }
        let image = hicon_to_image(hicon);
        let _ = DestroyIcon(hicon);
        image
    }
}

/// HICON → RGBA. 32bpp 컬러 비트맵을 top-down으로 읽어 BGRA를 RGBA로 바꾼다.
///
/// 안전성 주의: 유효한 HICON에만 호출한다. 내부에서 얻은 GDI 개체는 모두 이 함수에서 해제한다
pub(super) unsafe fn hicon_to_image(hicon: HICON) -> Option<egui::ColorImage> {
    unsafe {
        let mut info = ICONINFO::default();
        GetIconInfo(hicon, &mut info).ok()?;
        // 마스크·컬러 비트맵은 GetIconInfo가 사본을 주므로 호출부가 해제해야 한다
        let result = color_bitmap_to_image(info.hbmColor);
        if !info.hbmColor.is_invalid() {
            let _ = DeleteObject(info.hbmColor.into());
        }
        if !info.hbmMask.is_invalid() {
            let _ = DeleteObject(info.hbmMask.into());
        }
        result
    }
}

/// 셸 아이콘의 컬러 비트맵을 egui 이미지로 바꾼다.
///
/// GDI로 픽셀을 읽는 것은 `fs::bitmap`이 하고, 뒤집기·알파 되돌리기는 아래
/// [`bgra_to_color_image`]가 한다
pub(super) fn color_bitmap_to_image(hbm: HBITMAP) -> Option<egui::ColorImage> {
    let (width, height, pixels) = bgra_from_hbitmap(hbm)?;
    Some(bgra_to_color_image(width as usize, height as usize, pixels))
}

/// GDI가 준 BGRA를 egui 이미지로 바꾼다 — **뒤집기와 알파 되돌리기**.
///
/// **셸 아이콘과 컨텍스트 메뉴 아이콘이 함께 쓴다**(`ui::shell_context_menu`) — 둘 다 셸이
/// 준 32bpp 비트맵이라 후처리가 똑같고, 각자 하면 한쪽이 알파를 잘못 다뤄 가장자리가 달라진다.
/// 이것을 `fs::bitmap`에 두지 않는 이유는 egui 타입을 돌려주기 때문이다(`fs`는 `ui`를 모른다).
///
/// **알파를 안 쓰는 비트맵은 통째로 불투명으로 되살린다** — 픽셀마다 판정하면 진짜 투명한
/// 자리까지 메워 검은 테두리가 생긴다(`fs::thumbnail`의 같은 규칙)
pub(crate) fn bgra_to_color_image(
    width: usize,
    height: usize,
    mut pixels: Vec<u8>,
) -> egui::ColorImage {
    // 알파를 쓰지 않는 비트맵인지 **바꾸기 전에** 판정한다 — 되돌린 뒤에는 알 수 없다
    let opaque_bitmap = pixels.as_chunks::<4>().0.iter().all(|px| px[3] == 0);
    for px in pixels.as_chunks_mut::<4>().0.iter_mut() {
        let (b, g, r, a) = (px[0], px[1], px[2], px[3]);
        if opaque_bitmap {
            // 알파를 안 쓰는 비트맵 — 색만 옮기고 불투명으로 둔다
            px.copy_from_slice(&[r, g, b, 255]);
            continue;
        }
        if a == 0 {
            px.copy_from_slice(&[0, 0, 0, 0]);
            continue;
        }
        // GDI는 프리멀티플라이 알파를 줄 수 있다 — 스트레이트 알파로 되돌린다
        let unmul = |c: u8| ((c as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8;
        px[0] = unmul(r);
        px[1] = unmul(g);
        px[2] = unmul(b);
        px[3] = a;
    }
    egui::ColorImage::from_rgba_unmultiplied([width, height], &pixels)
}
