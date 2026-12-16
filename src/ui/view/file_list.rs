use crate::app::compare::Mark;
use crate::panel::file_list::SortKey;
use crate::ui::list_common::HIDDEN_ALPHA;
use crate::ui::list_details::ColumnKind;
use crate::ui::list_grid::{
    CELL_PAD_TOP, CELL_PAD_X, CONTENT_META_WIDTH, ICON_TEXT_GAP, LINE_GAP, ROW_ICON_GAP, ROW_ICON_X,
};
use crate::ui::view_mode::{GRID_NAME_ROWS, GRID_SPACING};
use gpui::{
    AnyElement, App, AppContext, ElementId, InteractiveElement, IntoElement, MouseButton,
    ParentElement, RenderImage, SharedString, StatefulInteractiveElement, Styled, Window, div, img,
    prelude::FluentBuilder, px,
};
use gpui_component::{ActiveTheme, Icon, IconName, Sizable};
use std::rc::Rc;
use std::sync::Arc;

pub const ROW_HEIGHT: f32 = 22.0;
pub const HEADER_HEIGHT: f32 = ROW_HEIGHT + 4.0;
const EMPTY_HINT_GAP: f32 = 12.0;
const ICON_GAP: f32 = 6.0;
const COMPARE_ALPHA: f32 = 0.16;

/// 목록 한 칸(행 또는 격자 칸)을 그리는 데 필요한 것
pub struct ItemView {
    pub cells: Vec<SharedString>,
    pub editor: Option<AnyElement>,
    pub icon: Option<Arc<RenderImage>>,
    pub thumb: Option<(Arc<RenderImage>, (f32, f32))>,
    pub is_dir: bool,
    pub is_parent: bool,
    pub selected: bool,
    pub dimmed: bool,
    pub drag: Option<RowDrag>,
    pub mark: Option<Mark>,
}

fn compare_fill(mark: Mark, cx: &App) -> (gpui::Hsla, &'static str) {
    let theme = cx.theme();
    match mark {
        Mark::OnlyHere => (theme.info.opacity(COMPARE_ALPHA), "only"),
        Mark::Differs => (theme.warning.opacity(COMPARE_ALPHA), "diff"),
    }
}

fn with_compare<E: ParentElement + Styled>(
    element: E,
    kind: &'static str,
    index: usize,
    mark: Option<Mark>,
    cx: &App,
) -> E {
    match mark {
        Some(mark) => {
            let (fill, tag) = compare_fill(mark, cx);
            element
                .bg(fill)
                .child(div().debug_selector(move || format!("{kind}-{index}-compare-{tag}")))
        }
        None => element,
    }
}

#[derive(Clone)]
pub struct RowDrag {
    pub panel: u32,
    pub index: usize,
    pub label: SharedString,
    pub image: Option<Arc<RenderImage>>,
    pub count: usize,
}

pub struct DragPreview {
    label: SharedString,
    image: Option<Arc<RenderImage>>,
    icon: Option<Icon>,
    count: usize,
    offset: gpui::Point<gpui::Pixels>,
}

impl DragPreview {
    pub fn label(label: SharedString, offset: gpui::Point<gpui::Pixels>) -> DragPreview {
        DragPreview {
            label,
            image: None,
            icon: None,
            count: 1,
            offset,
        }
    }

    pub fn with_icon(mut self, icon: Icon) -> DragPreview {
        self.icon = Some(icon);
        self
    }
}

impl gpui::Render for DragPreview {
    fn render(&mut self, _: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        use crate::ui::drag_preview::{CURSOR_OFFSET, PREVIEW_ALPHA, PREVIEW_PX};
        let theme = cx.theme();
        let art = match self.image.clone() {
            Some(image) => img(image)
                .size(px(PREVIEW_PX))
                .opacity(PREVIEW_ALPHA)
                .into_any_element(),
            None => div()
                .px_2()
                .py_1()
                .flex()
                .items_center()
                .gap_1()
                .rounded(theme.radius)
                .border_1()
                .border_color(theme.border)
                .bg(theme.popover)
                .text_sm()
                .text_color(theme.popover_foreground)
                .children(self.icon.clone().map(|icon| icon.xsmall()))
                .child(self.label.clone())
                .into_any_element(),
        };
        div()
            .pl(self.offset.x + px(CURSOR_OFFSET))
            .pt(self.offset.y + px(CURSOR_OFFSET))
            .child(
                div()
                    .debug_selector(|| "drag-preview".into())
                    .relative()
                    .child(art)
                    .when(self.count > 1, |line| {
                        line.child(
                            div()
                                .px_1()
                                .rounded(theme.radius)
                                .bg(theme.primary)
                                .text_color(theme.primary_foreground)
                                .text_xs()
                                .child(self.count.to_string()),
                        )
                    }),
            )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ListEvent {
    Sort(ColumnKind),
    Click(usize, crate::ui::geom::Modifiers),
    Open(usize),
    ClearSelection,
    Context(Option<usize>, crate::ui::geom::Point),
}

pub fn secondary_point(event: &gpui::ClickEvent) -> Option<crate::ui::geom::Point> {
    event.is_secondary().then(|| {
        let at = event.position();
        crate::ui::geom::Point::new(f32::from(at.x), f32::from(at.y))
    })
}

pub type OnList = Rc<dyn Fn(ListEvent, &mut Window, &mut App)>;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HeaderEvent {
    Press {
        kind: ColumnKind,
        resize: bool,
        x: f32,
    },
    Release {
        kind: ColumnKind,
        x: f32,
    },
}

pub type OnHeader = Rc<dyn Fn(HeaderEvent, &mut Window, &mut App)>;

const HANDLE_WIDTH: f32 = 6.0;

fn modifiers(m: gpui::Modifiers) -> crate::ui::geom::Modifiers {
    let mut out = crate::ui::geom::Modifiers::NONE;
    out.ctrl = m.control;
    out.shift = m.shift;
    out.alt = m.alt;
    out
}

fn parent_icon(index: usize, px_size: f32) -> AnyElement {
    div()
        .debug_selector(move || format!("row-{index}-parent-icon"))
        .flex_none()
        .child(Icon::new(crate::ui::icon::Icon::FolderUp.lucide()).size(px(px_size)))
        .into_any_element()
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
    drag: Option<RowDrag>,
) -> gpui::Stateful<gpui::Div> {
    let context = on.clone();
    element
        .when_some(drag, |element, drag| {
            element.on_drag(drag, |drag, offset, _, cx| {
                cx.new(|_| DragPreview {
                    label: drag.label.clone(),
                    image: drag.image.clone(),
                    icon: None,
                    count: drag.count,
                    offset,
                })
            })
        })
        .on_aux_click(move |event, window, cx| {
            if let Some(at) = secondary_point(event) {
                cx.stop_propagation();
                context(ListEvent::Context(Some(index), at), window, cx);
            }
        })
        .on_click(move |event, window, cx| {
            cx.stop_propagation();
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

pub type ColumnMenu = Rc<
    dyn Fn(
        gpui_component::menu::PopupMenu,
        &mut Window,
        &mut gpui::Context<gpui_component::menu::PopupMenu>,
    ) -> gpui_component::menu::PopupMenu,
>;

/// 자세히 보기 머리글 (FR-4) — 열 이름을 누르면 그 열로 정렬한다
pub fn details_header(
    columns: &[(ColumnKind, f32)],
    sort: (SortKey, bool),
    on: OnHeader,
    column_menu: Option<ColumnMenu>,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let last = columns.len().saturating_sub(1);
    let mut edge = 0.0;
    let handles: Vec<AnyElement> = columns
        .iter()
        .enumerate()
        .map(|(slot, (kind, width))| {
            edge += width;
            let on = on.clone();
            let kind = *kind;
            div()
                .debug_selector(move || format!("column-handle-{slot}"))
                .absolute()
                .top_0()
                .h_full()
                .left(px(edge - HANDLE_WIDTH / 2.0))
                .w(px(HANDLE_WIDTH))
                .flex()
                .justify_center()
                .cursor_col_resize()
                .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                    cx.stop_propagation();
                    let x = f32::from(event.position.x);
                    on(
                        HeaderEvent::Press {
                            kind,
                            resize: true,
                            x,
                        },
                        window,
                        cx,
                    );
                })
                .when(slot < last, |handle| {
                    handle.child(
                        div()
                            .debug_selector(move || format!("column-sep-{slot}"))
                            .w(px(1.0))
                            .h_full()
                            .bg(theme.border),
                    )
                })
                .into_any_element()
        })
        .collect();
    let cells = columns.iter().map(|(kind, width)| {
        let press = on.clone();
        let release = on.clone();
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
            .flex_none()
            .w(px(*width))
            .px_2()
            .flex()
            .items_center()
            .gap_1()
            .hover(|cell| cell.bg(theme.list_hover))
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                let x = f32::from(event.position.x);
                press(
                    HeaderEvent::Press {
                        kind,
                        resize: false,
                        x,
                    },
                    window,
                    cx,
                );
            })
            .on_mouse_up(MouseButton::Left, move |event, window, cx| {
                let x = f32::from(event.position.x);
                release(HeaderEvent::Release { kind, x }, window, cx);
            })
            .child(div().truncate().child(kind.label()))
            .children(arrow)
    });
    div()
        .id("details-header")
        .debug_selector(|| "details-header".into())
        .on_click(|_, _, cx| cx.stop_propagation())
        .relative()
        .h(px(HEADER_HEIGHT))
        .flex()
        .items_center()
        .text_xs()
        .text_color(theme.muted_foreground)
        .border_b_1()
        .border_color(theme.border)
        .children(cells)
        .children(handles)
        .map(|header| match column_menu {
            Some(build) => {
                use gpui_component::menu::ContextMenuExt;
                header
                    .context_menu(move |menu, window, cx| build(menu, window, cx))
                    .into_any_element()
            }
            None => header.into_any_element(),
        })
}

/// 자세히 보기 한 행 — 첫 칸 앞에 아이콘
pub fn details_row(
    index: usize,
    mut item: ItemView,
    widths: &[f32],
    on: OnList,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let icon = match item.icon {
        _ if item.is_parent => parent_icon(index, 16.0),
        Some(image) => img(image).size(px(16.0)).into_any_element(),
        None => fallback_icon(item.is_dir, 16.0),
    };
    let dimmed = item.dimmed;
    let drag = item.drag.take();
    let mut editor = item.editor;
    let mut cells = item.cells.into_iter().zip(widths.iter().copied());
    let first = cells.next();
    let row = div()
        .id(ElementId::Name(format!("row-{index}").into()))
        .debug_selector(move || format!("row-{index}"))
        .h(px(ROW_HEIGHT))
        .flex()
        .items_center()
        .text_sm()
        .map(|row| with_compare(row, "row", index, item.mark, cx))
        .when(item.selected, |row| row.bg(theme.list_active))
        .hover(|row| row.bg(theme.list_hover))
        .children(first.map(|(text, width)| {
            div()
                .flex_none()
                .w(px(width))
                .px_2()
                .flex()
                .items_center()
                .gap(px(ICON_GAP))
                .when(dimmed, |cell| cell.opacity(HIDDEN_ALPHA))
                .child(icon)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(name_or_editor(text, editor.take())),
                )
        }))
        .children(cells.enumerate().map(|(slot, (text, width))| {
            let col = slot + 1;
            let tip = text.clone();
            div()
                .id(ElementId::Name(format!("row-{index}-col-{col}").into()))
                .debug_selector(move || format!("row-{index}-col-{col}"))
                .flex_none()
                .w(px(width))
                .px_2()
                .truncate()
                .text_color(theme.muted_foreground)
                .when(dimmed, |cell| cell.opacity(HIDDEN_ALPHA))
                .when(!tip.is_empty(), |cell| {
                    cell.child(div().debug_selector(move || format!("row-{index}-col-{col}-tip")))
                        .tooltip(move |window, cx| {
                            gpui_component::tooltip::Tooltip::new(tip.clone()).build(window, cx)
                        })
                })
                .child(text)
        }));
    clickable(row, index, on, drag).into_any_element()
}

fn name_or_editor(name: SharedString, editor: Option<AnyElement>) -> AnyElement {
    match editor {
        Some(editor) => div().w_full().child(editor).into_any_element(),
        None => div().truncate().child(name).into_any_element(),
    }
}

/// 읽는 중인데 보여줄 목록이 아직 없을 때 목록 자리에 세우는 막대 (README §4)
pub fn skeleton(_cx: &App) -> AnyElement {
    use crate::ui::remote_states::{
        SKELETON_BAR_HEIGHT, SKELETON_BARS, SKELETON_FILL, SKELETON_GAP, SKELETON_TOP,
    };
    let bars = (0..SKELETON_BARS).map(|index| {
        let ratio = 0.55 + (index % 4) as f32 * 0.12;
        div()
            .id(ElementId::Name(format!("skeleton-{index}").into()))
            .debug_selector(move || format!("skeleton-{index}"))
            .h(px(SKELETON_BAR_HEIGHT))
            .w(gpui::relative(ratio))
            .bg(gpui::rgb(SKELETON_FILL))
    });
    div()
        .flex_1()
        .flex()
        .flex_col()
        .pt(px(SKELETON_TOP))
        .px_2()
        .gap(px(SKELETON_GAP))
        .children(bars)
        .into_any_element()
}

/// 안내 문구가 목록 자리 위쪽에서 떨어지는 거리 — 첫 줄(자세히 보기는 머리글 + 한 행) 아래
pub fn hint_top(mode: crate::ui::view_mode::ViewMode) -> f32 {
    let first_row = if mode.is_details() {
        HEADER_HEIGHT + ROW_HEIGHT
    } else {
        mode.cell_size().y
    };
    first_row + EMPTY_HINT_GAP
}

/// 항목이 없는 폴더의 목록 자리 안내 — 첫 줄 아래 가운데 (2026-08-16·08-17 사용자 요청)
pub fn list_hint(text: &'static str, top: f32, cx: &App) -> AnyElement {
    div()
        .id("list-hint")
        .debug_selector(|| "list-hint".to_owned())
        .absolute()
        .top(px(top))
        .left_0()
        .right_0()
        .flex()
        .justify_center()
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .child(text)
        .into_any_element()
}

/// 칸 안 배치 — 아이콘 위·이름 아래, 아이콘 왼쪽 한 줄, 아이콘 왼쪽 여러 줄(타일) (FR-23)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellLayout {
    Stacked,
    Inline,
    Tile,
}

/// 칸을 어떻게 놓는가 — 칸 안 배치와, 줄을 세로로 쌓는지 (FR-23)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridShape {
    pub layout: CellLayout,
    pub vertical: bool,
}

fn item_icon(index: usize, item: &mut ItemView, icon_px: f32) -> AnyElement {
    if let Some((image, (w, h))) = item.thumb.take() {
        return div()
            .flex_none()
            .size(px(icon_px))
            .flex()
            .items_center()
            .justify_center()
            .child(
                img(image)
                    .w(px(w))
                    .h(px(h))
                    .debug_selector(move || format!("thumb-{index}")),
            )
            .into_any_element();
    }
    match item.icon.take() {
        _ if item.is_parent => parent_icon(index, icon_px),
        Some(image) => img(image).size(px(icon_px)).flex_none().into_any_element(),
        None => fallback_icon(item.is_dir, icon_px),
    }
}

/// 격자 한 줄(또는 세로 흐름의 한 열) — 칸마다 아이콘과 이름 (FR-23)
pub fn grid_row(
    items: Vec<(usize, ItemView)>,
    cell: crate::ui::geom::Point,
    icon_px: f32,
    shape: GridShape,
    on: OnList,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let cells = items.into_iter().map(|(index, mut item)| {
        let icon = item_icon(index, &mut item, icon_px);
        let editor = item.editor.take();
        let drag = item.drag.take();
        let mut lines = item.cells.into_iter();
        let name = lines.next().unwrap_or_default();
        let cell_div = div()
            .id(ElementId::Name(format!("cell-{index}").into()))
            .debug_selector(move || format!("cell-{index}"))
            .flex_none()
            .w(px(cell.x))
            .h(px(cell.y))
            .flex()
            .rounded(theme.radius)
            .text_xs()
            .map(|c| with_compare(c, "cell", index, item.mark, cx))
            .when(item.selected, |c| c.bg(theme.list_active))
            .when(item.dimmed, |c| c.opacity(HIDDEN_ALPHA))
            .hover(|c| c.bg(theme.list_hover))
            .map(|c| match shape.layout {
                CellLayout::Inline => c
                    .flex_row()
                    .items_center()
                    .pl(px(ROW_ICON_X))
                    .pr(px(CELL_PAD_X))
                    .gap(px(ROW_ICON_GAP))
                    .child(icon)
                    .child(div().flex_1().min_w_0().child(name_or_editor(name, editor))),
                CellLayout::Tile => c
                    .flex_row()
                    .items_center()
                    .pl(px(ROW_ICON_X))
                    .pr(px(CELL_PAD_X))
                    .gap(px(ROW_ICON_GAP))
                    .child(icon)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(LINE_GAP))
                            .child(name_or_editor(name, editor))
                            .children(lines.take(2).map(|line| {
                                div()
                                    .truncate()
                                    .text_color(theme.muted_foreground)
                                    .child(line)
                            })),
                    ),
                CellLayout::Stacked => c
                    .flex_col()
                    .items_center()
                    .pt(px(CELL_PAD_TOP))
                    .px(px(CELL_PAD_X))
                    .gap(px(ICON_TEXT_GAP))
                    .child(icon)
                    .child(match editor {
                        Some(editor) => div().w_full().child(editor).into_any_element(),
                        None => div()
                            .w_full()
                            .text_center()
                            .line_clamp(GRID_NAME_ROWS)
                            .child(name)
                            .into_any_element(),
                    }),
            });
        clickable(cell_div, index, on.clone(), drag)
    });
    div()
        .flex()
        .gap(px(GRID_SPACING))
        .map(|line| {
            if shape.vertical {
                line.flex_col().w(px(cell.x))
            } else {
                line.h(px(cell.y + GRID_SPACING)).items_start()
            }
        })
        .children(cells)
        .into_any_element()
}

/// 내용 보기 한 행 — 왼쪽에 이름·종류, 오른쪽 고정 폭에 수정한 날짜·크기 (FR-23)
pub fn content_row(
    index: usize,
    mut item: ItemView,
    height: f32,
    icon_px: f32,
    on: OnList,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let icon = item_icon(index, &mut item, icon_px);
    let editor = item.editor.take();
    let drag = item.drag.take();
    let mut lines = item.cells.into_iter();
    let name = lines.next().unwrap_or_default();
    let kind = lines.next().unwrap_or_default();
    let meta: Vec<SharedString> = lines.collect();
    let row = div()
        .id(ElementId::Name(format!("row-{index}").into()))
        .debug_selector(move || format!("row-{index}"))
        .h(px(height))
        .w_full()
        .flex()
        .items_center()
        .pl(px(ROW_ICON_X))
        .pr(px(CELL_PAD_X))
        .gap(px(ROW_ICON_GAP))
        .text_sm()
        .border_b_1()
        .border_color(theme.border)
        .map(|row| with_compare(row, "row", index, item.mark, cx))
        .when(item.selected, |row| row.bg(theme.list_active))
        .when(item.dimmed, |row| row.opacity(HIDDEN_ALPHA))
        .hover(|row| row.bg(theme.list_hover))
        .child(icon)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(LINE_GAP))
                .child(name_or_editor(name, editor))
                .child(
                    div()
                        .truncate()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(kind),
                ),
        )
        .child(
            div()
                .flex_none()
                .w(px(CONTENT_META_WIDTH))
                .flex()
                .flex_col()
                .items_end()
                .gap(px(LINE_GAP))
                .text_xs()
                .text_color(theme.muted_foreground)
                .children(
                    meta.into_iter()
                        .rev()
                        .map(|line| div().truncate().child(line)),
                ),
        );
    clickable(row, index, on, drag).into_any_element()
}
