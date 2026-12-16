pub mod address_bar;
pub mod connections;
pub mod dock;
pub mod file_list;
pub mod log;
pub mod popup;
pub mod queue;
pub mod remote;
pub mod shell_menu;
pub mod sidebar;
pub mod site_manager;
pub mod splitter;
pub mod status_bar;
pub mod tabs;
pub mod titlebar;
pub mod tree;

pub fn with_vertical_scrollbar(
    list: impl gpui::IntoElement,
    handle: &gpui::UniformListScrollHandle,
) -> gpui::Div {
    use gpui::{ParentElement, Styled};
    gpui::div()
        .relative()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(list)
        .child(gpui_component::scroll::Scrollbar::vertical(handle))
}
