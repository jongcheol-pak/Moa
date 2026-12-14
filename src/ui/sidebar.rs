//! 좌측 사이드바 — 워크스페이스 2줄 카드 목록(FR-15~FR-19)과 그 아래 **연결 섹션**(FR-28·FR-33)을
//! 한 스크롤에 잇는다. 원본 디자인도 사이드바 전체가 한 컬럼이라, 워크스페이스가 많으면
//! 연결 섹션이 아래로 밀리며 함께 스크롤된다.
//!
//! 아래 시각 상수·색은 egui 이식 이전 Win32 판에서 **그대로 옮겨 온 값**이다
//! (part2 D3 — 사용자가 승인한 화면이라 이식에서 임의로 바꾸지 않는다).
//! 폭 토큰만 `app::settings`가 소유한다(세션 저장값 검증이 같은 범위를 쓰기 때문).
//!
//! 이 위젯은 워크스페이스를 **소유하지 않는다** — 목록을 받아 그리고,
//! 사용자 조작은 `SidebarAction` 값으로 돌려준다. 실제 변경은 `ui::app`이 한다.
use crate::app::workspace::WorkspaceList;
use crate::fs::icons::IconCache;
use crate::remote::sites::SiteStore;
use crate::remote::types::{SiteId, SiteRecord};
use crate::ui::icon_tex::IconTextures;
use crate::ui::theme;

pub mod egui_view;
#[allow(unused_imports)]
pub use egui_view::*;

// ── 시각 토큰 (plan `## 시각 요소 분해` 1:1, 96DPI 기준 고정 px) ──
const HEADER_HEIGHT: f32 = 36.0;
const HEADER_FONT_PX: f32 = 14.0;
/// 새 워크스페이스 버튼 — 헤더 우측
const PLUS_SIZE: f32 = 24.0;
const PLUS_MARGIN: f32 = 8.0;
const ITEM_HEIGHT: f32 = 60.0;
const ITEM_GAP: f32 = 4.0;
/// 항목 하나가 차지하는 세로 간격(높이 + 아래 여백)
const ITEM_PITCH: f32 = ITEM_HEIGHT + ITEM_GAP;
const ITEM_MARGIN_X: f32 = 8.0;
const ACCENT_BAR_WIDTH: f32 = 3.0;
const ICON_SIZE: f32 = 16.0;
const ICON_X: f32 = 12.0;
const TEXT_X: f32 = 38.0;
const NAME_TOP: f32 = 12.0;
const NAME_FONT_PX: f32 = 15.0;
const SUBTITLE_GAP: f32 = 6.0;
const SUBTITLE_FONT_PX: f32 = 13.0;
/// 텍스트 우측 여백 — 이름·부제가 카드 오른쪽 끝에 닿지 않게 한다(현행과 같은 값)
const TEXT_RIGHT_PAD: f32 = 8.0;

// ── 연결 섹션 시각 토큰 (원본 `FileExplorer-FTP.dc.html:57-69`) ──
/// 연결 헤더가 워크스페이스 목록과 떨어지는 간격 (`margin-top:14px`)
const CONNECT_HEADER_TOP: f32 = 14.0;
/// 새로 고침 글리프 크기 — `+`(15px)보다 한 단계 작다 (인벤토리 #2)
const REFRESH_FONT_PX: f32 = 14.0;
/// 사이드바의 `+` 글리프 크기 — **탭 스트립의 새 탭 버튼과 같은 값**이다 (사용자 결정).
///
/// 원본은 연결 `+`만 15px였지만(인벤토리 #3, `:61`), 같은 뜻의 버튼이 자리마다 다른 크기·
/// 다른 글리프로 그려지면 하나의 앱으로 보이지 않는다. 글리프도 `egui_phosphor`의 `PLUS`로
/// 맞춘다 — ASCII `+`는 본문 글꼴에서 와 획 두께·여백이 아이콘과 다르다
const PLUS_ICON_PX: f32 = 12.0;
/// 헤더 우측 두 버튼 사이 간격
const HEADER_BUTTON_GAP: f32 = 2.0;
/// 사이트 행 높이·행간 (인벤토리 #4)
const SITE_ROW_HEIGHT: f32 = 36.0;
const SITE_ROW_GAP: f32 = 2.0;
/// 사이트 행 좌우 여백과 요소 사이 간격
const SITE_PAD_X: f32 = 8.0;
const SITE_GAP: f32 = 8.0;
/// 선택된 사이트의 왼쪽 강조 테두리 두께
const SITE_EDGE_WIDTH: f32 = 2.0;
/// 상태 점 지름
const SITE_DOT: f32 = 7.0;
/// 사이트 이름·프로토콜 글자 크기 (인벤토리 #4·#5)
const SITE_NAME_PX: f32 = 13.0;
const SITE_PROTO_PX: f32 = 12.0;
/// 연결 메뉴 폭·캡션 (인벤토리 #6, 원본 `:367-368`)
const CONNECT_MENU_WIDTH: f32 = 246.0;
/// 사이트 우클릭 메뉴 폭 (인벤토리 #9, 원본 `:355`)
const SITE_MENU_WIDTH: f32 = 180.0;
/// 두 메뉴가 함께 쓰는 캡션 글자 크기 (원본 `:368`·`:371`).
/// 행 높이는 여기서 정하지 않는다 — `theme::menu_style`이 세운 공통 값(`MENU_ITEM_HEIGHT`)을 따른다
const MENU_CAPTION_PX: f32 = 12.0;
/// 사이트 컨텍스트 메뉴의 삭제 옆에 붙는 단축키 표기 (인벤토리 #10)
const DELETE_SITE_SHORTCUT: &str = "Del";

/// 사이드바에서 올라온 사용자 조작. 목록을 바꾸는 일은 전부 호출부의 몫이다.
///
/// 폭 변경은 조작으로 올리지 않는다 — egui `Panel`이 폭을 스스로 관리하고 범위까지 클램프하므로,
/// 호출부가 그린 뒤 `response.rect.width()`로 읽으면 된다(왕복시키면 같은 값이 두 곳에 생긴다)
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SidebarAction {
    Select(usize),
    Add,
    Rename(usize, String),
    Remove(usize),
    /// `from` 항목을 목록의 `to` 자리로 옮긴다 (`WorkspaceList::reorder`와 같은 계약)
    Reorder(usize, usize),

    // ── 연결 섹션 (FR-28·FR-33, 인벤토리 #1~10) ──
    /// 사이트 행 클릭 — 고르기만 한다
    SelectSite(SiteId),
    /// 사이트 행 더블클릭·연결 메뉴 선택 — 이 사이트로 연결한다 (인벤토리 #4·#7)
    ConnectSite(SiteId),
    /// **목록에서 지운다** — 그 사이트의 연결·원격 탭·전송 큐 항목을 함께 걷어낸다 (FR-29).
    /// 사이트 기록만은 사이트 관리자에 남아 되돌릴 수 있다 (인벤토리 #10)
    RemoveSite(SiteId),
    /// 헤더 `⟳` (인벤토리 #2)
    RefreshSites,
    /// 헤더 `+` (인벤토리 #3) — 연결 메뉴는 사이드바가 직접 띄우므로 이 조작은
    /// 메뉴가 열렸다는 사실만 알린다(호출부가 상태 줄 등에 쓸 수 있다)
    OpenConnectMenu,
    /// `사이트 관리자` (인벤토리 #8 — 문구는 2026-08-20에 원본과 갈렸다) — 관리자를 연다
    OpenSiteManager,
}

/// 사이드바의 화면 상태 — 편집 중인 이름과 드래그만 갖는다
pub struct WorkspaceSidebar {
    /// 연결 섹션에서 고른 사이트 — 왼쪽 강조 테두리가 붙는다 (인벤토리 #4)
    selected_site: Option<SiteId>,
    /// 인라인 편집 중인 (인덱스, 입력 중인 이름)
    editing: Option<(usize, String)>,
    /// 편집을 시작한 프레임에 입력칸으로 포커스를 옮기기 위한 표시
    focus_edit: bool,
    /// 새로 추가한 워크스페이스를 다음 프레임에 편집 상태로 만든다.
    /// 추가는 호출부가 처리하므로, 새 항목의 인덱스는 다음 프레임에야 알 수 있다 (FR-16)
    edit_added: bool,
    /// 무수식 키(`F2`)를 지금 이 사이드바가 갖는가 (FR-12) — 호출부가 프레임마다 알려 준다.
    ///
    /// 이 값을 여기 드는 것은 상태를 늘리려는 것이 아니라 **인자 수 때문**이다
    /// (`set_owns_keys` 주석)
    owns_keys: bool,
    drag: Option<Drag>,
}

impl Default for WorkspaceSidebar {
    fn default() -> WorkspaceSidebar {
        WorkspaceSidebar::new()
    }
}

impl WorkspaceSidebar {
    pub fn new() -> WorkspaceSidebar {
        WorkspaceSidebar {
            selected_site: None,
            editing: None,
            focus_edit: false,
            edit_added: false,
            owns_keys: false,
            drag: None,
        }
    }

    /// 사이드바를 그리고 이번 프레임의 조작을 **발생 순서대로** 돌려준다.
    ///
    /// 한 프레임에 조작이 둘 이상 겹칠 수 있어 목록으로 돌려준다 —
    /// 이름을 고치다가 다른 항목을 클릭하면 커밋(`Rename`)과 전환(`Select`)이 함께 일어나고,
    /// 하나만 남기면 둘 중 하나가 조용히 사라진다. 각 조작이 대상 인덱스를 품고 있어
    /// 처리 순서가 뒤바뀌어도 결과는 같다
    /// 무수식 키(`F2`)를 지금 이 사이드바가 갖는지 알린다 (FR-12) — **`show` 직전에 부른다**.
    ///
    /// `show`의 인자로 받지 않는 이유: 그 함수의 인자가 이미 일곱이라 하나만 더해도 clippy가
    /// 막는다(`ui::panel::apply_display_rules`와 같은 처리).
    ///
    /// 사이드바가 스스로 판정하지 않는 이유: "마지막으로 누른 영역"은 사이드바와 패널을 함께
    /// 보는 쪽(`ui::app`)만 알 수 있다
    pub fn set_owns_keys(&mut self, owns: bool) {
        self.owns_keys = owns;
    }

    pub fn edit_after_add(&mut self) {
        self.edit_added = true;
    }

    /// 메뉴 "이름 바꾸기" 진입점 — 사이드바 안의 F2·컨텍스트 메뉴와 같은 편집을 연다
    pub fn start_rename(&mut self, index: usize, list: &WorkspaceList) {
        self.begin_edit(index, list);
    }

    fn begin_edit(&mut self, index: usize, list: &WorkspaceList) {
        let Some(item) = list.items().get(index) else {
            return;
        };
        self.editing = Some((index, item.name.clone()));
        self.focus_edit = true;
    }
}

/// 포인터 y가 가리키는 **삽입 위치**(0..=count) — 카드 중앙보다 아래면 그 뒤에 넣는다
fn insert_index_at(y: f32, first_top: f32, count: usize) -> usize {
    if count == 0 {
        return 0;
    }
    let raw = ((y - first_top) / ITEM_PITCH).floor();
    let index = raw.clamp(0.0, count as f32 - 1.0) as usize;
    let center = first_top + index as f32 * ITEM_PITCH + ITEM_HEIGHT / 2.0;
    if y > center { index + 1 } else { index }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 연결_섹션_문구는_인벤토리_원문_그대로다() {
        // 인벤토리 #1·#6·#8·#10 — 다듬으면 화면과 명세가 갈린다.
        // **카탈로그를 거쳐도 한국어 값은 원문이어야 한다** — 그것을 여기서 잡는다
        let _guard =
            crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
        assert_eq!(crate::i18n::connect(), "연결");
        assert_eq!(crate::i18n::sidebar_saved_sites(), "등록된 사이트");
        // 이 항목만 **원본과 갈린다** — 사용자 요청(2026-08-20)으로 문구를 바꿨다 (FR-59)
        assert_eq!(crate::i18n::sidebar_site_manager(), "사이트 관리자");
        assert_eq!(crate::i18n::delete(), "삭제");
        assert_eq!(DELETE_SITE_SHORTCUT, "Del");
    }

    #[test]
    fn 연결_섹션_치수는_원본과_같다() {
        // 인벤토리 #4·#5·#6·#9 · 시각 속성 표
        assert_eq!(SITE_ROW_HEIGHT, 36.0);
        assert_eq!(SITE_DOT, 7.0);
        assert_eq!(SITE_EDGE_WIDTH, 2.0);
        assert_eq!(SITE_PROTO_PX, 12.0);
        assert_eq!(CONNECT_HEADER_TOP, 14.0);
        assert_eq!(REFRESH_FONT_PX, 14.0);
        // `+`는 원본(15px)이 아니라 **탭 스트립의 새 탭 버튼과 같은 크기**를 쓴다 (사용자 결정)
        assert_eq!(PLUS_ICON_PX, 12.0);
        assert_eq!(CONNECT_MENU_WIDTH, 246.0);
        assert_eq!(SITE_MENU_WIDTH, 180.0);
        assert_eq!(theme::MENU_ITEM_HEIGHT, 28.0);
    }

    #[test]
    fn 사이드바_기본_폭은_260이다() {
        // Acceptance ⑤ · D24 — 저장된 폭이 있으면 그것이 이긴다(세션 복원이 덮어쓴다)
        assert_eq!(crate::app::settings::SIDEBAR_DEFAULT_WIDTH, 260);
    }

    #[test]
    fn 삽입_위치는_카드_중앙을_기준으로_갈린다() {
        let top = 100.0;
        // 첫 카드 위쪽 절반 → 0번 앞
        assert_eq!(insert_index_at(top + 5.0, top, 3), 0);
        // 첫 카드 아래쪽 절반 → 0번 뒤
        assert_eq!(insert_index_at(top + ITEM_HEIGHT - 5.0, top, 3), 1);
        // 둘째 카드 아래쪽 절반 → 1번 뒤
        assert_eq!(
            insert_index_at(top + ITEM_PITCH + ITEM_HEIGHT - 5.0, top, 3),
            2
        );
    }

    #[test]
    fn 목록_밖_좌표는_양_끝으로_클램프된다() {
        let top = 100.0;
        assert_eq!(insert_index_at(top - 500.0, top, 3), 0);
        assert_eq!(insert_index_at(top + 5000.0, top, 3), 3);
        // 빈 목록은 항상 0
        assert_eq!(insert_index_at(top, top, 0), 0);
    }

    mod egui_view;
}
