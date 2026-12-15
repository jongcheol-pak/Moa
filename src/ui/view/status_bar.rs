use gpui::{
    AnyElement, App, ElementId, InteractiveElement, IntoElement, ParentElement, SharedString,
    Styled, Window, div,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::menu::DropdownMenu;
use gpui_component::{ActiveTheme, IconName, Selectable, Sizable};
use std::rc::Rc;

use crate::ui::view::popup::menu_row;
use crate::ui::view_mode::ViewMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusEvent {
    ToggleTree,
    PickView(ViewMode),
}

pub type OnStatus = Rc<dyn Fn(StatusEvent, &mut Window, &mut App)>;

pub struct StatusLine {
    pub tree_on: bool,
    pub tree_tip: &'static str,
    pub view: ViewMode,
    pub message: SharedString,
    pub compare: Option<SharedString>,
    pub summary: SharedString,
}

pub fn status_bar(panel: u32, line: StatusLine, on: OnStatus, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let tree = on.clone();
    let view = on.clone();
    let current = line.view;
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
                        .tooltip(crate::i18n::menu_view())
                        .dropdown_menu(move |mut menu, _, _| {
                            for mode in ViewMode::ALL {
                                let pick = view.clone();
                                menu = menu.item(menu_row(
                                    format!("view-mode-item-{}", mode.as_key()),
                                    mode.label(),
                                    mode == current,
                                    move |_, window, cx| {
                                        pick(StatusEvent::PickView(mode), window, cx)
                                    },
                                ));
                            }
                            menu
                        }),
                ),
        )
        .child(div().flex_1().truncate().child(line.message))
        .children(line.compare.map(|text| {
            div()
                .debug_selector(move || format!("status-compare-{panel}"))
                .flex_none()
                .child(text)
        }))
        .child(div().pr_2().child(line.summary))
        .into_any_element()
}
