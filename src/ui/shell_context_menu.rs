use crate::fs::shell_menu::{ShellMenuItem, SubmenuHandle};
use crate::ui::theme;
use crate::ui::widgets;

/// 메뉴 **최소** 폭 — 우측 단축키 열이 있어 원격 메뉴(180)보다 넓다.
///
/// 실제 폭은 `menu_width`가 정한다 — 아이콘 줄의 이름이 더 넓으면 그만큼 벌어진다
pub const MENU_MIN_WIDTH: f32 = 260.0;

/// 아이콘 줄의 높이 — 일반 줄보다 조금 높다(기준 이미지가 그렇다)
/// 아이콘 줄 라벨 글자 크기 — 항목 줄보다 작게 둔다(아이콘이 주인공이고 라벨은 이름표다)
pub(crate) const ACTION_LABEL_PX: f32 = 12.0;
/// 아이콘과 그 아래 라벨 사이
pub(crate) const ACTION_LABEL_GAP: f32 = 3.0;
/// 라벨이 칸 좌우 끝에 닿지 않게 두는 여백 — 옆 칸 이름과 붙어 보이지 않게 한다
pub(crate) const ACTION_LABEL_PAD_X: f32 = 3.0;
/// 아이콘 줄 높이 — **아이콘 아래에 이름이 붙는다**(2026-08-22 사용자 요청, 기준 이미지와 같다).
/// 종전에는 아이콘만 두고 이름을 툴팁으로만 보였는데, 무엇인지 알려면 하나씩 올려 봐야 했다
pub(crate) const ACTION_ROW_HEIGHT: f32 =
    ACTION_ICON_PX + ACTION_LABEL_GAP + ACTION_LABEL_PX + 12.0;

/// 아이콘 줄에서 아이콘 글자 크기
pub(crate) const ACTION_ICON_PX: f32 = 16.0;

/// **앱이 모은 하위 메뉴**의 종류 (FR-8).
///
/// 셸이 준 하위 메뉴(`SubmenuHandle`)와 다르다 — 그쪽은 실재 `HMENU`를 가리키고 이쪽은
/// 우리가 항목을 골라 담은 묶음이다. 그래서 둘을 한 값으로 합치지 않는다.
///
/// 셋이던 것을 하나로 모은 것은 **네 번째(`업로드`)가 생겼기 때문**이다 — 종류가 늘 때마다
/// `ShellMenuPick`·`ShellMenuRow`·`OpenSubmenu`·`ExpandTarget` 네 자리를 각각 고쳐야 했고,
/// 그 비용이 「어느 묶음이 열리는지 값으로 감추지 않는다」는 이득을 넘겼다(공통화 문턱 3회를
/// 이미 넘겼다 — 2026-08-26 Deferred 항목의 재검토 조건).
///
/// **라벨과 글리프는 여기 두고 자리(차례)는 두지 않는다** — 셋의 차례 처리가 균일하지 않다:
/// `Compress`·`Extract`는 `arrange`의 표준 벡터에 차례 6으로 들어가지만 `Extensions`는
/// 그 벡터 밖에서 구분선과 함께 맨 뒤에 붙는다. 자리는 지금처럼 `arrange`가 정한다
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VirtualSubmenu {
    /// 설치된 셸 확장을 한 겹으로 묶은 것
    Extensions,
    /// `다음으로 압축` (2026-08-26)
    Compress,
    /// `압축 풀기` — `Compress`와 **같은 차례(6)를 번갈아 쓴다**(압축 파일을 골랐으면 이쪽) (2026-08-26)
    Extract,
    /// `업로드` — 같은 워크스페이스에서 **연결된 원격 탭**들을 모은 것 (2026-08-28).
    ///
    /// 앞의 셋과 달리 재료가 셸이 아니라 **앱의 탭 목록**에서 온다. 연결된 탭이 하나도
    /// 없으면 줄은 서되 흐리고 펼쳐지지 않는다(`ShellMenuRow::Virtual`의 `enabled`)
    Upload,
}

impl VirtualSubmenu {
    /// 그 줄에 적을 문구
    pub(crate) fn label(self) -> &'static str {
        match self {
            VirtualSubmenu::Extensions => crate::i18n::menu_app_extensions(),
            VirtualSubmenu::Compress => crate::i18n::menu_compress_to(),
            VirtualSubmenu::Extract => crate::i18n::menu_extract_to(),
            VirtualSubmenu::Upload => crate::i18n::menu_upload(),
        }
    }

    pub(crate) fn glyph(self) -> crate::ui::icon::Icon {
        use crate::ui::icon::Icon;
        match self {
            VirtualSubmenu::Extensions => Icon::PuzzlePiece,
            VirtualSubmenu::Compress => Icon::FileZip,
            VirtualSubmenu::Extract => Icon::FileArchive,
            VirtualSubmenu::Upload => Icon::UploadSimple,
        }
    }
}

/// 사용자가 이 메뉴에서 고른 것 — 실행은 `ui::app`이 한다
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShellMenuPick {
    /// 위쪽 아이콘 줄에서 골랐다
    Action(MenuAction),
    /// 셸이 준 항목을 골랐다 — 그 명령 번호를 `ShellMenu::invoke`에 넘긴다
    Command(u32),
    /// 셸이 준 하위 메뉴를 펼친다
    Expand(SubmenuHandle),
    /// **앱이 모은 하위 메뉴**를 펼친다 — 셸 손잡이(`Expand`)가 아니라 우리가 세운 묶음이다.
    ///
    /// 어느 묶음인지는 값이 그대로 들고 있어(`ExpandVirtual(Extensions)`) `match`가 여전히
    /// 종류별로 갈린다 — 감추는 것이 아니라 네 자리(`Pick`·`Row`·`OpenSubmenu`·`ExpandTarget`)에
    /// 흩어져 있던 같은 갈래를 하나로 모은 것이다
    ExpandVirtual(VirtualSubmenu),
    /// 업로드 하위 메뉴에서 **어느 원격 탭으로 보낼지** 골랐다 (2026-08-28).
    ///
    /// 값은 `ui::app`이 모은 목록에서의 자리 번호다 — 그 목록은 메뉴를 여는 순간 굳으므로
    /// 번호로 되짚어도 어긋나지 않는다(셸 명령 번호와 같은 성질이다)
    UploadTo(usize),
    /// **Windows 기본 압축**을 고랐다 (`fs::zip_shell`).
    ///
    /// 셸 명령 번호가 없다 — 그 항목은 메뉴로 오지 않아 `SendTo`에서 직접 얻는다(D13-3)
    CompressZip,
    /// 앱이 스스로 세운 줄을 골랐다
    App(AppMenuItem),
    /// **하위 메뉴가 없는 줄에 마우스가 얹혔다** — 펼쳐 둔 하위 메뉴를 접는다.
    ///
    /// 마우스를 올리면 펼치는 규칙(2026-08-26)의 짝이다. 접지 않으면 마우스가 다른 줄로
    /// 가도 하위 팝업이 남아 **어느 줄의 것인지 알 수 없게 된다**(탐색기·패널 메뉴 둘 다 접는다)
    CollapseSubmenu,
    /// 종전 Windows 표준 메뉴를 연다
    ShowMore,
}

/// 셸이 주지 않아 **앱이 스스로 세우는 줄** (FR-8 재개정).
///
/// 셸의 비슷한 항목을 쓰지 않는 이유가 **셋 다 다르다** — `즐겨찾기에 추가`는 셸 것이
/// **탐색기 홈**을 가리켜 이 앱의 즐겨찾기(FR-56)와 다른 곳이고, `새 탭에서 열기`는 셸이
/// 아예 주지 않으며, `붙여넣기`는 셸이 **클립보드가 비면 그 줄 자체를 주지 않아** 흐린
/// 상태를 만들 수 없다(2026-08-26 사용자 선택: 항상 보이고 비었으면 흐리게)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppMenuItem {
    /// 이 폴더를 앱 즐겨찾기에 담는다 (FR-56)
    AddFavorite,
    /// 이 폴더를 앱의 새 탭에서 연다 (FR-3)
    OpenInNewTab,
    /// 클립보드에 담긴 것을 이 폴더에 붙여넣는다 (FR-12·FR-64 — 2026-08-26).
    ///
    /// **빈 곳 우클릭에서만 선다** — 탐색기도 파일을 골랐을 때는 이 줄을 보이지 않는다.
    /// 그 게이트는 [`arrange`](crate::ui::app)가 진다
    Paste,
    /// 고른 것들의 이름을 한꺼번에 바꾸는 대화를 연다 (FR-73).
    ///
    /// **둘 이상 골랐을 때만 선다** — 하나면 아이콘 줄의 `이름 바꾸기`(인라인 편집)가 그 자리다
    BulkRename,
}

impl AppMenuItem {
    /// 상위 목록에서의 차례 — 셸 표준 항목과 같은 축이다(plan 「기준 항목 차례」)
    pub fn order(self) -> u8 {
        match self {
            // **배경 메뉴에서 맨 위다** — 그 표의 차례는 `붙여넣기`(1)·`새로 만들기`(3)·
            // `속성`(4)이고 1이 비어 있었다
            AppMenuItem::Paste => 1,
            AppMenuItem::OpenInNewTab => 2,
            AppMenuItem::AddFavorite => 7,
            // 차례 8은 `시작 화면에 고정`이 빠진 뒤 비어 있던 자리다
            AppMenuItem::BulkRename => 8,
        }
    }

    /// 오른쪽 끝에 적을 단축키 — 없으면 빈 글이다.
    ///
    /// 셸 줄은 자기 것을 들고 오지만(`ShellMenuItem::shortcut`) 앱 줄에는 그 필드가 없어
    /// 종전에는 그 칸이 언제나 비어 있었다 (2026-08-26)
    pub fn shortcut(self) -> &'static str {
        match self {
            AppMenuItem::Paste => "Ctrl+V",
            // 둘 이상 고르고 `F2`를 눌러도 같은 대화가 열린다
            AppMenuItem::BulkRename => "F2",
            AppMenuItem::OpenInNewTab | AppMenuItem::AddFavorite => "",
        }
    }

    /// 화면에 보일 문구
    pub fn label(self) -> &'static str {
        match self {
            AppMenuItem::OpenInNewTab => crate::i18n::menu_open_new_tab(),
            AppMenuItem::AddFavorite => crate::i18n::menu_add_favorite(),
            AppMenuItem::Paste => crate::i18n::menu_paste(),
            AppMenuItem::BulkRename => crate::i18n::menu_bulk_rename(),
        }
    }

    pub(crate) fn glyph(self) -> crate::ui::icon::Icon {
        use crate::ui::icon::Icon;
        match self {
            AppMenuItem::OpenInNewTab => Icon::ArrowSquareOut,
            AppMenuItem::AddFavorite => Icon::Star,
            AppMenuItem::Paste => Icon::Clipboard,
            AppMenuItem::BulkRename => Icon::PencilLine,
        }
    }
}

/// 메뉴에 그릴 줄 하나 (FR-8 재개정).
///
/// **평면 `ShellMenuItem` 목록을 대신한다** — 앱이 세우는 줄과 `앱 확장` 머리는 그 타입으로
/// 표현할 수 없다(`id: u32`가 셸 명령 번호 자리라 앱 줄에 줄 값이 없고, `SubmenuHandle`은
/// 실재 `HMENU`를 가리킨다).
///
/// 이름에 `Shell` 접두를 두는 것은 `ui::remote_menu::MenuRow`와 겹치지 않게 하려는 것이다
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShellMenuRow {
    /// 셸이 준 줄 — `origin`은 **셸이 준 원래 목록에서의 자리**다.
    ///
    /// **이 값이 없으면 아이콘이 어긋난다**: `MenuIcons`는 그 원래 목록과 1:1로 정렬된
    /// 캐시라(`MenuIcons::row`), 표준 차례로 재정렬하고 앱 줄을 끼운 뒤의 자리로 찾으면
    /// 모든 줄에 엉뚱한 그림이 붙는다
    Shell {
        item: ShellMenuItem,
        origin: usize,
        /// 셸이 비트맵을 주지 않았을 때 그 자리에 그릴 아이콘 — 표준 자리 줄에만 있다.
        ///
        /// **`앱 확장`으로 간 줄은 `None`이다**(2026-08-26 D2) — 서로 다른 확장에 같은
        /// 글리프를 붙이면 아이콘이 구분에 쓸모없어진다
        glyph: Option<crate::ui::icon::Icon>,
    },
    /// 앱이 스스로 세운 줄 — 눌리는가를 함께 든다(대응 기능이 없으면 비활성)
    App { item: AppMenuItem, enabled: bool },
    /// 구분선
    Separator,
    /// **앱이 모은 하위 메뉴**의 머리 — 펼치면 그 묶음이 오른쪽에 뜬다.
    ///
    /// `enabled`를 드는 것은 **눌러도 펼칠 것이 없는 묶음**이 있기 때문이다(연결된 원격 탭이
    /// 하나도 없을 때의 `업로드` — 흐린 채로 서고 펼쳐지지 않는다). 지금 셋은 언제나 참이다
    Virtual { kind: VirtualSubmenu, enabled: bool },
    /// **셸 항목이 오기 전의 자리 표시** — 흐린 한 줄이며 아무것도 고르지 않는다 (2026-09-29).
    ///
    /// 셸 메뉴는 워커가 읽어 오므로(`fs::shell_menu_worker`) 메뉴는 이 줄을 단 뼈대로 먼저 뜨고,
    /// 셸 항목이 도착하면 이 줄이 그것들로 바뀐다
    Loading,
}

/// 셸 하위 메뉴를 채우는 동안 그 팝업에 세우는 한 줄 — 흐리고 아무것도 실행하지 않는다.
///
/// 하위 팝업은 `ShellMenuItem` 목록을 그리므로(`show_submenu`) 부모 목록의
/// [`ShellMenuRow::Loading`]을 쓸 수 없다. **비활성이라 누름이 걸러지고**(`MenuRowHit`),
/// `id`는 0이라 어느 셸 명령도 가리키지 않는다
pub fn loading_submenu_item() -> ShellMenuItem {
    ShellMenuItem {
        id: 0,
        label: crate::i18n::shell_menu_loading().to_owned(),
        shortcut: String::new(),
        icon: None,
        enabled: false,
        checked: false,
        separator: false,
        submenu: None,
    }
}

/// 아이콘 줄의 네 가지 (FR-8·FR-64).
///
/// **넷 다 앱이 자체 기능으로 수행한다** — 셸 verb로 넘기는 칸이 없다. 셸의 `rename` verb는
/// 탐색기 자신의 목록 뷰가 처리하는 것이라 다른 호스트에서는 동작하지 않고, 잘라내기·복사도
/// verb로 부르면 셸이 자기 클립보드 상태를 쥐어 우리 화면의 잘라내기 표시와 어긋난다.
///
/// **다섯째 칸은 두지 않는다** — 종전에 `Windows.Share` verb로 가던 칸이며 사용자 요청으로
/// 뺐다(2026-08-22). 셸이 주는 그 항목 둘(`Windows.Share`·`Windows.ModernShare`)도
/// `ui::app::shell_menu`의 숨김 목록에서 함께 걷어낸다
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    Cut,
    Copy,
    Rename,
    Delete,
}

impl MenuAction {
    /// 왼쪽부터의 차례 — 기준 이미지의 순서다
    pub const ALL: [MenuAction; 4] = [
        MenuAction::Cut,
        MenuAction::Copy,
        MenuAction::Rename,
        MenuAction::Delete,
    ];

    /// 마우스를 얹으면 뜨는 이름 — 라벨이 없는 줄이라 이것이 유일한 설명이다
    pub(crate) fn tooltip(self) -> &'static str {
        match self {
            MenuAction::Cut => crate::i18n::menu_cut(),
            MenuAction::Copy => crate::i18n::menu_copy(),
            MenuAction::Rename => crate::i18n::rename(),
            MenuAction::Delete => crate::i18n::delete(),
        }
    }

    pub(crate) fn glyph(self) -> crate::ui::icon::Icon {
        use crate::ui::icon::Icon;
        match self {
            MenuAction::Cut => Icon::Scissors,
            MenuAction::Copy => Icon::Copy,
            MenuAction::Rename => Icon::Pencil,
            MenuAction::Delete => Icon::Trash,
        }
    }
}

/// 이번에 그릴 메뉴의 상태 — 그리기 전에 정해지는 것들
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuState {
    /// 고른 항목 수 — 0이면 폴더 배경 메뉴라 아이콘 줄이 통째로 비활성이다
    pub selected: usize,
    /// 목록이 이름 편집을 받을 수 있는가 — **받을 곳이 없으면 그 칸이 비활성이다**.
    ///
    /// 이 값을 두는 이유는 「대응 기능이 없는 칸은 비활성」이라는 이 메뉴의 규칙을 그 칸에도
    /// 그대로 적용하기 위해서다 — 눌러도 아무 일이 없는 것은 비활성보다 나쁘다
    pub can_rename: bool,
}

impl MenuState {
    /// 그 자리가 눌릴 수 있는가.
    ///
    /// 고른 것이 없으면 넷 다 뜻이 없고, `이름 바꾸기`는 **하나일 때만** 열린다 — 둘 이상이면
    /// 앱 줄 `이름 한꺼번에 바꾸기…`(FR-73)가 그 자리다
    pub fn enabled(&self, action: MenuAction) -> bool {
        if self.selected == 0 {
            return false;
        }
        match action {
            MenuAction::Rename => self.selected == 1 && self.can_rename,
            _ => true,
        }
    }
}

/// 줄 하나의 누름·얹힘을 고른 값으로 바꾼다 (FR-8 재개정).
///
/// - `expand`: 이 줄에 하위 메뉴가 있으면 그것을 펼치는 값. 없으면 `None`
/// - `activate`: 눌렀을 때 실행할 값
///
/// **누름이 얹힘보다 앞선다.** 누른 프레임에는 얹힘도 함께 참이라(같은 `Response`),
/// 얹힘을 먼저 보면 하위 메뉴 **없는** 줄을 눌렀을 때 실행 대신 접기가 나가 **메뉴의 모든
/// 실행이 죽는다** — 빌드는 되고 조용히 통과하는 종류다.
///
/// **하위 메뉴가 없는 줄에 마우스가 얹히면 접기를 낸다** — 펼침의 짝이며, 그러지 않으면
/// 마우스가 다른 줄로 가도 하위 팝업이 남는다
fn pick_for(
    hit: widgets::MenuRowHit,
    expand: Option<ShellMenuPick>,
    activate: ShellMenuPick,
) -> Option<ShellMenuPick> {
    if hit.clicked {
        // 하위 메뉴가 있으면 눌러도 펼치는 것이 맞다 — 그 줄에는 실행할 명령이 없다
        return Some(expand.unwrap_or(activate));
    }
    if !hit.hovered {
        return None;
    }
    Some(expand.unwrap_or(ShellMenuPick::CollapseSubmenu))
}

/// 가장 긴 이름의 폭에서 메뉴 폭을 낸다 — 재는 것과 셈하는 것을 갈라 시험할 수 있게 한다.
///
/// 글꼴에 기대지 않는 순수 셈이라 이 함수만으로 규칙을 고정할 수 있다 — `menu_width`는
/// 글꼴이 있어야 돌고, 시험 환경의 기본 글꼴에는 한글이 없어 실제 폭이 나오지 않는다
pub(crate) fn width_for(가장_긴_이름: f32) -> f32 {
    let 필요한_칸 = 가장_긴_이름 + ACTION_LABEL_PAD_X * 2.0;
    (필요한_칸 * MenuAction::ALL.len() as f32)
        .max(MENU_MIN_WIDTH)
        .ceil()
}

/// 그릴 줄을 `(항목 수, 구분선 수)`로 센다 — 구분선만 높이가 다르다
pub(crate) fn count_rows(rows: &[ShellMenuRow]) -> (usize, usize) {
    let separators = rows
        .iter()
        .filter(|row| matches!(row, ShellMenuRow::Separator))
        .count();
    (rows.len() - separators, separators)
}

/// 메뉴 높이 — 위젯 하나하나와 그 사이 간격을 더한다.
///
/// 놓이는 위젯은 **아이콘 줄 1 + 구분선 1 + 항목 `rows` + 셸 구분선 `separators` +
/// 구분선 1 + `기본 메뉴` 1**이고, 간격은 그 사이사이(개수 − 1)에 들어간다.
/// Win32 호출이 없어 이 계산만 따로 시험할 수 있게 떼어 두었다
pub(crate) fn menu_height(rows: usize, separators: usize, gap: f32) -> f32 {
    let widgets = rows + separators + 4;
    ACTION_ROW_HEIGHT
        + SEPARATOR_HEIGHT * 2.0
        + theme::MENU_ITEM_HEIGHT * (rows + 1) as f32
        + SEPARATOR_HEIGHT * separators as f32
        + gap * widgets.saturating_sub(1) as f32
}

/// 구분선 한 줄이 차지하는 높이.
/// **위젯 사이 간격은 여기 포함되지 않는다** — 그것은 `menu_height`가 따로 더한다
pub(crate) const SEPARATOR_HEIGHT: f32 = 6.0;

pub enum MenuRowIcon {
    Image(std::sync::Arc<gpui::RenderImage>),
    Glyph(crate::ui::icon::Icon),
    Blank,
}

#[derive(Default)]
pub struct MenuIcons {
    images: Vec<Option<std::sync::Arc<gpui::RenderImage>>>,
}

impl MenuIcons {
    pub fn build(items: &[ShellMenuItem]) -> MenuIcons {
        let images = items
            .iter()
            .map(|item| {
                let (width, height, bgra) = item.icon.clone()?;
                crate::ui::icon_tex::gdi_image(width, height, bgra)
            })
            .collect();
        MenuIcons { images }
    }

    pub fn row(&self, index: usize, glyph: Option<crate::ui::icon::Icon>) -> MenuRowIcon {
        match (self.images.get(index).and_then(Option::as_ref), glyph) {
            (Some(image), _) => MenuRowIcon::Image(image.clone()),
            (None, Some(glyph)) => MenuRowIcon::Glyph(glyph),
            (None, None) => MenuRowIcon::Blank,
        }
    }

    pub fn subset(&self, origins: &[usize]) -> MenuIcons {
        MenuIcons {
            images: origins
                .iter()
                .map(|&origin| self.images.get(origin).cloned().flatten())
                .collect(),
        }
    }
}

pub(crate) fn row_pick(row: &ShellMenuRow, hovered: bool, clicked: bool) -> Option<ShellMenuPick> {
    let hit = |enabled: bool| widgets::MenuRowHit {
        clicked: clicked && enabled,
        hovered,
        top: 0.0,
    };
    match row {
        ShellMenuRow::Separator | ShellMenuRow::Loading => None,
        ShellMenuRow::Shell { item, .. } => {
            let expand = item
                .submenu
                .filter(|_| item.enabled)
                .map(ShellMenuPick::Expand);
            pick_for(hit(item.enabled), expand, ShellMenuPick::Command(item.id))
        }
        ShellMenuRow::App { item, enabled } => {
            pick_for(hit(*enabled), None, ShellMenuPick::App(*item))
        }
        ShellMenuRow::Virtual { kind, enabled } => {
            let expand = enabled.then_some(ShellMenuPick::ExpandVirtual(*kind));
            pick_for(hit(*enabled), expand, ShellMenuPick::ExpandVirtual(*kind))
        }
    }
}

pub(crate) fn sub_row_pick(item: &ShellMenuItem, clicked: bool) -> Option<ShellMenuPick> {
    (clicked && item.enabled && !item.separator).then_some(ShellMenuPick::Command(item.id))
}

fn row_height(row: &ShellMenuRow) -> f32 {
    match row {
        ShellMenuRow::Separator => SEPARATOR_HEIGHT,
        _ => theme::MENU_ITEM_HEIGHT,
    }
}

pub(crate) fn row_tops(rows: &[ShellMenuRow]) -> Vec<f32> {
    rows.iter()
        .scan(0.0, |top, row| {
            let this = *top;
            *top += row_height(row);
            Some(this)
        })
        .collect()
}

pub(crate) fn submenu_height(zip_row: bool, items: &[ShellMenuItem]) -> f32 {
    let separators = items.iter().filter(|item| item.separator).count();
    let rows = items.len() - separators + usize::from(zip_row);
    theme::MENU_ITEM_HEIGHT * rows as f32 + SEPARATOR_HEIGHT * separators as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn 줄(label: &str) -> ShellMenuItem {
        ShellMenuItem {
            id: 1,
            label: label.to_owned(),
            shortcut: String::new(),
            icon: None,
            enabled: true,
            checked: false,
            separator: false,
            submenu: None,
        }
    }

    /// 셸이 준 줄 하나를 표시 모델로 감싼다 — `origin`은 원래 목록에서의 자리
    fn 셸줄(label: &str, origin: usize) -> ShellMenuRow {
        ShellMenuRow::Shell {
            item: 줄(label),
            origin,
            glyph: None,
        }
    }

    /// 줄 하나의 누름·얹힘을 만든다 — `pick_for` 시험용.
    ///
    /// `top`은 0이다 — `pick_for`는 그 값을 보지 않는다(하위 팝업 위치는 `draw_row` 위쪽에서
    /// 붙는다)
    fn 얹힘(hovered: bool, clicked: bool) -> widgets::MenuRowHit {
        widgets::MenuRowHit {
            clicked,
            hovered,
            top: 0.0,
        }
    }

    #[test]
    fn 하위_메뉴가_있는_줄은_얹히기만_해도_펼친다() {
        // 2026-08-26 사용자 요청 — 종전에는 눌러야 열렸다
        let 손잡이 = ShellMenuPick::Expand(SubmenuHandle::for_test(7, 2));
        assert_eq!(
            pick_for(
                얹힘(true, false),
                Some(손잡이.clone()),
                ShellMenuPick::Command(1)
            ),
            Some(손잡이.clone()),
            "얹히기만 해도 펼친다"
        );
        // 눌러도 같은 결과다 — 키보드·터치 경로를 막지 않는다
        assert_eq!(
            pick_for(
                얹힘(true, true),
                Some(손잡이.clone()),
                ShellMenuPick::Command(1)
            ),
            Some(손잡이)
        );
    }

    #[test]
    fn 하위_메뉴가_없는_줄에_얹히면_펼친_것을_접는다() {
        // 접지 않으면 마우스가 다른 줄로 가도 하위 팝업이 남아 어느 줄의 것인지 알 수 없다
        assert_eq!(
            pick_for(얹힘(true, false), None, ShellMenuPick::Command(9)),
            Some(ShellMenuPick::CollapseSubmenu)
        );
    }

    #[test]
    fn 누름이_얹힘보다_앞선다() {
        // **누른 프레임에는 얹힘도 함께 참이다**(같은 `Response`) — 얹힘을 먼저 보면
        // 하위 메뉴 없는 줄을 눌렀을 때 실행 대신 접기가 나가 **메뉴의 모든 실행이 죽는다**
        assert_eq!(
            pick_for(얹힘(true, true), None, ShellMenuPick::Command(9)),
            Some(ShellMenuPick::Command(9)),
            "누름이 이겨야 한다"
        );
        assert_eq!(
            pick_for(
                얹힘(true, true),
                None,
                ShellMenuPick::App(AppMenuItem::AddFavorite)
            ),
            Some(ShellMenuPick::App(AppMenuItem::AddFavorite))
        );
        // **`기본 메뉴` 줄도 같은 판정을 쓴다** — 그 줄만 따로 쓰면 순서가 두 곳에서
        // 갈릴 수 있다. 눌렀으면 표준 메뉴를 열고, 얹히기만 했으면 펼친 것을 접는다
        assert_eq!(
            pick_for(얹힘(true, true), None, ShellMenuPick::ShowMore),
            Some(ShellMenuPick::ShowMore)
        );
        assert_eq!(
            pick_for(얹힘(true, false), None, ShellMenuPick::ShowMore),
            Some(ShellMenuPick::CollapseSubmenu)
        );
    }

    #[test]
    fn 아무_일도_없으면_고른_것이_없다() {
        assert_eq!(
            pick_for(얹힘(false, false), None, ShellMenuPick::Command(1)),
            None
        );
        // 하위 메뉴가 있는 줄도 마우스가 없으면 펼치지 않는다
        assert_eq!(
            pick_for(
                얹힘(false, false),
                Some(ShellMenuPick::ExpandVirtual(VirtualSubmenu::Extensions)),
                ShellMenuPick::ExpandVirtual(VirtualSubmenu::Extensions)
            ),
            None
        );
    }

    #[test]
    fn 고른_것이_없으면_아이콘_줄이_통째로_비활성이다() {
        // 폴더 배경 메뉴다 — 잘라낼 것도 지울 것도 없다
        let state = MenuState {
            selected: 0,
            can_rename: true,
        };
        for action in MenuAction::ALL {
            assert!(!state.enabled(action), "{action:?} 는 열리면 안 된다");
        }
    }

    #[test]
    fn 아이콘_줄은_네_칸이다() {
        // 2026-08-22 사용자 요청으로 다섯째 칸을 뺐다 — 칸 수가 줄면 폭 셈(`width_for`)도
        // 따라 바뀌므로 그 수를 여기서 못 박는다
        assert_eq!(
            MenuAction::ALL,
            [
                MenuAction::Cut,
                MenuAction::Copy,
                MenuAction::Rename,
                MenuAction::Delete
            ]
        );
    }

    #[test]
    fn 이름_바꾸기는_하나를_골랐을_때만_열린다() {
        // 새 이름은 하나뿐이라 여럿에 줄 수 없다 (원격 메뉴의 같은 규칙)
        let 하나 = MenuState {
            selected: 1,
            can_rename: true,
        };
        let 여럿 = MenuState {
            selected: 3,
            can_rename: true,
        };
        assert!(하나.enabled(MenuAction::Rename));
        assert!(!여럿.enabled(MenuAction::Rename));
        assert!(여럿.enabled(MenuAction::Copy), "복사는 여럿이어도 된다");
    }

    #[test]
    fn 이름_편집을_받을_곳이_없으면_그_칸도_비활성이다() {
        // 「대응 기능이 없는 칸은 비활성」 — 눌러도 아무 일이 없는 것은 비활성보다 나쁘다
        let state = MenuState {
            selected: 1,
            can_rename: false,
        };
        assert!(!state.enabled(MenuAction::Rename));
        assert!(state.enabled(MenuAction::Delete), "삭제는 그대로 열린다");
    }

    #[test]
    fn 줄과_구분선을_따로_센다() {
        let rows = vec![셸줄("열기", 0), ShellMenuRow::Separator, 셸줄("복사", 2)];
        assert_eq!(count_rows(&rows), (2, 1));
        assert_eq!(count_rows(&[]), (0, 0));
    }

    #[test]
    fn 앱_줄과_확장_머리도_항목으로_센다() {
        // 높이 셈이 이 수를 쓰므로, 종류를 빠뜨리면 메뉴 아래가 화면 밖으로 나간다
        let rows = vec![
            셸줄("열기", 0),
            ShellMenuRow::App {
                item: AppMenuItem::AddFavorite,
                enabled: true,
            },
            ShellMenuRow::Separator,
            ShellMenuRow::Virtual {
                kind: VirtualSubmenu::Extensions,
                enabled: true,
            },
        ];
        assert_eq!(count_rows(&rows), (3, 1));
    }

    #[test]
    fn 앱_줄의_차례는_탐색기와_같다() {
        // 기준 화면에서 `새 탭에서 열기`는 `열기` 바로 아래(2), `즐겨찾기에 추가`는
        // `다음으로 압축`과 `속성` 사이(7)다
        assert_eq!(AppMenuItem::OpenInNewTab.order(), 2);
        assert_eq!(AppMenuItem::AddFavorite.order(), 7);
    }

    #[test]
    fn 높이는_아이콘_줄과_항목과_구분선과_그_사이_간격을_더한_값이다() {
        // 이 값이 틀리면 화면 가장자리 보정이 어긋나 메뉴가 잘린다
        let 기대 = ACTION_ROW_HEIGHT
            + SEPARATOR_HEIGHT * 2.0
            + theme::MENU_ITEM_HEIGHT * 3.0
            + SEPARATOR_HEIGHT
            // 놓이는 위젯 7개(아이콘 줄·구분선·항목 2·셸 구분선·구분선·추가 옵션) 사이 6칸
            + 3.0 * 6.0;
        assert_eq!(menu_height(2, 1, 3.0), 기대, "항목 2 + 추가 옵션 1 = 세 줄");
    }

    #[test]
    fn 위젯_사이_간격을_빠뜨리지_않는다() {
        // 간격을 0으로 두면 그만큼 낮게 재어 메뉴 아래가 화면 밖으로 나간다
        let 간격_없음 = menu_height(5, 2, 0.0);
        let 간격_있음 = menu_height(5, 2, 3.0);
        assert!(간격_있음 > 간격_없음);
        assert_eq!(간격_있음 - 간격_없음, 3.0 * 10.0, "위젯 11개 사이 10칸");
    }

    #[test]
    fn 항목이_없어도_아이콘_줄과_추가_옵션은_남는다() {
        // 셸이 아무것도 주지 못한 경우다 — 그래도 표준 메뉴로 가는 길은 있어야 한다
        let 기대 = ACTION_ROW_HEIGHT
            + SEPARATOR_HEIGHT * 2.0
            + theme::MENU_ITEM_HEIGHT
            // 위젯 4개(아이콘 줄·구분선·구분선·추가 옵션) 사이 3칸
            + 3.0 * 3.0;
        assert_eq!(menu_height(0, 0, 3.0), 기대);
    }

    #[test]
    fn 폭은_가장_긴_이름이_칸에_들어가게_정해진다() {
        // 위 시험은 **시험 환경의 기본 글꼴에 한글이 없어** 폭이 최소값으로 떨어진다 —
        // 규칙 자체는 이 순수 셈으로 고정한다 (2026-08-22 사용자 보고 두 번)
        let 칸 = |이름: f32| width_for(이름) / MenuAction::ALL.len() as f32;
        // 이름이 짧으면 최소 폭을 지킨다
        assert_eq!(width_for(10.0), MENU_MIN_WIDTH);
        // 이름이 길면 그만큼 벌어진다 — 이름 + 좌우 여백이 한 칸에 든다
        for 이름 in [40.0_f32, 64.0, 120.0] {
            assert!(
                이름 + ACTION_LABEL_PAD_X * 2.0 <= 칸(이름),
                "이름 {이름}px가 칸 {}px를 넘는다",
                칸(이름)
            );
        }
    }

    #[test]
    fn 그리는_자리가_펼침을_실제로_내보낸다() {
        assert_eq!(
            row_pick(
                &ShellMenuRow::Virtual {
                    kind: VirtualSubmenu::Extensions,
                    enabled: true
                },
                true,
                false
            ),
            Some(ShellMenuPick::ExpandVirtual(VirtualSubmenu::Extensions)),
            "`앱 확장`에 마우스를 올렸는데 펼침이 나오지 않았다"
        );
        let mut item = 줄("보내기");
        item.submenu = Some(SubmenuHandle::for_test(7, 3));
        let 펼침 = row_pick(
            &ShellMenuRow::Shell {
                item,
                origin: 0,
                glyph: None,
            },
            true,
            false,
        );
        assert!(
            matches!(펼침, Some(ShellMenuPick::Expand(_))),
            "하위 메뉴가 있는 셸 줄에 마우스를 올렸는데 {펼침:?}가 나왔다"
        );
    }

    #[test]
    fn 불러오는_중_줄은_얹혀도_아무것도_고르지_않는다() {
        assert_eq!(row_pick(&ShellMenuRow::Loading, true, false), None);
        assert_eq!(row_pick(&ShellMenuRow::Loading, true, true), None);
    }

    #[test]
    fn 불러오는_중_하위_줄은_눌러도_실행하지_않는다() {
        assert_eq!(sub_row_pick(&loading_submenu_item(), true), None);
        assert_eq!(
            sub_row_pick(&줄("열기"), true),
            Some(ShellMenuPick::Command(1)),
            "활성 줄은 눌리면 실행한다 — 짝이 없으면 이 시험이 죽은 채 통과한다"
        );
    }

    #[test]
    fn 불러오는_중_하위_줄은_한_줄_높이로_센다() {
        assert_eq!(
            submenu_height(false, &[loading_submenu_item()]),
            submenu_height(false, &[줄("열기")])
        );
    }

    #[test]
    fn zip_줄이_서면_메뉴_높이에_한_줄이_든다() {
        let items = [줄("7-Zip"), 줄("WinRAR")];
        assert_eq!(
            submenu_height(true, &items),
            submenu_height(false, &items) + theme::MENU_ITEM_HEIGHT
        );
    }

    #[test]
    fn 흐린_줄은_얹혀도_펼치지_않는다() {
        let mut item = 줄("보내기");
        item.enabled = false;
        item.submenu = Some(SubmenuHandle::for_test(7, 3));
        assert_eq!(
            row_pick(
                &ShellMenuRow::Shell {
                    item,
                    origin: 0,
                    glyph: None,
                },
                true,
                false
            ),
            Some(ShellMenuPick::CollapseSubmenu),
            "흐린 줄이 펼침을 냈다 — 하위 메뉴가 열려 그 안의 항목이 실행될 수 있다"
        );
    }

    #[test]
    fn 펼침은_그_줄의_높이를_함께_알린다() {
        let rows = [
            ShellMenuRow::Virtual {
                kind: VirtualSubmenu::Extensions,
                enabled: true,
            },
            ShellMenuRow::Separator,
            ShellMenuRow::Virtual {
                kind: VirtualSubmenu::Compress,
                enabled: true,
            },
        ];
        assert_eq!(
            row_tops(&rows),
            vec![
                0.0,
                theme::MENU_ITEM_HEIGHT,
                theme::MENU_ITEM_HEIGHT + SEPARATOR_HEIGHT
            ]
        );
    }

    #[test]
    fn 셸이_준_그림이_앱_글리프보다_앞선다() {
        let items = vec![
            ShellMenuItem {
                icon: Some((1, 1, vec![10, 10, 10, 255])),
                ..줄("그림 있는 줄")
            },
            줄("그림 없는 줄"),
        ];
        let icons = MenuIcons::build(&items);
        let 글리프 = Some(crate::ui::icon::Icon::FolderOpen);
        assert!(
            matches!(icons.row(0, 글리프), MenuRowIcon::Image(_)),
            "셸이 준 그림이 있는데 앱 글리프가 이겼다"
        );
        assert!(
            matches!(icons.row(1, 글리프), MenuRowIcon::Glyph(_)),
            "그림이 없으면 글리프가 그 자리를 채워야 한다"
        );
        assert!(
            matches!(icons.row(1, None), MenuRowIcon::Blank),
            "둘 다 없으면 열만 남긴다"
        );
    }

    #[test]
    fn 확장_아이콘은_원래_자리로_찾는다() {
        let 그림 = |값: u8| Some((1, 1, vec![값, 값, 값, 255]));
        let items = vec![
            ShellMenuItem {
                icon: 그림(10),
                ..줄("첫째")
            },
            줄("둘째"),
            ShellMenuItem {
                icon: 그림(30),
                ..줄("셋째")
            },
        ];
        let icons = MenuIcons::build(&items);
        let 부분 = icons.subset(&[2, 1]);
        assert!(matches!(부분.row(0, None), MenuRowIcon::Image(_)));
        assert!(matches!(부분.row(1, None), MenuRowIcon::Blank));
        assert!(matches!(icons.row(2, None), MenuRowIcon::Image(_)));
    }
}
