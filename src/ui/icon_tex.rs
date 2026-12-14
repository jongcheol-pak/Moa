//! 시스템 아이콘 → egui 텍스처 변환 (FR-5)
//!
//! `IconCache`는 **시스템 이미지 리스트의 인덱스**만 들고 있다(ListView 전용 설계).
//! egui는 이미지 리스트를 그릴 수 없으므로 인덱스를 HICON으로 꺼내 RGBA 픽셀로 바꾼 뒤
//! 텍스처로 올린다. 변환·해제에 필요한 unsafe는 전부 이 파일에 격리한다.
use crate::fs::bitmap::bgra_from_hbitmap;
use crate::fs::thumbnail::{ThumbnailCache, ThumbnailImage};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::{Duration, Instant};
use windows::Win32::Graphics::Gdi::{DeleteObject, HBITMAP};
use windows::Win32::UI::Controls::{HIMAGELIST, ILD_TRANSPARENT, ImageList_GetIcon};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};

pub mod egui_view;
#[allow(unused_imports)]
pub use egui_view::*;

/// 한 프레임에 새로 올릴 썸네일 텍스처 수 상한.
/// 256×256짜리라 아이콘보다 무겁다 — 한꺼번에 올리면 스크롤이 끊긴다
const MAX_NEW_THUMBS_PER_FRAME: usize = 4;

/// 한 프레임에 새로 만들 텍스처 수 상한.
/// 실측에서 텍스처 다수가 한 프레임에 생성되며 3초급 스파이크가 났다 —
/// 넘치는 것은 다음 프레임으로 미루고 그 프레임에는 아이콘 없이 그린다(몇 프레임 안에 채워진다).
/// 개수만으로는 변환 한 번이 비싼 아이콘에서 부족해 시간 예산(`MAX_NEW_TEXTURE_TIME`)이 함께 건다
const MAX_NEW_TEXTURES_PER_FRAME: usize = 8;

/// 한 프레임에 새 아이콘 텍스처에 쓸 시간 — 넘으면 나머지는 다음 프레임으로 미룬다.
/// 처음 보는 exe 아이콘은 변환 한 번이 4~12ms라(2026-09-28 실측) 개수 상한 8만으로는
/// 한 프레임이 35~100ms 멈췄다. 변환이 워커로 간 뒤로는 주로 올리기(`load_texture`)와
/// 워커를 쓸 수 없을 때의 그 자리 변환을 잰다. **그 프레임의 첫 시도는 이 예산과 무관하다** —
/// 한 번이 예산보다 오래 걸려도 매 프레임 하나씩은 나아가야 아이콘이 끝내 채워진다
const MAX_NEW_TEXTURE_TIME: Duration = Duration::from_millis(6);

/// 한 프레임에 **다시** 시도할 실패 인덱스 수 상한.
/// 처음 보는 아이콘의 몫(`MAX_NEW_TEXTURES_PER_FRAME`)과 예산을 나눈다 — 같은 예산을 쓰면
/// 요청 순서가 프레임마다 같아 앞선 실패가 매번 그것을 소진하고, 뒤쪽 아이콘은 영영 못 올라온다
const MAX_FAILED_RETRIES_PER_FRAME: usize = 2;

/// 한 인덱스를 다시 시도할 횟수 상한.
/// 1bpp 마스크만 있는 흑백 아이콘처럼 **늘** 실패하는 자리가 재시도 예산을 영구 점유하고
/// 매 프레임 GDI 호출을 남기는 것을 막는다 — 이 횟수를 넘기면 포기한다
const MAX_RETRIES_PER_KEY: u8 = 3;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::thumbnail::ThumbnailImage;

    /// 반드시 실패하는 인덱스 — 음수는 `icon_to_image`가 첫 줄에서 걸러낸다
    fn 실패_인덱스(n: i32) -> i32 {
        -1 - n
    }

    fn image() -> ThumbnailImage {
        ThumbnailImage {
            width: 2,
            height: 2,
            rgba: vec![255; 2 * 2 * 4],
        }
    }

    /// 픽셀 캐시에 `count`개를 채운 상태를 만든다 (워커를 거치지 않는다)
    fn filled_cache(count: usize) -> ThumbnailCache {
        let mut cache = ThumbnailCache::new();
        for index in 0..count {
            cache.accept_for_test(PathBuf::from(format!("f{index}.jpg")), Some(image()));
        }
        cache
    }

    mod egui_view;
}
