//! 탭 스트립 — 패널별 독립 탭 (FR-3)과 분할 버튼 (FR-1 진입점).
//!
//! 상태는 `panel::tabs::TabsModel`(순수 모델)이 갖고, 이 파일은 그리기와 입력만 한다.
//!
//! 탭 하나는 **한 덩어리 위젯**이다 — 제목과 닫기 버튼을 각각 `Button`으로 두면
//! 저마다 프레임·여백을 그려 두 개의 사각형으로 보인다(Windows 11 탐색기는 한 탭 안에
//! 아이콘·제목·닫기가 들어 있다). 그래서 영역만 잡고 내용은 직접 그린다.
use crate::panel::tabs::{TabId, TabPhase, TabSource, TabsModel};
use crate::remote::connection::TransferDirection;
use crate::remote::types::Protocol;
use crate::remote::types::SiteId;
use crate::ui::menu::{self, Command, PanelMenuState};
use crate::ui::remote_states::{self, RemoteView};
use crate::ui::theme;
use crate::ui::widgets;

pub mod egui_view;
#[allow(unused_imports)]
pub use egui_view::*;

// ── 시각 토큰 (plan `## 시각 요소 분해` 1:1, 96DPI 기준 고정 px) ──
/// 탭·버튼의 높이 — 스트립 한 줄의 기준
const STRIP_HEIGHT: f32 = 28.0;
/// 탭 왼쪽 여백
const TAB_PAD_LEFT: f32 = 6.0;
/// 폴더 아이콘 구역 폭
const TAB_ICON_WIDTH: f32 = 16.0;
/// 아이콘과 제목 사이 간격
const TAB_ICON_GAP: f32 = 4.0;
/// 닫기 버튼 구역 폭
const TAB_CLOSE_WIDTH: f32 = 20.0;
/// 제목과 닫기 구역 사이 간격 (사용자 요청) — 붙으면 ✕가 글자에 얹힌 것처럼 보인다
const TAB_LABEL_CLOSE_GAP: f32 = 8.0;
/// 탭 오른쪽 여백
const TAB_PAD_RIGHT: f32 = 4.0;
/// 원격 배지와 이웃(아이콘·이름) 사이 간격 — 원본 `FileExplorer-FTP.dc.html:99`·`:101`의 `margin-left:6px`
const BADGE_MARGIN: f32 = 6.0;
/// 연결되지 않은 원격 탭의 아이콘 불투명도 (README §4 — 연결됨은 1)
const DIM_ICON_ALPHA: f32 = 0.45;
/// 폴더 아이콘 글꼴 크기
const TAB_ICON_PX: f32 = 14.0;
/// 닫기 아이콘 글꼴 크기
const TAB_CLOSE_PX: f32 = 12.0;
/// 새 탭 버튼 폭
const NEW_TAB_WIDTH: f32 = 24.0;
/// 새 탭 `+` 글리프 크기 — 기본 아이콘 크기보다 한 단계 작다 (사용자 요청).
/// 버튼 자리(폭)는 그대로 둔다: 좁히면 누르기 어려워지고 옆 드롭다운과 간격도 무너진다
const NEW_TAB_ICON_PX: f32 = 12.0;
/// 탭 사이 구분선이 차지하는 높이 비율 — 위아래를 띄워 선이 스트립을 가르지 않게 한다
const SEPARATOR_RATIO: f32 = 0.6;

/// 고른 탭의 위쪽 모서리 반경 (사용자 결정) — 아래 두 모서리는 각지게 둔다
const TAB_CORNER_RADIUS: u8 = 6;

// ── 새 탭 메뉴 (FR-33) ──
/// 메뉴 폭 — 사이트 이름과 프로토콜 라벨이 한 줄에 들어가는 크기
const NEW_TAB_MENU_WIDTH: f32 = 250.0;
/// 사이트 줄 글자 크기 — 줄 높이·좌우 여백·hover 모서리는 `theme::MENU_ITEM_*`이 정한다
const SITE_ROW_FONT_PX: f32 = 13.0;
/// 줄 안 상태 점 지름 — 사이드바(7px)보다 한 단계 작다
const SITE_ROW_DOT: f32 = 6.0;
/// 프로토콜 글자 크기
const SITE_PROTO_FONT_PX: f32 = 12.0;
/// 줄 안 요소 사이 간격
const SITE_ROW_GAP: f32 = 8.0;

/// 분할 버튼 아이콘(사각형) 한 변 — 글리프가 아니라 직접 그린다 (split-4way plan D8)
const SPLIT_ICON_SIZE: f32 = 12.0;

/// 분할 버튼 아이콘 선 두께
const SPLIT_ICON_STROKE: f32 = 1.0;

/// 전송 대상 탭과 지금 할 수 있는 일 — 앱이 정해 패널·탭 스트립으로 내려보낸다 (FR-54).
///
/// 화면에 보이는 것과 실제로 가는 곳이 **같은 값에서 나와야** 하므로, 아이콘을 그리는 쪽과
/// 메뉴를 여닫는 쪽과 전송을 만드는 쪽이 모두 이 한 값을 본다.
///
/// 값을 정하는 곳은 `ui::app`인데 **정의는 여기 둔다** — 이 파일이 그리기에 쓰므로 `ui::app`에
/// 두면 `ui::tabs` → `ui::app`이라는 상향 의존이 생긴다. 아래로 흐르는 값은 아래에 둔다
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TransferTargets {
    /// 받기 아이콘을 그릴 로컬 탭
    pub download: Option<TabId>,
    /// 올리기 아이콘을 그릴 원격 탭
    pub upload: Option<TabId>,
    /// 받기가 지금 뜻이 있는가 — 받을 곳이 정해져 있다
    pub can_download: bool,
    /// 올리기가 지금 뜻이 있는가 — 올릴 곳이 연결돼 있고 올릴 것도 골라져 있다
    pub can_upload: bool,
}

/// 탭 스트립이 상위(패널)에 돌려주는 조작.
/// 탭 조작과 메뉴 명령은 서로 독립이라 한 프레임에 함께 나올 수 있다
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct TabStripOutcome {
    pub tab: Option<TabAction>,
    /// 드롭다운에서 고르거나 사이드바에서 끌어다 놓은 사이트 — 새 원격 탭으로 연다 (FR-33·FR-38)
    pub open_site: Option<SiteId>,
    /// 패널 메뉴에서 고른 명령 — 대상은 **이 스트립이 속한 패널**이다 (plan D16)
    pub command: Option<Command>,
}

/// 탭 하나에 대한 조작 — 스트립 전체 결과는 `TabStripOutcome`이 담는다
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TabAction {
    Switch(usize),
    Close(usize),
    New,
}

/// 제목이 0폭일 때의 탭 폭 — 아이콘·(배지)·닫기 구역만 남은 상태다.
///
/// `badge_width`가 0이면 로컬 탭이라 배지 자리를 잡지 않는다
fn min_width(badge_width: f32) -> f32 {
    let after_icon = if badge_width > 0.0 {
        BADGE_MARGIN * 2.0 + badge_width
    } else {
        TAB_ICON_GAP
    };
    TAB_PAD_LEFT
        + TAB_ICON_WIDTH
        + after_icon
        + TAB_LABEL_CLOSE_GAP
        + TAB_CLOSE_WIDTH
        + TAB_PAD_RIGHT
}

/// 탭 제목 말줄임 — 긴 폴더명이 스트립을 다 차지하지 않게 한다
fn elide(title: &str) -> String {
    // 문자 수 기준 — 한글은 폭이 넓어 대략 절반으로 잡는다
    const MAX_CHARS: usize = 16;
    let count = title.chars().count();
    if count <= MAX_CHARS {
        return title.to_owned();
    }
    let kept: String = title.chars().take(MAX_CHARS - 1).collect();
    format!("{kept}…")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 짧은_제목은_그대로_둔다() {
        assert_eq!(elide("문서"), "문서");
        assert_eq!(elide("Downloads"), "Downloads");
    }

    #[test]
    fn 긴_제목은_말줄임한다() {
        let long = "아주아주아주아주아주아주긴폴더이름입니다";
        let out = elide(long);
        assert!(out.ends_with('…'));
        assert_eq!(out.chars().count(), 16);
    }

    #[test]
    fn 경계_길이는_자르지_않는다() {
        let exact: String = "가".repeat(16);
        assert_eq!(elide(&exact), exact);
    }

    /// 원격 탭의 배지 폭 — 실제 글꼴 폭 대신 고정값으로 배치 계약만 본다
    const SAMPLE_BADGE: f32 = 46.0;

    /// 전송 대상 판정용 탭 신원 — 실제 탭 없이 값만 만든다
    fn ids() -> (TabId, TabId, TabId) {
        let a = crate::panel::tabs::TabState::new(std::path::PathBuf::from(r"C:\a"));
        let b = crate::panel::tabs::TabState::new(std::path::PathBuf::from(r"C:\b"));
        let c = crate::panel::tabs::TabState::new(std::path::PathBuf::from(r"C:\c"));
        (a.id, b.id, c.id)
    }

    #[test]
    fn 두_방향_아이콘은_서로_다르다() {
        // 같은 글리프·색이면 받는 곳과 올리는 곳을 구분할 수 없다
        let down = widgets::direction_mark(TransferDirection::Download);
        let up = widgets::direction_mark(TransferDirection::Upload);
        assert_ne!(down.0, up.0);
        assert_ne!(down.1, up.1);
        // 폴더 아이콘과도 달라야 대상이 눈에 띈다
        assert_ne!(down.1, theme::FOLDER_ICON);
        assert_ne!(up.1, theme::FOLDER_ICON);
        // 아이콘 글꼴에서 온 글리프여야 두부로 그려지지 않는다 (AGENTS 규약)
        assert!(widgets::is_icon_font(down.0));
        assert!(widgets::is_icon_font(up.0));
    }

    mod egui_view;
}
