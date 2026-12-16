use gpui::{
    App, ClickEvent, InteractiveElement, ParentElement, SharedString, Styled, Window, div,
    prelude::FluentBuilder,
};
use gpui_component::menu::PopupMenuItem;
use gpui_component::{ActiveTheme, Sizable};

pub fn menu_row(
    selector: String,
    label: impl Into<SharedString>,
    icon: Option<crate::ui::icon::Icon>,
    checked: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> PopupMenuItem {
    let label = label.into();
    let item = PopupMenuItem::element(move |_, cx| {
        let row = selector.clone();
        let mut text = div().child(label.clone());
        if checked {
            let mark = format!("{selector}-checked");
            text = text.debug_selector(move || mark);
        }
        let Some(icon) = icon else {
            return div().debug_selector(move || row).child(text);
        };
        let icon_mark = format!("{selector}-icon");
        let dot = div().w_2().flex().justify_center().when(checked, |slot| {
            slot.child(
                gpui_component::Icon::new(crate::ui::icon::Icon::DotOutline.lucide())
                    .xsmall()
                    .text_color(cx.theme().foreground),
            )
        });
        div()
            .debug_selector(move || row)
            .flex()
            .items_center()
            .gap_2()
            .child(dot)
            .child(
                div()
                    .debug_selector(move || icon_mark)
                    .child(gpui_component::Icon::new(icon.lucide()).small()),
            )
            .child(text)
    });
    match icon {
        Some(_) => item.on_click(on_click),
        None => item.checked(checked).on_click(on_click),
    }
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
            menu_row(
                selector,
                row.label,
                None,
                row.checked,
                move |_, window, cx| on(index, window, cx),
            )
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
