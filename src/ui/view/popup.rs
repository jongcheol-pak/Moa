use gpui::{App, ClickEvent, InteractiveElement, ParentElement, SharedString, Styled, Window, div};
use gpui_component::ActiveTheme;
use gpui_component::menu::PopupMenuItem;

pub fn menu_row(
    selector: String,
    label: impl Into<SharedString>,
    checked: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> PopupMenuItem {
    let label = label.into();
    PopupMenuItem::element(move |_, _| {
        let row = selector.clone();
        let mut text = div().child(label.clone());
        if checked {
            let mark = format!("{selector}-checked");
            text = text.debug_selector(move || mark);
        }
        div().debug_selector(move || row).child(text)
    })
    .checked(checked)
    .on_click(on_click)
}

pub fn menu_item(
    selector: String,
    label: impl Into<SharedString>,
    shortcut: &'static str,
    enabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> PopupMenuItem {
    let label = label.into();
    PopupMenuItem::element(move |_, cx| {
        let row = selector.clone();
        let muted = cx.theme().muted_foreground;
        let mut line = div()
            .debug_selector(move || row)
            .flex()
            .flex_1()
            .justify_between()
            .gap_4()
            .child(label.clone())
            .child(div().text_xs().text_color(muted).child(shortcut));
        if !enabled {
            let mark = format!("{selector}-disabled");
            line = line.child(div().debug_selector(move || mark));
        }
        line
    })
    .disabled(!enabled)
    .on_click(on_click)
}
