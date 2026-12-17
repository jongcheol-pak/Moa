use crate::ui::list_common::HIDDEN_ALPHA;
use gpui::{
    AnyElement, App, AppContext, ElementId, InteractiveElement, IntoElement, ParentElement,
    RenderImage, SharedString, StatefulInteractiveElement, Styled, Window, canvas, div, img,
    prelude::FluentBuilder, px,
};
use gpui_component::menu::ContextMenuExt;
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{ActiveTheme, Icon, IconName, Sizable};
use std::cell::Cell;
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
    pub reorder: Option<usize>,
}

#[derive(Clone)]
pub struct FavDrag {
    pub from: usize,
    pub label: SharedString,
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
    Remote,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeEvent {
    Toggle(PathBuf),
    Choose(PathBuf),
    Favorite(crate::app::favorites::FavoriteAction),
    InsertHover(usize),
    Reorder(usize),
}

pub type OnTree = Rc<dyn Fn(TreeEvent, &mut Window, &mut App)>;

pub struct TreeSlice {
    pub rows: Vec<TreeRow>,
    pub start: usize,
    pub total: usize,
    pub first_drive: Option<usize>,
    pub has_favorites: bool,
    pub last_user: Option<usize>,
}

impl Default for TreeSlice {
    fn default() -> TreeSlice {
        TreeSlice::whole(Vec::new())
    }
}

impl TreeSlice {
    pub fn whole(rows: Vec<TreeRow>) -> TreeSlice {
        TreeSlice {
            start: 0,
            total: rows.len(),
            first_drive: rows
                .iter()
                .position(|row| matches!(row.kind, TreeRowKind::Drive { .. })),
            has_favorites: rows
                .iter()
                .any(|row| matches!(row.kind, TreeRowKind::Favorite { .. })),
            last_user: rows.iter().filter_map(|row| row.reorder).max(),
            rows,
        }
    }
}

pub const TREE_PAD_TOP: f32 = 4.0;
pub const TREE_TITLE_HEIGHT: f32 = 20.0;
pub const TREE_ROW_HEIGHT: f32 = ROW_HEIGHT;

/// 폴더 트리 (FR-9·FR-56) — 즐겨찾기·드라이브·펼친 하위 폴더를 한 열로 잇는다
pub fn tree(
    panel: u32,
    slice: TreeSlice,
    content_top: Rc<Cell<Option<f32>>>,
    insert_at: Option<usize>,
    on: OnTree,
    cx: &App,
) -> AnyElement {
    let TreeSlice {
        rows,
        start,
        total,
        first_drive,
        has_favorites,
        last_user,
    } = slice;
    let theme = cx.theme();
    let separator_at = first_drive.filter(|_| has_favorites);
    let separator = || {
        div()
            .debug_selector(|| "tree-separator".into())
            .my_1()
            .mx_2()
            .h(px(1.0))
            .bg(theme.border)
            .into_any_element()
    };
    let spacer = |count: usize| {
        (count > 0).then(|| {
            div()
                .flex_none()
                .h(px(count as f32 * ROW_HEIGHT))
                .into_any_element()
        })
    };
    let skipped = |from: usize, to: usize, items: &mut Vec<AnyElement>| {
        let mut cursor = from;
        if let Some(at) = separator_at.filter(|at| (from..to).contains(at)) {
            items.extend(spacer(at - from));
            items.push(separator());
            cursor = at;
        }
        items.extend(spacer(to.saturating_sub(cursor)));
    };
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
    let end = start + rows.len();
    let mut items: Vec<AnyElement> = Vec::with_capacity(rows.len() + 4);
    skipped(0, start, &mut items);
    for (offset, row) in rows.into_iter().enumerate() {
        let index = start + offset;
        if separator_at == Some(index) {
            items.push(separator());
        }
        let line = row.reorder.and_then(|user| match insert_at {
            Some(slot) if slot == user => Some(true),
            Some(slot) if slot == user + 1 && Some(user) == last_user => Some(false),
            _ => None,
        });
        items.push(tree_row(panel, index, row, line, &on, cx));
    }
    skipped(end, total, &mut items);
    let recorder = canvas(
        move |bounds, window, _| {
            let y = f32::from(bounds.origin.y);
            if content_top.get() != Some(y) {
                content_top.set(Some(y));
                window.request_animation_frame();
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_0();
    div()
        .id(ElementId::Name(format!("tree-scroll-{panel}").into()))
        .debug_selector(|| "tree".into())
        .w(px(TREE_WIDTH))
        .h_full()
        .py_1()
        .flex()
        .flex_col()
        .overflow_y_scrollbar()
        .id(ElementId::Name(format!("tree-scrollbar-{panel}").into()))
        .border_r_1()
        .border_color(theme.border)
        .bg(theme.sidebar)
        .child(recorder)
        .children(title)
        .children(items)
        .into_any_element()
}

fn tree_row(
    panel: u32,
    index: usize,
    row: TreeRow,
    insert_line: Option<bool>,
    on: &OnTree,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let reorder = row.reorder.map(|user| {
        (
            user,
            FavDrag {
                from: user,
                label: row.label.clone(),
            },
            on.clone(),
            on.clone(),
        )
    });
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
        .relative()
        .rounded(theme.radius)
        .when(row.chosen, |line| line.bg(theme.list_active))
        .hover(|line| line.bg(theme.list_hover))
        .when(missing, |line| line.opacity(HIDDEN_ALPHA))
        .when_some(reorder, |line, (user, drag, hover, drop)| {
            line.on_drag(drag, |drag, offset, _, cx| {
                cx.new(|_| {
                    crate::ui::view::file_list::DragPreview::label(drag.label.clone(), offset)
                })
            })
            .on_drag_move(move |event: &gpui::DragMoveEvent<FavDrag>, window, cx| {
                let bounds = event.bounds;
                if !bounds.contains(&event.event.position) {
                    return;
                }
                let span = [(f32::from(bounds.top()), f32::from(bounds.bottom()))];
                let y = f32::from(event.event.position.y);
                let slot = user + crate::ui::widgets::insert_index_at(y, &span);
                hover(TreeEvent::InsertHover(slot), window, cx);
            })
            .on_drop(move |drag: &FavDrag, window, cx| {
                drop(TreeEvent::Reorder(drag.from), window, cx)
            })
        })
        .when_some(insert_line, |row, top| {
            row.child(
                div()
                    .debug_selector(|| "tree-insert-line".into())
                    .absolute()
                    .left_0()
                    .right_0()
                    .h(px(crate::ui::widgets::INSERT_LINE_HEIGHT))
                    .when(top, |line| {
                        line.top(px(-crate::ui::widgets::INSERT_LINE_HEIGHT / 2.0))
                    })
                    .when(!top, |line| {
                        line.bottom(px(-crate::ui::widgets::INSERT_LINE_HEIGHT / 2.0))
                    })
                    .bg(theme.ring),
            )
        })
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
