//! 오픈소스 라이선스 대화 (FR-57).
//!
//! 타이틀바 설정 메뉴의 `오픈소스 라이선스`가 연다. 왼쪽에 구성 요소 목록, 오른쪽에 고른
//! 것의 라이선스 전문을 두는 좌우 2단이며, 크기는 사이트 관리자와 같은 1080×680이다 —
//! 같은 창에서 뜨는 큰 대화가 서로 다른 크기면 판이 흔들려 보인다.
//!
//! 고지 자료는 `app::licenses`가 exe에 담긴 자산에서 읽는다(대화를 처음 열 때 한 번).
//! 이 모듈은 그리기만 하고 자료를 만들지 않는다.
use crate::app::licenses::{self, CrateEntry, LicenseData};
use crate::i18n;
use crate::ui::dialog;
use crate::ui::theme;

pub mod egui_view;
#[allow(unused_imports)]
pub use egui_view::*;

/// 대화 크기 — 사이트 관리자와 같다
const DIALOG_WIDTH: f32 = 1080.0;
const DIALOG_HEIGHT: f32 = 680.0;

/// 헤더 — 설정·사이트 관리자와 같은 높이라 번갈아 열어도 제목 줄이 제자리에 선다
const HEADER_HEIGHT: f32 = 40.0;
const HEADER_PAD_LEFT: f32 = 20.0;
const TITLE_FONT_PX: f32 = 16.0;

/// 본문 여백과 두 열 사이 간격 — 사이트 관리자와 같은 값
const BODY_PAD_X: f32 = 18.0;
const BODY_PAD_TOP: f32 = 6.0;
const BODY_GAP: f32 = 22.0;
/// 좌측 목록 폭 — 사이트 관리자(400)보다 좁다. 담기는 것이 이름 한 줄뿐이고,
/// 남는 자리는 전문을 넓게 읽는 데 쓰는 편이 낫다
const LEFT_WIDTH: f32 = 320.0;

/// 안내 문구와 그 아래 개수 사이
const INTRO_LINE_GAP: f32 = 2.0;
/// 안내와 목록 사이
const INTRO_GAP: f32 = 8.0;
/// 목록 웰 안쪽 여백
const LIST_PAD_X: f32 = 6.0;
const LIST_PAD_Y: f32 = 6.0;
/// 목록 한 줄 높이 — 이름과 버전을 한 줄에 담는다
const ROW_HEIGHT: f32 = 24.0;
/// 이름 왼쪽 여백
const ROW_PAD_X: f32 = 8.0;
/// 이름과 버전 사이
const VERSION_GAP: f32 = 8.0;

/// 본문 글자 크기 — 폼 글꼴과 같다
const BODY_FONT_PX: f32 = 13.0;
/// 전문 글자 크기 — 본문보다 한 단 작게 두어 긴 원문이 한눈에 들어오게 한다
const TEXT_FONT_PX: f32 = 12.0;
/// 전문 위에 붙는 라이선스 이름
const TEXT_TITLE_FONT_PX: f32 = 13.0;
/// 오른쪽 열의 줄 간격
const DETAIL_GAP: f32 = 6.0;
/// 전문 사이를 가르는 여백 — 이중 라이선스는 전문이 둘 이상 이어진다
const TEXT_GAP: f32 = 14.0;

/// 오픈소스 라이선스 대화 — 열림 상태와 고른 자리만 든다.
///
/// 자료를 자기 안에 복사하지 않는 이유: 자산은 `'static`이고 바뀌지 않아 사본이 필요 없다
#[derive(Debug, Default)]
pub struct LicenseDialog {
    open: bool,
    selected: usize,
}

impl LicenseDialog {
    pub fn new() -> LicenseDialog {
        LicenseDialog::default()
    }

    pub fn open(&mut self) {
        self.open = true;
        self.selected = 0;
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn close(&mut self) {
        self.open = false;
    }
}

/// 고른 자리를 목록 안으로 되돌린다 — 목록이 비었으면 0이다
fn clamp_selection(selected: usize, count: usize) -> usize {
    if count == 0 || selected < count {
        selected.min(count.saturating_sub(1))
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::licenses::{LicenseData, LicenseText};

    fn 항목(name: &str, indices: Vec<usize>) -> CrateEntry {
        CrateEntry {
            name: name.into(),
            version: "1.0.0".into(),
            spdx: "MIT OR Apache-2.0".into(),
            authors: Vec::new(),
            text_indices: indices,
            standard_text: false,
            bundled: false,
        }
    }

    #[test]
    fn 열면_첫_항목이_골라진다() {
        let mut dialog = LicenseDialog::new();
        assert!(!dialog.is_open());
        dialog.open();
        assert!(dialog.is_open());
        assert_eq!(dialog.selected, 0);
        dialog.close();
        assert!(!dialog.is_open());
    }

    #[test]
    fn 고른_자리가_목록을_벗어나면_되돌린다() {
        assert_eq!(clamp_selection(0, 0), 0);
        assert_eq!(clamp_selection(7, 0), 0);
        assert_eq!(clamp_selection(3, 10), 3);
        assert_eq!(clamp_selection(10, 10), 0);
        assert_eq!(clamp_selection(99, 3), 0);
    }

    #[test]
    fn 이중_라이선스는_전문을_차례대로_모두_준다() {
        let data = LicenseData {
            schema: 1,
            lock_fingerprint: 0,
            crates: vec![항목("foo", vec![1, 0])],
            texts: vec![
                LicenseText {
                    spdx: "MIT".into(),
                    body: "엠아이티".into(),
                },
                LicenseText {
                    spdx: "Apache-2.0".into(),
                    body: "아파치".into(),
                },
            ],
        };
        let labels: Vec<&str> = data.crates[0]
            .texts(&data)
            .iter()
            .map(|text| text.spdx.as_str())
            .collect();
        // `text_indices` 차례대로다 — 자산이 담은 순서를 화면이 바꾸지 않는다
        assert_eq!(labels, ["Apache-2.0", "MIT"]);
    }

    mod egui_view;
}
