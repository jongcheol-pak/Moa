use gpui::{
    AnyElement, App, ElementId, InteractiveElement, IntoElement, ParentElement, SharedString,
    Styled, Window, div,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::{ActiveTheme, IconName, Selectable, Sizable};
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusEvent {
    ToggleTree,
    NextView,
}

pub type OnStatus = Rc<dyn Fn(StatusEvent, &mut Window, &mut App)>;

/// 패널 상태 줄 — 트리 토글·보기 전환·알림 문구, 오른쪽 끝에 항목 수
pub struct StatusLine {
    pub tree_on: bool,
    pub tree_tip: &'static str,
    pub view_label: &'static str,
    pub message: SharedString,
    pub summary: SharedString,
}

pub fn status_bar(panel: u32, line: StatusLine, on: OnStatus, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let tree = on.clone();
    let view = on.clone();
    div()
        .h_7()
        .px_1()
        .flex()
        .items_center()
        .gap_1()
        .text_xs()
        .text_color(theme.muted_foreground)
        .border_b_1()
        .border_color(theme.border)
        .child(
            div().debug_selector(|| "tree-toggle".into()).child(
                Button::new(ElementId::Name(format!("tree-toggle-{panel}").into()))
                    .ghost()
                    .xsmall()
                    .selected(line.tree_on)
                    .icon(IconName::FolderOpen)
                    .tooltip(line.tree_tip)
                    .on_click(move |_, window, cx| tree(StatusEvent::ToggleTree, window, cx)),
            ),
        )
        .child(
            gpui::div()
                .debug_selector(move || format!("view-mode-{panel}"))
                .child(
                    Button::new(ElementId::Name(format!("view-mode-{panel}").into()))
                        .ghost()
                        .xsmall()
                        .icon(IconName::LayoutDashboard)
                        .tooltip(line.view_label)
                        .on_click(move |_, window, cx| view(StatusEvent::NextView, window, cx)),
                ),
        )
        .child(div().flex_1().truncate().child(line.message))
        .child(div().pr_2().child(line.summary))
        .into_any_element()
}
