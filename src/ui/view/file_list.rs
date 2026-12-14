use crate::panel::file_list::SortKey;
use crate::ui::list_details::ColumnKind;
use gpui::{
    AnyElement, App, ElementId, InteractiveElement, IntoElement, ParentElement, RenderImage,
    SharedString, StatefulInteractiveElement, Styled, Window, div, img, prelude::FluentBuilder, px,
};
use gpui_component::{ActiveTheme, Icon, IconName, Sizable};
use std::rc::Rc;
use std::sync::Arc;

pub const ROW_HEIGHT: f32 = 22.0;
const ICON_GAP: f32 = 6.0;

/// 목록 한 칸(행 또는 격자 칸)을 그리는 데 필요한 것
pub struct ItemView {
    pub cells: Vec<SharedString>,
    pub icon: Option<Arc<RenderImage>>,
    pub is_dir: bool,
    pub selected: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ListEvent {
    Sort(ColumnKind),
    Click(usize, crate::ui::geom::Modifiers),
    Open(usize),
}

pub type OnList = Rc<dyn Fn(ListEvent, &mut Window, &mut App)>;

fn modifiers(m: gpui::Modifiers) -> crate::ui::geom::Modifiers {
    let mut out = crate::ui::geom::Modifiers::NONE;
    out.ctrl = m.control;
    out.shift = m.shift;
    out.alt = m.alt;
    out
}

fn fallback_icon(is_dir: bool, px_size: f32) -> AnyElement {
    Icon::new(if is_dir {
        IconName::Folder
    } else {
        IconName::File
    })
    .size(px(px_size))
    .into_any_element()
}

fn clickable(
    element: gpui::Stateful<gpui::Div>,
    index: usize,
    on: OnList,
) -> gpui::Stateful<gpui::Div> {
    element.on_click(move |event, window, cx| {
        if event.click_count() >= 2 {
            on(ListEvent::Open(index), window, cx);
        } else {
            on(
                ListEvent::Click(index, modifiers(event.modifiers())),
                window,
                cx,
            );
        }
    })
}

/// 자세히 보기 머리글 (FR-4) — 열 이름을 누르면 그 열로 정렬한다
pub fn details_header(
    columns: &[(ColumnKind, f32)],
    sort: (SortKey, bool),
    on: OnList,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let cells = columns.iter().map(|(kind, width)| {
        let on = on.clone();
        let kind = *kind;
        let arrow = (kind.sort_key() == Some(sort.0)).then(|| {
            Icon::new(if sort.1 {
                IconName::ChevronUp
            } else {
                IconName::ChevronDown
            })
            .xsmall()
        });
        div()
            .id(ElementId::Name(format!("column-{}", kind.as_key()).into()))
            .debug_selector(move || format!("column-{}", kind.as_key()))
            .w(px(*width))
            .px_2()
            .flex()
            .items_center()
            .gap_1()
            .hover(|cell| cell.bg(theme.list_hover))
            .on_click(move |_, window, cx| on(ListEvent::Sort(kind), window, cx))
            .child(div().truncate().child(kind.label()))
            .children(arrow)
    });
    div()
        .h(px(ROW_HEIGHT + 4.0))
        .flex()
        .items_center()
        .text_xs()
        .text_color(theme.muted_foreground)
        .border_b_1()
        .border_color(theme.border)
        .children(cells)
        .into_any_element()
}

/// 자세히 보기 한 행 — 첫 칸 앞에 아이콘
pub fn details_row(
    index: usize,
    item: ItemView,
    widths: &[f32],
    on: OnList,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let icon = match item.icon {
        Some(image) => img(image).size(px(16.0)).into_any_element(),
        None => fallback_icon(item.is_dir, 16.0),
    };
    let mut cells = item.cells.into_iter().zip(widths.iter().copied());
    let first = cells.next();
    let row = div()
        .id(ElementId::Name(format!("row-{index}").into()))
        .debug_selector(move || format!("row-{index}"))
        .h(px(ROW_HEIGHT))
        .flex()
        .items_center()
        .text_sm()
        .when(item.selected, |row| row.bg(theme.list_active))
        .hover(|row| row.bg(theme.list_hover))
        .children(first.map(|(text, width)| {
            div()
                .w(px(width))
                .px_2()
                .flex()
                .items_center()
                .gap(px(ICON_GAP))
                .child(icon)
                .child(div().truncate().child(text))
        }))
        .children(cells.map(|(text, width)| {
            div()
                .w(px(width))
                .px_2()
                .truncate()
                .text_color(theme.muted_foreground)
                .child(text)
        }));
    clickable(row, index, on).into_any_element()
}

/// 격자 한 줄 — 칸마다 아이콘 위·이름 아래 (FR-23)
pub fn grid_row(
    items: Vec<(usize, ItemView)>,
    cell: crate::ui::geom::Point,
    icon_px: f32,
    on: OnList,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let cells = items.into_iter().map(|(index, item)| {
        let icon = match item.icon {
            Some(image) => img(image).size(px(icon_px)).into_any_element(),
            None => fallback_icon(item.is_dir, icon_px),
        };
        let name = item.cells.into_iter().next().unwrap_or_default();
        let cell_div = div()
            .id(ElementId::Name(format!("cell-{index}").into()))
            .debug_selector(move || format!("cell-{index}"))
            .w(px(cell.x))
            .h(px(cell.y))
            .p_1()
            .flex()
            .flex_col()
            .items_center()
            .gap_1()
            .rounded(theme.radius)
            .text_xs()
            .when(item.selected, |c| c.bg(theme.list_active))
            .hover(|c| c.bg(theme.list_hover))
            .child(icon)
            .child(div().w_full().text_center().line_clamp(2).child(name));
        clickable(cell_div, index, on.clone())
    });
    div()
        .h(px(cell.y))
        .flex()
        .children(cells)
        .into_any_element()
}
