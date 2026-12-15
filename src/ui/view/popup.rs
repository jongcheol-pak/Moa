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

pub struct ColumnMenuRow {
    pub key: String,
    pub label: SharedString,
    pub checked: bool,
    pub enabled: bool,
}

pub type OnColumnPick = std::rc::Rc<dyn Fn(usize, &mut Window, &mut App)>;

pub fn column_menu(
    mut menu: gpui_component::menu::PopupMenu,
    prefix: &'static str,
    rows: Vec<ColumnMenuRow>,
    on_pick: OnColumnPick,
) -> gpui_component::menu::PopupMenu {
    menu = menu.label(crate::i18n::menu_columns());
    for (index, row) in rows.into_iter().enumerate() {
        let on = on_pick.clone();
        let selector = format!("{prefix}-{}", row.key);
        menu = menu.item(
            menu_row(selector, row.label, row.checked, move |_, window, cx| {
                on(index, window, cx)
            })
            .disabled(!row.enabled),
        );
    }
    menu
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
