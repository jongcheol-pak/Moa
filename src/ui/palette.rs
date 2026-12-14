use crate::app::palette::{self, Candidate, Source, Target};
use crate::ui::{dialog, theme, widgets};

pub mod egui_view;
#[allow(unused_imports)]
pub use egui_view::*;

/// 본문 폭 — 긴 경로도 반쯤은 보이게 잡았다
const BODY_WIDTH: f32 = 560.0;

/// 후보 줄 높이와 목록의 최대 높이(넘으면 목록 안에서 굴린다)
const ROW_HEIGHT: f32 = 30.0;
const LIST_MAX_HEIGHT: f32 = 360.0;

/// 열려 있는 동안의 상태
struct Open {
    query: String,
    candidates: Vec<Candidate>,
    /// 지금 질의에 걸린 후보의 자리 — 보일 차례대로
    shown: Vec<usize>,
    /// `shown` 안에서 고른 줄
    cursor: usize,
    /// 처음 그리는 프레임 — 입력란에 포커스를 준다
    first_frame: bool,
}

impl Open {
    fn refresh(&mut self) {
        self.shown = palette::rank(&self.candidates, &self.query);
        self.cursor = 0;
    }

    fn chosen(&self) -> Option<Target> {
        self.shown
            .get(self.cursor)
            .and_then(|&index| self.candidates.get(index))
            .map(|candidate| candidate.target.clone())
    }
}

/// 팔레트 — 닫혀 있으면 아무것도 그리지 않는다
#[derive(Default)]
pub struct QuickOpen {
    open: Option<Open>,
}

impl QuickOpen {
    pub fn new() -> QuickOpen {
        QuickOpen::default()
    }

    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// 후보를 받아 연다 — 열 때 한 번 모은 것을 닫을 때까지 쓴다(모달이라 그사이 바뀌지 않는다)
    pub fn open(&mut self, candidates: Vec<Candidate>) {
        let mut open = Open {
            query: String::new(),
            candidates,
            shown: Vec::new(),
            cursor: 0,
            first_frame: true,
        };
        open.refresh();
        self.open = Some(open);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::workspace::WorkspaceId;
    use std::path::PathBuf;

    fn candidates() -> Vec<Candidate> {
        palette::collect(
            &[PathBuf::from(r"C:\첫째"), PathBuf::from(r"C:\둘째")],
            &[],
            &[],
            &[(WorkspaceId(1), "기본".to_owned())],
        )
    }

    mod egui_view;
}
