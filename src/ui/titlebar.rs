//! 커스텀 타이틀바 (FR-22) — OS 기본 창 장식 대신 앱이 직접 그리는 제목 줄.
//!
//! 창 장식을 끈 이유는 그 줄 안에 앱 버튼(사이드바 토글·설정)을 두기 위해서다.
//! 대신 창 이동·최대화·크기 조절을 앱이 직접 처리해야 한다 — 다만 실제 동작은
//! OS에 위임한다(`ViewportCommand::StartDrag`/`BeginResize`가 winit을 거쳐
//! `WM_NCLBUTTONDOWN`으로 넘어간다). 그래서 가장자리 스냅 같은 Windows 동작이 그대로 산다.
//!
//! 이 모듈은 상태를 바꾸지 않는다 — 무엇을 하라는 **요청만 값으로 돌려주고**,
//! 실행은 `ui::app`이 한다(`ui::menu`·`ui::tabs`와 같은 규약).
use crate::ui::menu::Command;
use crate::ui::theme;
use crate::ui::widgets::icon_button;

pub mod egui_view;
#[allow(unused_imports)]
pub use egui_view::*;

// ── 시각 토큰 (plan `## 시각 요소 분해` 1:1, 96DPI 기준 고정 px) ──
/// 타이틀바 한 줄 높이 — 사이드바 헤더(36px)와 같은 단을 쓴다
pub const TITLEBAR_HEIGHT: f32 = 36.0;
/// 사이드바 토글·설정 버튼 한 변
const BUTTON_SIZE: f32 = 36.0;
/// 최소화·최대화·닫기 버튼 폭 (Windows 캡션 버튼 관례)
const CAPTION_WIDTH: f32 = 46.0;
/// 우측 버튼군의 **기본** 폭 — 설정 1개 + 캡션 3개.
///
/// **업데이트 배지(FR-62)가 서면 그만큼 넓어진다** — 배지 문구는 언어·글꼴에 따라 폭이
/// 달라져 컴파일 시점에 정해지지 않으므로, 실제 폭은 매 프레임 재서 `TitlebarOutcome`에
/// 실어 내보낸다. 이 값을 쓰는 세 자리(창 끌기 영역·제목 최대 폭·위쪽 변 크기 조절
/// 비켜주기)가 모두 그 실측값을 받아야 한다 — 하나라도 빠뜨리면 배지 위에서 창이 끌리거나
/// 배지 위쪽 4px에서 크기 조절 루프가 열려 클릭이 삼켜진다
const RIGHT_GROUP_BASE: f32 = BUTTON_SIZE + CAPTION_WIDTH * 3.0;
/// 배지 아이콘과 글자 사이
const BADGE_ICON_GAP: f32 = 4.0;
/// 배지 좌우 여백 — 캡션 버튼(46px)보다 좁게 두어 글자가 테두리에 붙지 않게만 한다
const BADGE_PAD_X: f32 = 10.0;
/// 좌측 토글 버튼 앞 여백
const LEFT_MARGIN: f32 = 2.0;
/// 앱 아이콘 한 변 — 36px 줄에서 위아래 여백이 남게 잡는다
const APP_ICON_SIZE: f32 = 20.0;
/// 앱 아이콘 좌우 여백
const APP_ICON_GAP: f32 = 6.0;
/// 앱 아이콘이 차지하는 폭 (좌우 여백 포함)
const APP_ICON_WIDTH: f32 = APP_ICON_SIZE + APP_ICON_GAP * 2.0;
/// 좌측 영역 전체 폭 — 여백 + 앱 아이콘 + 사이드바 토글 1개
const LEFT_GROUP_WIDTH: f32 = LEFT_MARGIN + APP_ICON_WIDTH + BUTTON_SIZE;
const TITLE_FONT_PX: f32 = 14.0;
/// 타이틀바 아래 구분선 두께
const SEPARATOR_THICKNESS: f32 = 1.0;

/// 설정 메뉴 최소 폭 — 라벨이 짧아도 이보다 좁아지지 않는다.
/// 좁은 메뉴는 눌러야 할 자리가 작아 보여 다른 메뉴들과 나란히 놓였을 때 어색하다
const SETTINGS_MENU_MIN_WIDTH: f32 = 160.0;
/// 라벨이 테두리에 닿아 보이지 않게 두는 숨 쉴 자리 — 라벨 폭을 딱 맞춰 주면
/// 마지막 글자가 잘릴락 말락 하게 그려진다.
///
/// 항목 여백(아래 `SETTINGS_MENU_PADDING`)과 **따로 세는 이유**: 여백이 커지면 라벨이
/// 쓸 자리가 그만큼 줄어드는데, 합쳐 두면 그 사실이 가려져 여유가 0이 된 것을 아무도
/// 모른다. 실제로 종전 값 24는 「메뉴 안 여백 2px×2 + 여유 20」이었고, 여백만 12px로
/// 올리면서 합을 24로 두면 여유가 사라져 라벨이 두 줄로 접히던 상태(2026-08-19 보고)로
/// 돌아간다
const SETTINGS_MENU_BREATH: f32 = 20.0;
/// 라벨 좌우로 두는 여백 — 항목 여백 두 번 + 숨 쉴 자리.
///
/// 항목은 `ui.button`이라 좌우로 `button_padding.x`씩 쓰는데, 그 값은 `theme::menu_style`이
/// 세운 공통 토큰이다(메뉴 안에서는 egui 기본이 덮이므로 전역 기본값을 세면 틀린다)
const SETTINGS_MENU_PADDING: f32 = theme::MENU_ITEM_PAD_X * 2.0 + SETTINGS_MENU_BREATH;

/// 창 가장자리에서 크기 조절을 받는 폭. 좁게 잡는다 —
/// 넓히면 목록 스크롤바·스플리터처럼 창 끝에 닿는 위젯을 자주 가로챈다
const RESIZE_MARGIN: f32 = 4.0;

/// 타이틀바를 그리는 데 필요한 현재 상태
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TitlebarState {
    /// 최대화 여부 — 최대화 버튼 아이콘이 복원 모양으로 바뀐다
    pub maximized: bool,
    /// 사이드바가 접혀 있는가 — 좌측 토글 버튼의 안내 문구가 갈린다
    pub sidebar_collapsed: bool,
}

/// 업데이트 표시에 필요한 최소 상태 (FR-62).
///
/// 타이틀바는 `app::update`를 모른다 — 무엇을 그릴지만 값으로 받는다(`ui::app`이 상태를
/// 이 둘로 옮겨 준다). 그래야 화면 코드가 업데이트 상태 기계에 묶이지 않는다
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct UpdateBadge {
    /// 배지를 세우는가 — 새 판이 있거나 받는 중일 때만 참이다
    pub visible: bool,
    /// 받는 중인가 — 문구가 갈리고 누를 수 없게 된다
    pub downloading: bool,
    /// 받는 중일 때 지금까지 받은 비율 — 서버가 전체 크기를 알려 주지 않으면 `None`이고,
    /// 그때는 백분율 없이 종전 문구만 보인다 (FR-62·D1). 받는 중이 아니면 뜻이 없다
    pub percent: Option<u8>,
    /// 이 실행에서 업데이트 기능을 쓰는가 — 설정 메뉴의 `업데이트` 항목 활성이 이것을 따른다.
    /// 배지와 달리 **상태가 아니라 실행 환경**이라 확인 결과와 무관하게 고정이다 (D4)
    pub update_enabled: bool,
}

/// 설정 메뉴의 `업데이트` 항목을 누를 수 있는가 — 두 조건을 모두 넘어야 한다.
///
/// ① **설치본이어야 한다**(D4·FR-62) — 개발 실행에서는 확인 자체를 하지 않는다.
/// ② **받는 중이 아니어야 한다** — 그때 눌러도 서비스가 겹쳐 띄우지 않으려고 그냥
///    반환하므로(`UpdateService::start_check_with`의 `busy()` 가드) 무반응이 된다.
///    내려받기는 수 초에서 수십 초라 그 구간 내내 「눌리는데 아무 일도 없는」 항목이
///    보이는데, 이 레포는 그것을 고장으로 오인되는 상태로 보고 피해 왔다(종전
///    `pending_item`의 주석이 같은 판단이었다).
///
/// **확인 중(`Checking`)은 막지 않는다** — 대개 1초 안에 끝나 그 사이 비활성으로
/// 깜빡이면 오히려 눈에 거슬리고, 사람이 그 구간을 노려 누르기도 어렵다
fn update_menu_enabled(badge: UpdateBadge) -> bool {
    badge.update_enabled && !badge.downloading
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 받는_중에는_설정_메뉴의_업데이트도_비활성이다() {
        // 배지만 막고 메뉴를 열어 두면 그 항목이 내려받는 내내 「눌리는데 아무 일도
        // 없는」 상태가 된다 — 서비스가 겹침을 막으려 그냥 반환하기 때문이다
        let installed_idle = UpdateBadge {
            visible: true,
            downloading: false,
            percent: None,
            update_enabled: true,
        };
        let installed_downloading = UpdateBadge {
            downloading: true,
            ..installed_idle
        };
        let dev_build = UpdateBadge {
            update_enabled: false,
            ..installed_idle
        };

        assert!(
            update_menu_enabled(installed_idle),
            "설치본이고 놀고 있으면 누를 수 있다"
        );
        assert!(
            !update_menu_enabled(installed_downloading),
            "받는 중에는 막는다"
        );
        assert!(
            !update_menu_enabled(dev_build),
            "개발 실행에서는 막는다 (D4)"
        );
        // 배지가 서지 않은 평상시(설치본)에도 메뉴로는 언제든 확인할 수 있어야 한다
        assert!(update_menu_enabled(UpdateBadge {
            visible: false,
            downloading: false,
            percent: None,
            update_enabled: true,
        }));
    }

    mod egui_view;
}
