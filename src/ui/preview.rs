//! 미리보기 창 (`Space`, FR-76) — 탐색기 영역 오른쪽에 하나, 활성 패널의 포커스 행을 따라간다.
//!
//! 내용은 `fs::preview` 워커가 만들고 여기는 대상이 바뀌면 청하고, 온 것을 그린다.
//! **창이 닫혀 있으면 아무것도 쥐지 않는다** — 워커는 처음 열 때 띄우고, 닫으면 워커·텍스처·
//! 글을 모두 놓는다(메모리 NFR-2 를 더 키우지 않는다). 열린 동안 쥐는 것은 결과 한 장이다.
use std::path::PathBuf;

use crate::fs::enumerate::FileStamp;
use crate::fs::preview::{PreviewContent, PreviewWorker};
use crate::ui::theme;

pub mod egui_view;
#[allow(unused_imports)]
pub use egui_view::*;

/// 창 폭 — 기본과 끌어 바꿀 수 있는 범위
pub const DEFAULT_WIDTH: f32 = 320.0;
pub const MIN_WIDTH: f32 = 200.0;
pub const MAX_WIDTH: f32 = 800.0;

/// 무엇을 미리볼 것인가 — 활성 패널이 정한다(`PanelState::preview_target`)
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreviewTarget {
    /// 고른 파일이 없다(폴더·`..` 줄·빈 선택 포함)
    Nothing,
    /// 원격 탭 — 원격 파일은 미리보지 않는다
    Remote,
    File {
        path: PathBuf,
        stamp: FileStamp,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, size: u64) -> PreviewTarget {
        PreviewTarget::File {
            path: std::env::temp_dir().join(name),
            stamp: FileStamp { size, modified: 0 },
        }
    }

    mod egui_view;
}
