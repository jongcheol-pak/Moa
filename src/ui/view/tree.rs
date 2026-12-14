use gpui::{
    AnyElement, App, ElementId, InteractiveElement, IntoElement, ParentElement, RenderImage,
    SharedString, StatefulInteractiveElement, Styled, Window, div, img, prelude::FluentBuilder, px,
};
use gpui_component::{ActiveTheme, Icon, IconName, Sizable};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

const INDENT: f32 = 14.0;
const ROW_HEIGHT: f32 = 24.0;
const ICON_PX: f32 = 16.0;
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
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeEvent {
    Toggle(PathBuf),
    Choose(PathBuf),
}

pub type OnTree = Rc<dyn Fn(TreeEvent, &mut Window, &mut App)>;

/// 폴더 트리 (FR-9·FR-56) — 즐겨찾기·드라이브·펼친 하위 폴더를 한 열로 잇는다
pub fn tree(panel: u32, rows: Vec<TreeRow>, on: OnTree, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let items = rows.into_iter().enumerate().map(|(index, row)| {
        let toggle = on.clone();
        let choose = on.clone();
        let toggle_path = row.path.clone();
        let choose_path = row.path.clone();
        div()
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
            .on_click(move |_, window, cx| {
                choose(TreeEvent::Choose(choose_path.clone()), window, cx)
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
            .child(match row.icon {
                Some(icon) => img(icon).size(px(ICON_PX)).into_any_element(),
                None => Icon::new(IconName::Folder).small().into_any_element(),
            })
            .child(div().truncate().child(row.label))
    });
    div()
        .id(ElementId::Name(format!("tree-scroll-{panel}").into()))
        .w(px(TREE_WIDTH))
        .h_full()
        .py_1()
        .flex()
        .flex_col()
        .overflow_y_scroll()
        .border_r_1()
        .border_color(theme.border)
        .bg(theme.sidebar)
        .children(items)
        .into_any_element()
}
