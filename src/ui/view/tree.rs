use crate::ui::list_common::HIDDEN_ALPHA;
use gpui::{
    AnyElement, App, ElementId, InteractiveElement, IntoElement, ParentElement, RenderImage,
    SharedString, StatefulInteractiveElement, Styled, Window, div, img, prelude::FluentBuilder, px,
};
use gpui_component::menu::ContextMenuExt;
use gpui_component::{ActiveTheme, Icon, IconName, Sizable};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

const INDENT: f32 = 14.0;
const ROW_HEIGHT: f32 = 24.0;
const ICON_PX: f32 = 16.0;
const BADGE_PX: f32 = ICON_PX * 0.55;
const OFFLINE_BADGE: u32 = 0xC4_2B_1C;
pub const TREE_WIDTH: f32 = 220.0;

/// 트리 한 줄
pub struct TreeRow {
    pub path: PathBuf,
    pub label: SharedString,
    pub depth: usize,
    pub icon: Option<Arc<RenderImage>>,
    pub expandable: bool,
    pub expanded: bool,
    pub chosen: bool,
    pub kind: TreeRowKind,
    pub menu: TreeMenu,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeMenu {
    None,
    Add { enabled: bool },
    Remove,
}

/// 줄이 즐겨찾기인지 드라이브(와 그 하위)인지 — 제목·구분선·흐림·배지가 여기서 갈린다
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeRowKind {
    Favorite { missing: bool },
    Drive { offline: bool },
    Folder,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeEvent {
    Toggle(PathBuf),
    Choose(PathBuf),
    Favorite(crate::app::favorites::FavoriteAction),
}

pub type OnTree = Rc<dyn Fn(TreeEvent, &mut Window, &mut App)>;

/// 폴더 트리 (FR-9·FR-56) — 즐겨찾기·드라이브·펼친 하위 폴더를 한 열로 잇는다
pub fn tree(panel: u32, rows: Vec<TreeRow>, on: OnTree, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let has_favorites = rows
        .iter()
        .any(|row| matches!(row.kind, TreeRowKind::Favorite { .. }));
    let first_drive = rows
        .iter()
        .position(|row| matches!(row.kind, TreeRowKind::Drive { .. }));
    let title = has_favorites.then(|| {
        div()
            .debug_selector(|| "tree-favorites-title".into())
            .px_2()
            .pb_1()
            .text_xs()
            .text_color(theme.muted_foreground)
            .child(crate::i18n::tree_favorites_title())
            .into_any_element()
    });
    let mut items: Vec<AnyElement> = Vec::with_capacity(rows.len() + 1);
    for (index, row) in rows.into_iter().enumerate() {
        if has_favorites && first_drive == Some(index) {
            items.push(
                div()
                    .debug_selector(|| "tree-separator".into())
                    .my_1()
                    .mx_2()
                    .h(px(1.0))
                    .bg(theme.border)
                    .into_any_element(),
            );
        }
        items.push(tree_row(panel, index, row, &on, cx));
    }
    div()
        .id(ElementId::Name(format!("tree-scroll-{panel}").into()))
        .debug_selector(|| "tree".into())
        .w(px(TREE_WIDTH))
        .h_full()
        .py_1()
        .flex()
        .flex_col()
        .overflow_y_scroll()
        .border_r_1()
        .border_color(theme.border)
        .bg(theme.sidebar)
        .children(title)
        .children(items)
        .into_any_element()
}

fn tree_row(panel: u32, index: usize, row: TreeRow, on: &OnTree, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let toggle = on.clone();
    let choose = on.clone();
    let toggle_path = row.path.clone();
    let choose_path = row.path.clone();
    let menu = row.menu;
    let menu_path = row.path.clone();
    let favorite = on.clone();
    let missing = matches!(row.kind, TreeRowKind::Favorite { missing: true });
    let offline = matches!(row.kind, TreeRowKind::Drive { offline: true });
    let icon = match row.icon {
        Some(icon) => img(icon).size(px(ICON_PX)).into_any_element(),
        None => Icon::new(IconName::Folder).small().into_any_element(),
    };
    let badge = offline.then(|| {
        div()
            .debug_selector(move || format!("tree-badge-{index}"))
            .absolute()
            .right_0()
            .bottom_0()
            .size(px(BADGE_PX))
            .rounded_full()
            .bg(gpui::rgb(OFFLINE_BADGE))
            .flex()
            .items_center()
            .justify_center()
            .text_color(gpui::white())
            .child(Icon::new(IconName::Close).size(px(BADGE_PX * 0.8)))
    });
    let line = div()
        .id(ElementId::Name(format!("tree-{panel}-{index}").into()))
        .debug_selector(move || format!("tree-row-{index}"))
        .h(px(ROW_HEIGHT))
        .pl(px(4.0 + INDENT * row.depth as f32))
        .pr_2()
        .flex()
        .items_center()
        .gap_1()
        .text_sm()
        .rounded(theme.radius)
        .when(row.chosen, |line| line.bg(theme.list_active))
        .hover(|line| line.bg(theme.list_hover))
        .when(missing, |line| line.opacity(HIDDEN_ALPHA))
        .when(!missing, |line| {
            line.on_click(move |_, window, cx| {
                choose(TreeEvent::Choose(choose_path.clone()), window, cx)
            })
        })
        .child(
            div()
                .id(ElementId::Name(
                    format!("tree-toggle-{panel}-{index}").into(),
                ))
                .debug_selector(move || format!("tree-expand-{index}"))
                .w(px(ICON_PX))
                .when(row.expandable, |arrow| {
                    arrow
                        .child(
                            Icon::new(if row.expanded {
                                IconName::ChevronDown
                            } else {
                                IconName::ChevronRight
                            })
                            .xsmall(),
                        )
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            toggle(TreeEvent::Toggle(toggle_path.clone()), window, cx);
                        })
                }),
        )
        .child(
            div()
                .relative()
                .size(px(ICON_PX))
                .child(icon)
                .children(badge),
        )
        .child(
            div()
                .truncate()
                .when(missing, |label| {
                    label.debug_selector(move || format!("tree-missing-{index}"))
                })
                .child(row.label),
        );
    let (selector, label, enabled, action) = match menu {
        TreeMenu::None => return line.into_any_element(),
        TreeMenu::Add { enabled } => (
            "tree-menu-add",
            crate::i18n::tree_favorite_add(),
            enabled,
            crate::app::favorites::FavoriteAction::Add(menu_path),
        ),
        TreeMenu::Remove => (
            "tree-menu-remove",
            crate::i18n::tree_favorite_remove(),
            true,
            crate::app::favorites::FavoriteAction::Remove(menu_path),
        ),
    };
    line.context_menu(move |menu, _, _| {
        let favorite = favorite.clone();
        let action = action.clone();
        menu.item(crate::ui::view::popup::menu_item(
            selector.into(),
            label,
            "",
            enabled,
            move |_, window, cx| favorite(TreeEvent::Favorite(action.clone()), window, cx),
        ))
    })
    .into_any_element()
}
