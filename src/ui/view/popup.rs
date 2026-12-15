use gpui::{App, ClickEvent, InteractiveElement, ParentElement, SharedString, Window, div};
use gpui_component::menu::PopupMenuItem;

/// 팝업 메뉴 한 줄 — 시험이 찾을 선택자를 달고, 체크된 줄에는 `<선택자>-checked` 도 단다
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
