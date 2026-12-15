//! 패널 메뉴와 단축키 (FR-12·FR-26).
//!
//! **상단 메뉴 바는 두지 않는다.** 종전의 보기·이동·탭·워크스페이스 네 메뉴는 항목이 모두
//! 다른 진입점(주소창 버튼·탭 스트립·사이드바 `+`·컨텍스트 메뉴)에 있었고, 유일하게 겹치지
//! 않던 '패널 닫기'는 이 패널 메뉴로 옮겼다.
//!
//! 이 모듈은 상태를 바꾸지 않는다 — 무엇을 하라는 **명령만 값으로 돌려주고**,
//! 실행은 `ui::app`이 한다(패널·워크스페이스 소유자가 거기이기 때문).
use crate::app::layout::{PanelId, SplitDir, SplitPlace};
use crate::remote::types::SiteId;
use crate::ui::geom::Point;

// ── 열 메뉴 시각 토큰 (원본 `FileExplorer-FTP.dc.html:337-342`) ──

/// 분할 방향 — 새 패널이 놓일 자리를 사용자 관점으로 나타낸다.
///
/// 트리는 축(`SplitDir`)과 앞뒤(`SplitPlace`)만 알므로 여기서 한 번 변환한다 (plan D1)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitTo {
    Right,
    Left,
    Up,
    Down,
}

impl SplitTo {
    /// 레이아웃 트리가 쓰는 (축, 배치)로 바꾼다
    pub fn to_layout(self) -> (SplitDir, SplitPlace) {
        match self {
            SplitTo::Right => (SplitDir::Horizontal, SplitPlace::After),
            SplitTo::Left => (SplitDir::Horizontal, SplitPlace::Before),
            SplitTo::Up => (SplitDir::Vertical, SplitPlace::Before),
            SplitTo::Down => (SplitDir::Vertical, SplitPlace::After),
        }
    }
}

/// 메뉴·단축키가 요청하는 동작.
///
/// 워크스페이스 생성·이름 변경·삭제는 여기 없다 — 메뉴 바를 없애면서 생성처가 사라졌고,
/// 그 기능들은 사이드바의 `+`·컨텍스트 메뉴가 `SidebarAction`으로 직접 처리한다
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    NewTab,
    CloseTab,
    Back,
    Forward,
    Up,
    Refresh,
    Split(SplitTo),
    ClosePanel,
    /// 표시 중인 폴더에 빈 텍스트 문서를 만든다 (FR-25)
    NewFile,
    /// 표시 중인 폴더에 새 폴더를 만든다 (FR-25)
    NewFolder,
    ToggleSidebar,
    /// 앱 설정 대화를 연다 (FR-47) — 타이틀바 설정 메뉴의 `설정` 항목이 유일한 진입점이다.
    ///
    /// 이름에 `App`을 붙인 것은 이 코드베이스에 `RemoteAction::OpenSettings`·
    /// `FailedAction::OpenSettings`가 이미 있고 **둘 다 사이트 관리자**를 뜻하기 때문이다 (D11)
    OpenAppSettings,
    /// 오픈소스 라이선스 대화를 연다 (FR-57) — 타이틀바 설정 메뉴의 그 항목이 유일한 진입점이다
    OpenLicenses,
    /// 정보 대화를 연다 (FR-58) — 타이틀바 설정 메뉴의 `정보` 항목이 유일한 진입점이다
    OpenAbout,
    /// 최신 판이 있는지 지금 확인한다 (FR-62) — 설정 메뉴의 `업데이트` 항목.
    ///
    /// 앱이 뜰 때 한 번은 저절로 확인하므로, 이 명령은 **손으로 다시 묻는** 길이다.
    /// 그래서 결과를 알림으로 보인다(저절로 도는 확인은 조용하다)
    CheckUpdate,
    /// 받아 둔 새 판을 설치한다 (FR-62) — 타이틀바 업데이트 배지를 누르면 나온다.
    ///
    /// 아직 받지 않았으면 내려받기부터 시작한다
    StartUpdate,
    /// 릴리즈 노트 페이지를 기본 브라우저로 연다 (FR-63) — 설정 메뉴의 그 항목이
    /// 유일한 진입점이다
    OpenReleaseNotes,
    /// 이 사이트를 **그 패널의 새 원격 탭**으로 열고 연결한다 (FR-33·FR-34·FR-38).
    ///
    /// 탭 스트립에서 여는 둘(`연결 사이트를 새 탭으로` 드롭다운·스트립에 끌어다 놓기)이
    /// 이 한 명령으로 착지한다 — 여는 방법마다 다른 경로를 두면 둘이 조금씩 다르게 동작한다.
    /// 나누지 않는 것이 이 명령의 뜻이다: 사이드바·사이트 관리자에서 여는 길은 활성 패널을
    /// 좌우로 나눠 열며(FR-35) 이 명령을 거치지 않는다.
    /// `SiteId`가 `Copy`라 이 열거형의 `Copy`도 유지된다
    OpenSiteTab(SiteId),
    /// 이름을 바꾼다 (FR-12·FR-64·FR-73) — `F2`.
    ///
    /// 하나를 골랐으면 목록에서 바로 고치고, **둘 이상이면 일괄 이름 바꾸기 대화를 연다**
    /// (2026-10-20 — 종전에는 여러 개여도 첫 항목 하나만 고쳤다)
    Rename,
    /// 고른 것을 지운다 (FR-12·FR-64) — `Delete`는 휴지통, `Shift+Delete`는 곧바로.
    ///
    /// 확인 대화는 셸이 자기 정책대로 띄운다(우리가 묻지 않는다)
    Delete {
        permanent: bool,
    },
    /// 고른 것을 클립보드에 담는다 (FR-12·FR-64) — `Ctrl+C`
    ClipboardCopy,
    /// 고른 것을 잘라내기로 담는다 (FR-12·FR-64) — `Ctrl+X`.
    ///
    /// 담는 순간 원본이 사라지지는 않는다 — 붙여넣을 때 옮겨진다(탐색기와 같다)
    ClipboardCut,
    /// 클립보드에 담긴 것을 지금 폴더에 붙여넣는다 (FR-12·FR-64) — `Ctrl+V`.
    ///
    /// 복사로 담겼으면 복사하고 잘라내기로 담겼으면 옮긴다
    ClipboardPaste,
    /// 방금 한 파일 작업을 되돌린다 (FR-74) — `Ctrl+Z`.
    ///
    /// 기록은 앱 전체에 하나라 어느 패널에서 눌러도 마지막 것을 되돌린다(plan D7). 고른 항목이
    /// 대상은 아니지만 **파일 목록이 키를 가졌을 때만** 나간다(사용자 답 Q3) — 주소창·이름
    /// 편집의 `Ctrl+Z`(글자 되돌리기)와 겹치지 않게 한다
    Undo,
    /// 빠른 이동 팔레트를 연다 (FR-75) — `Ctrl+P`. 고른 항목이 아니라 앱 전체가 대상이다
    QuickOpen,
    /// 목록의 포커스 행을 한 걸음 옮긴다 (FR-77) — `↑`·`↓`, `Shift` 를 들면 범위를 넓힌다.
    /// 고른 항목을 바꾸므로 파일 목록이 키를 쥔 때만 나간다
    MoveSelection {
        down: bool,
        extend: bool,
    },
    /// 미리보기 창을 켜고 끈다 (FR-76) — `Space`. 창은 앱에 하나라 고른 항목을 바꾸지 않아
    /// 파일 대상 명령이 아니다(사이드바가 키를 가져도 듣는다)
    TogglePreview,
    /// 이 패널(명령의 대상)을 그 패널과 비교한다 (FR-79) — 패널 메뉴의 `비교`
    CompareWith(PanelId),
    /// 두 패널 비교를 끈다 (FR-79) — 켜진 `비교`를 다시 누르면 나온다
    CompareOff,
    /// 비교 결과에서 이 패널에만 있는 항목을 고른다 (FR-79)
    SelectCompareOnly,
}

/// 패널 메뉴의 `비교` 줄이 무엇을 하는가 (FR-79) — 트리를 아는 `ui::splitter`가 정해 내려 준다
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum CompareMenu {
    /// 비교할 다른 로컬 패널이 없다(또는 이 패널이 로컬 폴더를 보고 있지 않다) — 흐린 줄
    #[default]
    Unavailable,
    /// 다른 로컬 패널이 하나뿐이다 — 누르면 곧바로 그것과 비교한다
    With(PanelId),
    /// 다른 로컬 패널이 여럿이다 — 하위 메뉴에서 고른다 (패널 id, 그 패널의 폴더 이름)
    Pick(Vec<(PanelId, String)>),
    /// 이 패널이 비교 중이다 — 체크된 줄이고 누르면 끈다
    On,
}

impl CompareMenu {
    /// 줄을 누르면 곧바로 나갈 명령 — 하위 메뉴·흐린 줄이면 `None`
    pub fn direct_command(&self) -> Option<Command> {
        match self {
            CompareMenu::With(other) => Some(Command::CompareWith(*other)),
            CompareMenu::On => Some(Command::CompareOff),
            CompareMenu::Unavailable | CompareMenu::Pick(_) => None,
        }
    }
}

/// 패널 메뉴 항목의 활성/비활성을 가르는 현재 상태
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelMenuState {
    /// 패널이 2개 이상인가 — 마지막 하나는 닫을 수 없다 (FR-2)
    pub can_close_panel: bool,
    /// 활성 탭이 로컬 폴더인가 — zip 탭(읽기 전용)이면 새 파일·새 폴더가 흐리다 (FR-78)
    pub can_write: bool,
    /// `비교` 줄의 상태 (FR-79)
    pub compare: CompareMenu,
}

impl PanelMenuState {
    /// 화면에 있는 패널 수로 활성 조건을 정한다.
    ///
    /// 패널은 서로를 모르므로 이 판정은 트리를 아는 쪽(`ui::splitter`)이 내려준다 (plan D15).
    /// 그 계산을 여기 두는 이유는 "마지막 하나는 닫을 수 없다"는 규칙(FR-2)이 갈리지 않게
    /// 한 곳에 모으기 위해서다
    pub fn for_panes(pane_count: usize) -> PanelMenuState {
        PanelMenuState {
            can_close_panel: pane_count > 1,
            can_write: true,
            compare: CompareMenu::Unavailable,
        }
    }

    pub fn for_tab(
        pane_count: usize,
        source: Option<&crate::panel::tabs::TabSource>,
    ) -> PanelMenuState {
        PanelMenuState {
            can_write: source.is_some_and(|source| source.local_path().is_some()),
            ..PanelMenuState::for_panes(pane_count)
        }
    }
}

/// 무수식 키(`F2`·`Delete`)를 받는 영역 (FR-12).
///
/// **마지막으로 조작한 쪽이 갖는다** — 탐색기와 같은 방식이다. 지금 갈라야 하는 것은 두
/// 영역뿐이라 일반 포커스 체계(위젯별 포커스 링·Tab 순회)를 만들지 않는다.
///
/// `ui::app`이 이 값을 들고 `ui::menu`·`ui::sidebar`에 내려 준다 — 타입을 `ui::app`이 아니라
/// 여기 두는 이유는 사이드바가 `ui::app`을 참조하게 되면 의존이 거꾸로 서기 때문이다
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KeyOwner {
    /// 파일 목록 — 앱이 막 떴을 때의 기본값이다(아무것도 누르지 않은 상태)
    #[default]
    FileList,
    /// 워크스페이스 사이드바
    Sidebar,
}

/// 이번 프레임에 눌린 자리로 키 소유를 옮긴다 (FR-12).
///
/// **누른 곳이 없으면 그대로 둔다**(`pressed`가 `None`) — 마우스가 지나가기만 해도 대상이
/// 바뀌면 `F2`가 어디로 갈지 예측할 수 없다(그래서 hover가 아니라 클릭으로 가른다).
///
/// 누른 영역을 `Option` 하나로 받는 이유: 부르는 쪽은 한 프레임에 **사이드바를 그린 뒤**와
/// **패널을 그린 뒤** 두 번 부르는데, 각 시점에 아는 것은 자기 영역 하나뿐이다. 두 개의
/// 불리언으로 받으면 한쪽은 늘 거짓이라, 있지도 않은 "동시에 눌렸을 때의 우선순위"를
/// 시그니처가 약속하게 된다(품질 리뷰 S1)
pub fn next_key_owner(current: KeyOwner, pressed: Option<KeyOwner>) -> KeyOwner {
    pressed.unwrap_or(current)
}

/// 이 명령이 **파일 목록의 고른 항목**을 대상으로 하는가 (FR-12).
///
/// 그런 명령은 파일 목록이 키를 가질 때만 듣는다 — 사이드바를 누른 뒤 `Delete`를 눌렀는데
/// 파일이 지워지면 안 된다. 나머지(탐색·분할·탭·보기)는 어느 쪽을 눌렀든 활성 패널에 간다.
///
/// **망라 `match`로 적는다** — 새 명령을 더할 때 컴파일러가 이 판정을 묻게 한다
fn targets_file_list(command: Command) -> bool {
    match command {
        Command::NewTab
        | Command::CloseTab
        | Command::Back
        | Command::Forward
        | Command::Up
        | Command::Refresh
        | Command::Split(_)
        | Command::ClosePanel
        | Command::NewFile
        | Command::NewFolder
        | Command::ToggleSidebar
        | Command::OpenAppSettings
        | Command::OpenLicenses
        | Command::OpenAbout
        | Command::CheckUpdate
        | Command::StartUpdate
        | Command::OpenReleaseNotes
        | Command::OpenSiteTab(_)
        | Command::QuickOpen
        | Command::TogglePreview
        // 비교는 패널 메뉴에서만 나간다 — 고른 항목이 아니라 패널이 대상이다 (FR-79)
        | Command::CompareWith(_)
        | Command::CompareOff
        | Command::SelectCompareOnly => false,
        // 고른 항목이 대상이다 — 파일 목록이 키를 쥔 때만 나간다
        Command::Rename
        | Command::Delete { .. }
        | Command::ClipboardCopy
        | Command::ClipboardCut
        | Command::ClipboardPaste
        | Command::Undo
        | Command::MoveSelection { .. } => true,
    }
}

/// 단축키 → 명령 대응표.
///
/// 수식 키가 많은 조합을 앞에 두어 `Ctrl+Shift+\`가 `Ctrl+\`로 오인되지 않게 한다.
///
/// **이 표가 유일한 대응이며 사용자가 바꿀 길을 두지 않는다** — 키 매핑 설정 화면도,
/// 그것을 담을 설정 항목도 만들지 않았다(요청에 없다 — plan T10 Design ④)
fn shortcut_table() -> [(crate::ui::geom::Modifiers, crate::ui::geom::Key, Command); 28] {
    let ctrl_shift = crate::ui::geom::Modifiers::CTRL | crate::ui::geom::Modifiers::SHIFT;
    let ctrl_alt = crate::ui::geom::Modifiers::CTRL | crate::ui::geom::Modifiers::ALT;
    [
        // 기존 두 단축키는 뜻을 그대로 잇는다 — 좌우 분할이 곧 오른쪽, 상하 분할이 곧 아래쪽이었다 (D4)
        (
            ctrl_shift,
            crate::ui::geom::Key::Backslash,
            Command::Split(SplitTo::Down),
        ),
        (ctrl_shift, crate::ui::geom::Key::W, Command::ClosePanel),
        // 탐색기와 같은 새 폴더 단축키 (FR-12) — `NewFolder`는 패널 메뉴에도 있다
        (ctrl_shift, crate::ui::geom::Key::N, Command::NewFolder),
        // **`Shift+Delete`가 `Delete`보다 앞이다** — 수식 키가 많은 조합을 먼저 본다는
        // 이 표의 규칙 그대로다. 뒤집히면 영구 삭제가 휴지통 이동으로 읽힌다
        (
            crate::ui::geom::Modifiers::SHIFT,
            crate::ui::geom::Key::Delete,
            Command::Delete { permanent: true },
        ),
        (
            crate::ui::geom::Modifiers::CTRL,
            crate::ui::geom::Key::Backslash,
            Command::Split(SplitTo::Right),
        ),
        (
            ctrl_alt,
            crate::ui::geom::Key::ArrowRight,
            Command::Split(SplitTo::Right),
        ),
        (
            ctrl_alt,
            crate::ui::geom::Key::ArrowLeft,
            Command::Split(SplitTo::Left),
        ),
        (
            ctrl_alt,
            crate::ui::geom::Key::ArrowUp,
            Command::Split(SplitTo::Up),
        ),
        (
            ctrl_alt,
            crate::ui::geom::Key::ArrowDown,
            Command::Split(SplitTo::Down),
        ),
        (
            crate::ui::geom::Modifiers::CTRL,
            crate::ui::geom::Key::T,
            Command::NewTab,
        ),
        (
            crate::ui::geom::Modifiers::CTRL,
            crate::ui::geom::Key::W,
            Command::CloseTab,
        ),
        (
            crate::ui::geom::Modifiers::CTRL,
            crate::ui::geom::Key::B,
            Command::ToggleSidebar,
        ),
        (
            crate::ui::geom::Modifiers::CTRL,
            crate::ui::geom::Key::Z,
            Command::Undo,
        ),
        (
            crate::ui::geom::Modifiers::CTRL,
            crate::ui::geom::Key::P,
            Command::QuickOpen,
        ),
        (
            crate::ui::geom::Modifiers::ALT,
            crate::ui::geom::Key::ArrowLeft,
            Command::Back,
        ),
        (
            crate::ui::geom::Modifiers::ALT,
            crate::ui::geom::Key::ArrowRight,
            Command::Forward,
        ),
        (
            crate::ui::geom::Modifiers::ALT,
            crate::ui::geom::Key::ArrowUp,
            Command::Up,
        ),
        (
            crate::ui::geom::Modifiers::SHIFT,
            crate::ui::geom::Key::ArrowUp,
            Command::MoveSelection {
                down: false,
                extend: true,
            },
        ),
        (
            crate::ui::geom::Modifiers::SHIFT,
            crate::ui::geom::Key::ArrowDown,
            Command::MoveSelection {
                down: true,
                extend: true,
            },
        ),
        (
            crate::ui::geom::Modifiers::NONE,
            crate::ui::geom::Key::ArrowUp,
            Command::MoveSelection {
                down: false,
                extend: false,
            },
        ),
        (
            crate::ui::geom::Modifiers::NONE,
            crate::ui::geom::Key::ArrowDown,
            Command::MoveSelection {
                down: true,
                extend: false,
            },
        ),
        // 수식 키를 든 `Space`(창 시스템 메뉴의 `Alt+Space` 등)는 `poll_shortcuts`가 거른다
        (
            crate::ui::geom::Modifiers::NONE,
            crate::ui::geom::Key::Space,
            Command::TogglePreview,
        ),
        (
            crate::ui::geom::Modifiers::NONE,
            crate::ui::geom::Key::F5,
            Command::Refresh,
        ),
        (
            crate::ui::geom::Modifiers::NONE,
            crate::ui::geom::Key::F2,
            Command::Rename,
        ),
        (
            crate::ui::geom::Modifiers::NONE,
            crate::ui::geom::Key::Delete,
            Command::Delete { permanent: false },
        ),
        (
            crate::ui::geom::Modifiers::CTRL,
            crate::ui::geom::Key::C,
            Command::ClipboardCopy,
        ),
        (
            crate::ui::geom::Modifiers::CTRL,
            crate::ui::geom::Key::X,
            Command::ClipboardCut,
        ),
        (
            crate::ui::geom::Modifiers::CTRL,
            crate::ui::geom::Key::V,
            Command::ClipboardPaste,
        ),
    ]
}

/// 눌린 키 조합을 명령으로 바꾼다 (FR-12) — 수식 키는 정확히 같아야 한다.
/// 파일 목록을 대상으로 하는 명령은 파일 목록이 키를 쥔 때만 나간다
pub fn shortcut_command(
    modifiers: crate::ui::geom::Modifiers,
    key: crate::ui::geom::Key,
    owner: KeyOwner,
) -> Option<Command> {
    shortcut_table()
        .into_iter()
        .find(|(m, k, command)| {
            *m == modifiers
                && *k == key
                && (!targets_file_list(*command) || owner == KeyOwner::FileList)
        })
        .map(|(_, _, command)| command)
}

pub(crate) fn clamp_menu_pos(screen: (f32, f32), at: Point, size: (f32, f32)) -> Point {
    Point::new(
        at.x.min(screen.0 - size.0).max(0.0),
        at.y.min(screen.1 - size.1).max(0.0),
    )
}

pub(crate) fn submenu_pos(
    screen: (f32, f32),
    parent_x: (f32, f32),
    top: f32,
    size: (f32, f32),
) -> Point {
    let (left, right) = parent_x;
    let x = if right + size.0 > screen.0 && left - size.0 >= 0.0 {
        left - size.0
    } else {
        right
    };
    clamp_menu_pos(screen, Point::new(x, top), size)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::geom::{Key, Modifiers};

    #[test]
    fn 가장자리에서_연_메뉴는_화면_안으로_당겨진다() {
        let screen = (1200.0, 800.0);
        let size = (200.0, 240.0);
        assert_eq!(
            clamp_menu_pos(screen, Point::new(100.0, 100.0), size),
            Point::new(100.0, 100.0)
        );
        assert_eq!(
            clamp_menu_pos(screen, Point::new(1150.0, 780.0), size),
            Point::new(1000.0, 560.0)
        );
        assert_eq!(
            clamp_menu_pos(screen, Point::new(600.0, 400.0), (2000.0, 2000.0)),
            Point::new(0.0, 0.0),
            "화면보다 큰 메뉴는 왼쪽 위를 맞춘다 — 아래가 잘려도 첫 줄은 보인다"
        );
    }

    #[test]
    fn 오른쪽이_넘치면_하위_메뉴는_부모_왼쪽에_선다() {
        let screen = (1200.0, 800.0);
        let sub = (250.0, 200.0);
        assert_eq!(
            submenu_pos(screen, (100.0, 400.0), 300.0, sub),
            Point::new(400.0, 300.0)
        );
        let at = submenu_pos(screen, (900.0, 1200.0), 300.0, sub);
        assert_eq!(at, Point::new(650.0, 300.0));
        assert_eq!(
            submenu_pos(screen, (100.0, 1100.0), 700.0, sub),
            Point::new(950.0, 600.0),
            "양쪽 다 자리가 없으면 화면 안으로 당긴다"
        );
    }

    #[test]
    fn 키_조합은_표의_명령으로_바뀐다() {
        let ctrl_alt = Modifiers::CTRL | Modifiers::ALT;
        assert_eq!(
            shortcut_command(ctrl_alt, Key::ArrowRight, KeyOwner::FileList),
            Some(Command::Split(SplitTo::Right))
        );
        assert_eq!(
            shortcut_command(Modifiers::CTRL, Key::T, KeyOwner::Sidebar),
            Some(Command::NewTab)
        );
        assert_eq!(
            shortcut_command(
                Modifiers::CTRL | Modifiers::SHIFT,
                Key::Backslash,
                KeyOwner::FileList
            ),
            Some(Command::Split(SplitTo::Down))
        );
    }

    #[test]
    fn 수식_키가_다르거나_파일_목록이_키를_쥐지_않으면_명령이_없다() {
        assert_eq!(
            shortcut_command(Modifiers::ALT, Key::T, KeyOwner::FileList),
            None
        );
        assert_eq!(
            shortcut_command(Modifiers::ALT, Key::Space, KeyOwner::FileList),
            None
        );
        assert_eq!(
            shortcut_command(Modifiers::NONE, Key::Delete, KeyOwner::Sidebar),
            None
        );
        assert_eq!(
            shortcut_command(Modifiers::NONE, Key::Delete, KeyOwner::FileList),
            Some(Command::Delete { permanent: false })
        );
    }

    #[test]
    fn 네_방향은_축과_배치로_정확히_갈린다() {
        // 이 매핑이 틀리면 "왼쪽 분할"이 오른쪽에 패널을 만드는 식으로 조용히 어긋난다
        assert_eq!(
            SplitTo::Right.to_layout(),
            (SplitDir::Horizontal, SplitPlace::After)
        );
        assert_eq!(
            SplitTo::Left.to_layout(),
            (SplitDir::Horizontal, SplitPlace::Before)
        );
        assert_eq!(
            SplitTo::Up.to_layout(),
            (SplitDir::Vertical, SplitPlace::Before)
        );
        assert_eq!(
            SplitTo::Down.to_layout(),
            (SplitDir::Vertical, SplitPlace::After)
        );
    }

    #[test]
    fn 기존_분할_단축키는_뜻을_그대로_잇는다() {
        // Ctrl+\(좌우 분할) = 오른쪽, Ctrl+Shift+\(상하 분할) = 아래쪽 — 익힌 동작이 바뀌면 안 된다 (D4)
        let table = shortcut_table();
        let find = |modifiers, key| {
            table
                .iter()
                .find(|(m, k, _)| *m == modifiers && *k == key)
                .map(|(_, _, command)| *command)
        };
        assert_eq!(
            find(
                crate::ui::geom::Modifiers::CTRL,
                crate::ui::geom::Key::Backslash
            ),
            Some(Command::Split(SplitTo::Right))
        );
        assert_eq!(
            find(
                crate::ui::geom::Modifiers::CTRL | crate::ui::geom::Modifiers::SHIFT,
                crate::ui::geom::Key::Backslash
            ),
            Some(Command::Split(SplitTo::Down))
        );
    }

    #[test]
    fn 네_방향_단축키가_모두_배정돼_있다() {
        let table = shortcut_table();
        let ctrl_alt = crate::ui::geom::Modifiers::CTRL | crate::ui::geom::Modifiers::ALT;
        let find = |key| {
            table
                .iter()
                .find(|(m, k, _)| *m == ctrl_alt && *k == key)
                .map(|(_, _, command)| *command)
        };
        assert_eq!(
            find(crate::ui::geom::Key::ArrowRight),
            Some(Command::Split(SplitTo::Right))
        );
        assert_eq!(
            find(crate::ui::geom::Key::ArrowLeft),
            Some(Command::Split(SplitTo::Left))
        );
        assert_eq!(
            find(crate::ui::geom::Key::ArrowUp),
            Some(Command::Split(SplitTo::Up))
        );
        assert_eq!(
            find(crate::ui::geom::Key::ArrowDown),
            Some(Command::Split(SplitTo::Down))
        );
    }

    #[test]
    fn 같은_키_조합이_두_명령에_겹치지_않는다() {
        // 겹치면 표에서 앞선 것만 동작하고 뒤엣것은 조용히 죽는다
        let table = shortcut_table();
        for (index, (modifiers, key, _)) in table.iter().enumerate() {
            for (other_modifiers, other_key, command) in &table[index + 1..] {
                assert!(
                    !(modifiers == other_modifiers && key == other_key),
                    "{command:?}의 단축키가 앞선 항목과 겹친다"
                );
            }
        }
    }

    #[test]
    fn 키_소유는_마지막으로_누른_영역이_갖는다() {
        use KeyOwner::{FileList, Sidebar};
        // 앱이 막 떴을 때는 파일 목록이다 — 아무것도 누르지 않았다
        assert_eq!(KeyOwner::default(), FileList);
        // 누른 자리로 옮겨 간다
        assert_eq!(next_key_owner(FileList, Some(Sidebar)), Sidebar);
        assert_eq!(next_key_owner(Sidebar, Some(FileList)), FileList);
        // 누르지 않은 프레임에는 그대로다 — 마우스가 지나가기만 해서는 바뀌지 않는다
        assert_eq!(next_key_owner(Sidebar, None), Sidebar);
        assert_eq!(next_key_owner(FileList, None), FileList);
    }

    #[test]
    fn ctrl_z_는_되돌리기다() {
        let 찾은 = shortcut_table()
            .into_iter()
            .find(|(modifiers, key, _)| {
                *modifiers == crate::ui::geom::Modifiers::CTRL && *key == crate::ui::geom::Key::Z
            })
            .map(|(_, _, command)| command);
        assert_eq!(찾은, Some(Command::Undo));
    }

    #[test]
    fn 화살표는_선택_옮기기다() {
        // FR-77 — 무수식 ↑·↓ 는 한 걸음, Shift 를 들면 범위를 넓힌다
        let 찾기 = |modifiers, key| {
            shortcut_table()
                .into_iter()
                .find(|(m, k, _)| *m == modifiers && *k == key)
                .map(|(_, _, command)| command)
        };
        assert_eq!(
            찾기(
                crate::ui::geom::Modifiers::NONE,
                crate::ui::geom::Key::ArrowDown
            ),
            Some(Command::MoveSelection {
                down: true,
                extend: false
            })
        );
        assert_eq!(
            찾기(
                crate::ui::geom::Modifiers::SHIFT,
                crate::ui::geom::Key::ArrowUp
            ),
            Some(Command::MoveSelection {
                down: false,
                extend: true
            })
        );
    }

    #[test]
    fn shift_화살표가_화살표보다_앞이다() {
        let table = shortcut_table();
        let 자리 = |modifiers: crate::ui::geom::Modifiers, key| {
            table
                .iter()
                .position(|(m, k, _)| *m == modifiers && *k == key)
                .expect("표에 있어야 한다")
        };
        let ctrl_alt = crate::ui::geom::Modifiers::CTRL | crate::ui::geom::Modifiers::ALT;
        for key in [
            crate::ui::geom::Key::ArrowUp,
            crate::ui::geom::Key::ArrowDown,
        ] {
            let plain = 자리(crate::ui::geom::Modifiers::NONE, key);
            assert!(
                자리(crate::ui::geom::Modifiers::SHIFT, key) < plain,
                "{key:?}"
            );
            assert!(자리(ctrl_alt, key) < plain, "{key:?}");
        }
        assert!(
            자리(
                crate::ui::geom::Modifiers::ALT,
                crate::ui::geom::Key::ArrowUp
            ) < 자리(
                crate::ui::geom::Modifiers::NONE,
                crate::ui::geom::Key::ArrowUp
            )
        );
    }

    #[test]
    fn ctrl_p_는_빠른_이동이다() {
        // FR-75 — 파일 목록이 키를 갖지 않아도(사이드바를 누른 뒤에도) 열린다
        let 찾은 = shortcut_table()
            .into_iter()
            .find(|(modifiers, key, _)| {
                *modifiers == crate::ui::geom::Modifiers::CTRL && *key == crate::ui::geom::Key::P
            })
            .map(|(_, _, command)| command);
        assert_eq!(찾은, Some(Command::QuickOpen));
        assert!(!targets_file_list(Command::QuickOpen));
    }

    #[test]
    fn 되돌리기는_파일_목록이_키를_가질_때만_나간다() {
        // 사용자 답 Q3 — 사이드바·주소창이 키를 쥔 동안의 `Ctrl+Z` 는 되돌리기가 아니다
        assert!(targets_file_list(Command::Undo));
    }

    #[test]
    fn 파일_대상_명령만_키_소유를_가린다() {
        // 고른 항목을 건드리는 명령만 파일 목록이 키를 쥔 때 나간다 (FR-12) —
        // 사이드바를 누른 뒤 `Delete`를 눌렀는데 파일이 지워지면 안 된다.
        // 나머지(탐색·분할·탭·보기)는 어느 쪽을 눌렀든 활성 패널로 간다
        let 파일_대상: Vec<Command> = shortcut_table()
            .into_iter()
            .map(|(_, _, command)| command)
            .filter(|command| targets_file_list(*command))
            .collect();
        assert_eq!(
            파일_대상,
            vec![
                Command::Delete { permanent: true },
                Command::Undo,
                Command::MoveSelection {
                    down: false,
                    extend: true
                },
                Command::MoveSelection {
                    down: true,
                    extend: true
                },
                Command::MoveSelection {
                    down: false,
                    extend: false
                },
                Command::MoveSelection {
                    down: true,
                    extend: false
                },
                Command::Rename,
                Command::Delete { permanent: false },
                Command::ClipboardCopy,
                Command::ClipboardCut,
                Command::ClipboardPaste,
            ]
        );
        // 새 폴더는 **고른 것이 아니라 보고 있는 폴더**가 대상이라 여기 없다
        assert!(!targets_file_list(Command::NewFolder));
    }

    #[test]
    fn fr12_요청한_단축키_열하나가_모두_있다() {
        // 사용자가 적어 준 목록 그대로다 (FR-12 — 2026-08-22 요청)
        let table = shortcut_table();
        let 찾기 = |modifiers, key| {
            table
                .iter()
                .find(|(m, k, _)| *m == modifiers && *k == key)
                .map(|(_, _, command)| *command)
        };
        let ctrl = crate::ui::geom::Modifiers::CTRL;
        let ctrl_shift = crate::ui::geom::Modifiers::CTRL | crate::ui::geom::Modifiers::SHIFT;
        let none = crate::ui::geom::Modifiers::NONE;
        assert_eq!(
            찾기(ctrl_shift, crate::ui::geom::Key::N),
            Some(Command::NewFolder)
        );
        assert_eq!(
            찾기(
                crate::ui::geom::Modifiers::ALT,
                crate::ui::geom::Key::ArrowLeft
            ),
            Some(Command::Back)
        );
        assert_eq!(
            찾기(
                crate::ui::geom::Modifiers::ALT,
                crate::ui::geom::Key::ArrowRight
            ),
            Some(Command::Forward)
        );
        assert_eq!(
            찾기(
                crate::ui::geom::Modifiers::ALT,
                crate::ui::geom::Key::ArrowUp
            ),
            Some(Command::Up)
        );
        assert_eq!(찾기(none, crate::ui::geom::Key::F5), Some(Command::Refresh));
        assert_eq!(찾기(none, crate::ui::geom::Key::F2), Some(Command::Rename));
        assert_eq!(
            찾기(none, crate::ui::geom::Key::Delete),
            Some(Command::Delete { permanent: false })
        );
        assert_eq!(
            찾기(
                crate::ui::geom::Modifiers::SHIFT,
                crate::ui::geom::Key::Delete
            ),
            Some(Command::Delete { permanent: true })
        );
        assert_eq!(
            찾기(ctrl, crate::ui::geom::Key::C),
            Some(Command::ClipboardCopy)
        );
        assert_eq!(
            찾기(ctrl, crate::ui::geom::Key::X),
            Some(Command::ClipboardCut)
        );
        assert_eq!(
            찾기(ctrl, crate::ui::geom::Key::V),
            Some(Command::ClipboardPaste)
        );
    }

    #[test]
    fn 클립보드_키는_표의_명령이다() {
        use crate::ui::geom::{Key, Modifiers};
        let 누름 = |key| shortcut_command(Modifiers::CTRL, key, KeyOwner::FileList);
        assert_eq!(누름(Key::C), Some(Command::ClipboardCopy));
        assert_eq!(누름(Key::X), Some(Command::ClipboardCut));
        assert_eq!(누름(Key::V), Some(Command::ClipboardPaste));
        assert_eq!(
            shortcut_command(Modifiers::CTRL, Key::V, KeyOwner::Sidebar),
            None,
            "사이드바가 키를 쥐면 붙여넣지 않는다"
        );
    }

    #[test]
    fn ctrl_없는_c_는_명령이_아니다() {
        use crate::ui::geom::{Key, Modifiers};
        for key in [Key::C, Key::X, Key::V] {
            assert_eq!(
                shortcut_command(Modifiers::NONE, key, KeyOwner::FileList),
                None
            );
            assert_eq!(
                shortcut_command(Modifiers::CTRL | Modifiers::SHIFT, key, KeyOwner::FileList),
                None
            );
        }
    }

    #[test]
    fn shift_delete가_delete보다_앞선다() {
        // 수식 키가 많은 조합을 먼저 본다는 이 표의 규칙 그대로다 — 뒤집히면
        // 영구 삭제가 휴지통 이동으로 읽힌다
        let table = shortcut_table();
        let 자리 = |modifiers, key| {
            table
                .iter()
                .position(|(m, k, _)| *m == modifiers && *k == key)
                .expect("표에 있어야 한다")
        };
        assert!(
            자리(
                crate::ui::geom::Modifiers::SHIFT,
                crate::ui::geom::Key::Delete
            ) < 자리(
                crate::ui::geom::Modifiers::NONE,
                crate::ui::geom::Key::Delete
            )
        );
        // 새 폴더도 같은 규칙 — `Ctrl+Shift+N`이 있고 `Ctrl+N`은 두지 않았다
        assert!(!table.iter().any(
            |(m, k, _)| *m == crate::ui::geom::Modifiers::CTRL && *k == crate::ui::geom::Key::N
        ));
    }

    #[test]
    fn fr12_기본_단축키가_모두_들어_있다() {
        // 네 방향 Ctrl+Alt 조합은 `네_방향_단축키가_모두_배정돼_있다`가 따로 덮는다
        let table = shortcut_table();
        let has = |modifiers, key| table.iter().any(|(m, k, _)| *m == modifiers && *k == key);
        assert!(has(
            crate::ui::geom::Modifiers::CTRL,
            crate::ui::geom::Key::T
        )); // 새 탭
        assert!(has(
            crate::ui::geom::Modifiers::CTRL,
            crate::ui::geom::Key::W
        )); // 탭 닫기
        assert!(has(
            crate::ui::geom::Modifiers::ALT,
            crate::ui::geom::Key::ArrowLeft
        )); // 뒤로
        assert!(has(
            crate::ui::geom::Modifiers::ALT,
            crate::ui::geom::Key::ArrowRight
        )); // 앞으로
        assert!(has(
            crate::ui::geom::Modifiers::NONE,
            crate::ui::geom::Key::F5
        )); // 새로 고침
        assert!(has(
            crate::ui::geom::Modifiers::CTRL,
            crate::ui::geom::Key::Backslash
        )); // 오른쪽 분할
        assert!(has(
            crate::ui::geom::Modifiers::CTRL | crate::ui::geom::Modifiers::SHIFT,
            crate::ui::geom::Key::Backslash
        )); // 아래쪽 분할
    }

    #[test]
    fn 마지막_패널_하나는_닫을_수_없다() {
        // FR-2 — 이 조건이 뒤집히면 마지막 패널을 닫아 빈 화면이 된다
        assert!(!PanelMenuState::for_panes(1).can_close_panel);
        assert!(PanelMenuState::for_panes(2).can_close_panel);
        assert!(PanelMenuState::for_panes(4).can_close_panel);
        // 패널이 0개인 상태는 정상 흐름에 없지만, 그때도 닫기를 열어주면 안 된다
        assert!(!PanelMenuState::for_panes(0).can_close_panel);
    }

    #[test]
    fn zip_탭이면_새_파일_새_폴더가_흐리다() {
        use crate::panel::tabs::TabSource;
        let local = TabSource::Local(std::path::PathBuf::from(r"C:\작업"));
        let zip = TabSource::Zip {
            archive: std::path::PathBuf::from(r"C:\작업\자료.zip"),
            inner: String::new(),
        };
        assert!(PanelMenuState::for_tab(1, Some(&local)).can_write);
        assert!(!PanelMenuState::for_tab(1, Some(&zip)).can_write);
        assert!(!PanelMenuState::for_tab(1, None).can_write);
        assert!(PanelMenuState::for_tab(2, Some(&zip)).can_close_panel);
    }

    #[test]
    fn 메뉴_바가_없어도_단축키는_모두_살아_있다() {
        // 메뉴 바를 지우면서 잃은 것이 없어야 한다 — 이동·탭 명령은 이제 단축키와
        // 주소창·탭 스트립 버튼으로만 닿는다
        let table = shortcut_table();
        for command in [
            Command::NewTab,
            Command::CloseTab,
            Command::Back,
            Command::Forward,
            Command::Up,
            Command::Refresh,
            Command::ClosePanel,
            Command::ToggleSidebar,
        ] {
            assert!(
                table.iter().any(|(_, _, c)| *c == command),
                "{command:?}의 단축키가 사라졌다"
            );
        }
    }

    #[test]
    fn 무수식_키는_정해진_것뿐이다() {
        // 수식 키 없이 받는 키는 이 목록뿐이다 (FR-12·FR-77). 글자 키를 여기 더하면
        let 무수식: Vec<crate::ui::geom::Key> = shortcut_table()
            .into_iter()
            .filter(|(modifiers, ..)| *modifiers == crate::ui::geom::Modifiers::NONE)
            .map(|(_, key, _)| key)
            .collect();
        assert_eq!(
            무수식,
            vec![
                crate::ui::geom::Key::ArrowUp,
                crate::ui::geom::Key::ArrowDown,
                crate::ui::geom::Key::Space,
                crate::ui::geom::Key::F5,
                crate::ui::geom::Key::F2,
                crate::ui::geom::Key::Delete
            ]
        );
    }

    #[test]
    fn 비교_줄은_후보가_하나면_바로_켠다() {
        // FR-79 — 다른 로컬 패널이 하나뿐이면 고를 것 없이 곧바로 비교한다
        assert_eq!(
            CompareMenu::With(PanelId(2)).direct_command(),
            Some(Command::CompareWith(PanelId(2)))
        );
    }

    #[test]
    fn 비교_명령은_파일_대상이_아니다() {
        assert!(!targets_file_list(Command::CompareWith(PanelId(1))));
        assert!(!targets_file_list(Command::CompareOff));
        assert!(!targets_file_list(Command::SelectCompareOnly));
    }
}
