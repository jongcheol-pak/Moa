use crate::remote::types::CONNECTION_LIMIT_RANGE;
use crate::ui::dialog::{ButtonSpec, Dialog, DialogEvent, modal};
use crate::ui::site_manager::{
    self as sm, ListAction, ManagerTab, SiteChoice, SiteField, SiteManagerEvent, SiteManagerView,
    SiteSubDialog,
};
use crate::ui::view::popup::menu_item;
use gpui::{
    AnyElement, App, AppContext, ElementId, Entity, InteractiveElement, IntoElement, MouseButton,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px,
};
use gpui_component::button::Button;
use gpui_component::checkbox::Checkbox;
use gpui_component::input::{Input, InputState};
use gpui_component::menu::{ContextMenuExt, DropdownMenu};
use gpui_component::radio::Radio;
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{ActiveTheme, Disableable, IconName, Sizable};
use std::collections::HashMap;
use std::rc::Rc;

const BODY_HEIGHT: f32 =
    sm::DIALOG_HEIGHT - sm::HEADER_HEIGHT - sm::ERROR_ROW_HEIGHT - crate::ui::dialog::FOOTER_HEIGHT;
const CONFLICT_PREVIEW: usize = 5;
const SUB_DIALOG_WIDTH: f32 = 420.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SiteViewEvent {
    App(SiteManagerEvent),
    Hover(usize),
    Drop(usize),
}

pub(crate) type OnSiteManager = Rc<dyn Fn(SiteViewEvent, &mut Window, &mut App)>;
pub(crate) type SiteInputs = HashMap<SiteField, Entity<InputState>>;

#[derive(Clone)]
pub struct SiteListDrag {
    pub from: usize,
    pub label: SharedString,
}

fn emit(on: &OnSiteManager, event: SiteManagerEvent) -> impl Fn(&mut Window, &mut App) + 'static {
    let on = on.clone();
    move |window, cx| on(SiteViewEvent::App(event.clone()), window, cx)
}

fn field(
    inputs: &SiteInputs,
    which: SiteField,
    selector: &'static str,
    enabled: bool,
) -> AnyElement {
    match inputs.get(&which) {
        Some(input) => div()
            .debug_selector(move || selector.into())
            .flex_1()
            .child(Input::new(input).small().disabled(!enabled))
            .into_any_element(),
        None => div().flex_1().into_any_element(),
    }
}

fn label(text: &'static str, enabled: bool, cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .w(px(crate::ui::widgets::FORM_LABEL_WIDTH))
        .flex_none()
        .text_color(if enabled {
            theme.foreground
        } else {
            theme.muted_foreground
        })
        .child(text)
        .into_any_element()
}

fn form_row(children: impl IntoIterator<Item = AnyElement>) -> AnyElement {
    div()
        .h(px(crate::ui::widgets::FORM_FIELD_HEIGHT))
        .flex()
        .items_center()
        .gap_2()
        .children(children)
        .into_any_element()
}

fn dropdown<T: Copy + PartialEq + 'static>(
    key: &'static str,
    options: Vec<(T, &'static str)>,
    current: T,
    enabled: bool,
    choice: fn(T) -> SiteChoice,
    on: &OnSiteManager,
) -> AnyElement {
    let shown = options
        .iter()
        .find(|(value, _)| *value == current)
        .or(options.first())
        .map_or("", |(_, text)| *text);
    let on = on.clone();
    div()
        .debug_selector(move || format!("sm-{key}"))
        .flex_1()
        .child(
            Button::new(ElementId::Name(format!("sm-{key}").into()))
                .outline()
                .small()
                .w_full()
                .label(shown)
                .disabled(!enabled)
                .dropdown_menu(move |mut menu, _, _| {
                    for (index, (value, text)) in options.iter().enumerate() {
                        let (value, on) = (*value, on.clone());
                        menu = menu.item(menu_item(
                            format!("sm-{key}-{index}"),
                            *text,
                            "",
                            true,
                            move |_, window, cx| {
                                on(
                                    SiteViewEvent::App(SiteManagerEvent::Choice(choice(value))),
                                    window,
                                    cx,
                                )
                            },
                        ));
                    }
                    menu
                }),
        )
        .into_any_element()
}

fn grid_button(
    selector: String,
    text: &'static str,
    enabled: bool,
    run: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    div()
        .debug_selector({
            let selector = selector.clone();
            move || selector
        })
        .flex_1()
        .child(
            Button::new(ElementId::Name(selector.into()))
                .outline()
                .small()
                .w_full()
                .h(px(sm::GRID_BUTTON_HEIGHT))
                .label(text)
                .disabled(!enabled)
                .on_click(move |_, window, cx| run(window, cx)),
        )
        .into_any_element()
}

fn list(
    view: &SiteManagerView,
    inputs: &SiteInputs,
    insert: Option<usize>,
    on: &OnSiteManager,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let last = view.rows.len().saturating_sub(1);
    let rows = view.rows.iter().enumerate().map(|(index, row)| {
        let id = row.id;
        let selector = format!("sm-row-{}", id.0);
        let line = match insert {
            Some(slot) if slot == index => Some(true),
            Some(slot) if slot == index + 1 && index == last => Some(false),
            _ => None,
        };
        let dot = if row.connected {
            theme.success
        } else {
            theme.muted_foreground
        };
        let editing = (row.selected && view.renaming)
            .then(|| inputs.get(&SiteField::Rename).cloned())
            .flatten();
        let (pick, start, menu_on, hover, drop) =
            (on.clone(), on.clone(), on.clone(), on.clone(), on.clone());
        let right = emit(on, SiteManagerEvent::Pick(id));
        let finish = emit(on, SiteManagerEvent::FinishRename);
        div()
            .id(ElementId::Name(selector.clone().into()))
            .debug_selector(move || selector.clone())
            .h(px(sm::LIST_ROW_HEIGHT))
            .px_2()
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .relative()
            .rounded(theme.radius)
            .when(row.selected, |row| row.bg(theme.list_active))
            .hover(|row| row.bg(theme.list_hover))
            .child(
                div()
                    .size(px(sm::LIST_ICON / 2.0))
                    .flex_none()
                    .rounded_full()
                    .bg(dot),
            )
            .map(|line_row| match editing {
                Some(input) => line_row.child(
                    div()
                        .debug_selector(|| "sm-rename".into())
                        .flex_1()
                        .on_mouse_down_out(move |_, window, cx| finish(window, cx))
                        .child(Input::new(&input).xsmall()),
                ),
                None => line_row.child(div().flex_1().truncate().child(row.name.clone())),
            })
            .on_click(move |event, window, cx| {
                pick(SiteViewEvent::App(SiteManagerEvent::Pick(id)), window, cx);
                if event.click_count() >= 2 {
                    start(
                        SiteViewEvent::App(SiteManagerEvent::List(ListAction::StartRename)),
                        window,
                        cx,
                    );
                }
            })
            .on_mouse_down(MouseButton::Right, move |_, window, cx| right(window, cx))
            .on_drag(
                SiteListDrag {
                    from: index,
                    label: row.name.clone().into(),
                },
                |drag, offset, _, cx| {
                    cx.new(|_| {
                        crate::ui::view::file_list::DragPreview::label(drag.label.clone(), offset)
                    })
                },
            )
            .on_drag_move(
                move |event: &gpui::DragMoveEvent<SiteListDrag>, window, cx| {
                    let bounds = event.bounds;
                    if !bounds.contains(&event.event.position) {
                        return;
                    }
                    let span = [(f32::from(bounds.top()), f32::from(bounds.bottom()))];
                    let y = f32::from(event.event.position.y);
                    let slot = index + crate::ui::widgets::insert_index_at(y, &span);
                    hover(SiteViewEvent::Hover(slot), window, cx);
                },
            )
            .on_drop(move |drag: &SiteListDrag, window, cx| {
                drop(SiteViewEvent::Drop(drag.from), window, cx)
            })
            .when_some(line, |row, top| {
                let edge = px(-crate::ui::widgets::INSERT_LINE_HEIGHT / 2.0);
                row.child(
                    div()
                        .debug_selector(|| "sm-insert-line".into())
                        .absolute()
                        .left_0()
                        .right_0()
                        .h(px(crate::ui::widgets::INSERT_LINE_HEIGHT))
                        .when(top, |line| line.top(edge))
                        .when(!top, |line| line.bottom(edge))
                        .bg(theme.ring),
                )
            })
            .context_menu(move |mut menu, _, _| {
                for (index, (text, action)) in sm::row_menu_items().into_iter().enumerate() {
                    let on = menu_on.clone();
                    menu = menu.item(menu_item(
                        format!("sm-row-menu-{index}"),
                        text,
                        "",
                        true,
                        move |_, window, cx| {
                            on(SiteViewEvent::App(SiteManagerEvent::Pick(id)), window, cx);
                            on(
                                SiteViewEvent::App(SiteManagerEvent::List(action)),
                                window,
                                cx,
                            );
                        },
                    ));
                }
                menu
            })
    });
    let well = view.well;
    let well_on = on.clone();
    let empty = div()
        .id("sm-well-empty")
        .debug_selector(|| "sm-well-empty".into())
        .flex_1()
        .min_h(px(sm::LIST_ROW_HEIGHT))
        .context_menu(move |mut menu, _, _| {
            for (index, (text, outcome, enabled)) in well.into_iter().enumerate() {
                let on = well_on.clone();
                menu = menu.item(menu_item(
                    format!("sm-well-menu-{index}"),
                    text,
                    "",
                    enabled,
                    move |_, window, cx| {
                        on(
                            SiteViewEvent::App(SiteManagerEvent::Bottom(outcome)),
                            window,
                            cx,
                        )
                    },
                ));
            }
            menu
        });
    div()
        .debug_selector(|| "sm-well".into())
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .overflow_hidden()
        .border_1()
        .border_color(theme.border)
        .rounded(theme.radius)
        .bg(theme.background)
        .child(
            div()
                .id("sm-well")
                .flex_1()
                .min_h_0()
                .p_1()
                .flex()
                .flex_col()
                .overflow_y_scrollbar()
                .children(rows)
                .child(empty),
        )
        .into_any_element()
}

fn left_column(
    view: &SiteManagerView,
    inputs: &SiteInputs,
    insert: Option<usize>,
    on: &OnSiteManager,
    cx: &App,
) -> AnyElement {
    let top = [
        (crate::i18n::site_rename(), ListAction::StartRename),
        (crate::i18n::site_delete(), ListAction::Delete),
        (crate::i18n::site_duplicate(), ListAction::Duplicate),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, (text, action))| {
        grid_button(
            format!("sm-top-{index}"),
            text,
            view.has_selection,
            emit(on, SiteManagerEvent::List(action)),
        )
    });
    let bottom = view
        .well
        .into_iter()
        .enumerate()
        .map(|(index, (text, outcome, enabled))| {
            grid_button(
                format!("sm-bottom-{index}"),
                text,
                enabled,
                emit(on, SiteManagerEvent::Bottom(outcome)),
            )
        });
    div()
        .w(px(sm::LEFT_WIDTH))
        .flex_none()
        .h_full()
        .flex()
        .flex_col()
        .gap(px(sm::LEFT_GAP))
        .child(div().child(crate::i18n::site_list_label()))
        .child(list(view, inputs, insert, on, cx))
        .child(
            div()
                .debug_selector(|| "sm-top".into())
                .flex()
                .gap(px(sm::GRID_GAP))
                .children(top),
        )
        .child(
            div()
                .debug_selector(|| "sm-bottom".into())
                .flex()
                .gap(px(sm::GRID_GAP))
                .children(bottom),
        )
        .into_any_element()
}

fn tabs(view: &SiteManagerView, on: &OnSiteManager, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let items = [
        (ManagerTab::General, crate::i18n::site_tab_general()),
        (ManagerTab::Transfer, crate::i18n::site_tab_transfer()),
        (ManagerTab::Charset, crate::i18n::site_tab_charset()),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, (tab, text))| {
        let active = view.tab == tab;
        let run = emit(on, SiteManagerEvent::Choice(SiteChoice::Tab(tab)));
        div()
            .id(ElementId::Name(format!("sm-tab-{index}").into()))
            .debug_selector(move || format!("sm-tab-{index}"))
            .h(px(sm::TAB_HEIGHT))
            .px(px(sm::TAB_PAD_X))
            .flex()
            .items_center()
            .border_b_2()
            .border_color(if active {
                theme.primary
            } else {
                gpui::transparent_black()
            })
            .text_color(if active {
                theme.foreground
            } else {
                theme.muted_foreground
            })
            .hover(|tab| tab.text_color(theme.foreground))
            .child(text)
            .on_click(move |_, window, cx| run(window, cx))
    });
    div()
        .flex()
        .border_b_1()
        .border_color(theme.border)
        .children(items)
        .into_any_element()
}

fn general(
    view: &SiteManagerView,
    inputs: &SiteInputs,
    on: &OnSiteManager,
    cx: &App,
) -> AnyElement {
    let browse = emit(on, SiteManagerEvent::Browse);
    div()
        .debug_selector(|| "sm-general".into())
        .flex()
        .flex_col()
        .gap(px(sm::FORM_ROW_GAP))
        .child(form_row([
            label(crate::i18n::site_label_protocol(), true, cx),
            dropdown(
                "protocol",
                sm::protocol_options().to_vec(),
                view.protocol,
                true,
                SiteChoice::Protocol,
                on,
            ),
        ]))
        .child(form_row([
            label(crate::i18n::site_label_host(), true, cx),
            field(inputs, SiteField::Host, "sm-field-host", true),
            div()
                .ml(px(sm::PORT_LABEL_MARGIN))
                .child(crate::i18n::site_label_port())
                .into_any_element(),
            div()
                .w(px(sm::PORT_WIDTH))
                .flex()
                .child(field(inputs, SiteField::Port, "sm-field-port", true))
                .into_any_element(),
        ]))
        .child(form_row([
            label(
                crate::i18n::site_label_encryption(),
                view.encryption_enabled,
                cx,
            ),
            dropdown(
                "encryption",
                sm::encryption_options().to_vec(),
                view.encryption,
                view.encryption_enabled,
                SiteChoice::Encryption,
                on,
            ),
        ]))
        .child(form_row([
            label(crate::i18n::site_label_logon(), true, cx),
            dropdown(
                "logon",
                sm::logon_options(view.protocol),
                view.logon,
                true,
                SiteChoice::Logon,
                on,
            ),
        ]))
        .child(form_row([
            label(crate::i18n::site_label_user(), view.user_enabled, cx),
            field(inputs, SiteField::User, "sm-field-user", view.user_enabled),
        ]))
        .child(form_row([
            label(
                crate::i18n::site_label_password(),
                view.password_enabled,
                cx,
            ),
            field(
                inputs,
                SiteField::Password,
                "sm-field-password",
                view.password_enabled,
            ),
        ]))
        .child(form_row([
            label(crate::i18n::site_label_key_path(), view.key_enabled, cx),
            field(
                inputs,
                SiteField::KeyPath,
                "sm-field-key-path",
                view.key_enabled,
            ),
            div()
                .debug_selector(|| "sm-browse".into())
                .child(
                    Button::new("sm-browse")
                        .outline()
                        .small()
                        .label(crate::i18n::site_key_browse())
                        .disabled(!view.key_enabled)
                        .on_click(move |_, window, cx| browse(window, cx)),
                )
                .into_any_element(),
        ]))
        .child(form_row([
            label(
                crate::i18n::site_label_key_passphrase(),
                view.key_enabled,
                cx,
            ),
            field(
                inputs,
                SiteField::KeyPassphrase,
                "sm-field-key-passphrase",
                view.key_enabled,
            ),
        ]))
        .into_any_element()
}

fn transfer(view: &SiteManagerView, on: &OnSiteManager, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let modes =
        sm::transfer_options()
            .into_iter()
            .enumerate()
            .map(|(index, (mode, text, hint))| {
                let run = emit(on, SiteManagerEvent::Choice(SiteChoice::TransferMode(mode)));
                div()
                    .debug_selector(move || format!("sm-mode-{index}"))
                    .child(
                        Radio::new(ElementId::Name(format!("sm-mode-{index}").into()))
                            .label(text)
                            .tooltip(hint)
                            .checked(view.transfer_mode == mode)
                            .on_click(move |_, window, cx| run(window, cx)),
                    )
            });
    let limit_on = view.limit_on;
    let toggle = emit(on, SiteManagerEvent::Choice(SiteChoice::LimitOn(!limit_on)));
    let step = |key: &'static str, icon: IconName, value: u8| {
        let run = emit(on, SiteManagerEvent::Choice(SiteChoice::Limit(value)));
        div().debug_selector(move || key.into()).child(
            Button::new(key)
                .outline()
                .xsmall()
                .icon(icon)
                .disabled(!limit_on)
                .on_click(move |_, window, cx| run(window, cx)),
        )
    };
    let min = *CONNECTION_LIMIT_RANGE.start();
    let max = *CONNECTION_LIMIT_RANGE.end();
    div()
        .debug_selector(|| "sm-transfer".into())
        .flex()
        .flex_col()
        .gap(px(sm::TRANSFER_GAP))
        .child(div().child(crate::i18n::site_label_transfer_mode()))
        .child(div().flex().gap(px(sm::RADIO_GAP)).children(modes))
        .child(
            div().debug_selector(|| "sm-limit-on".into()).child(
                Checkbox::new("sm-limit-on")
                    .label(crate::i18n::site_label_limit())
                    .checked(limit_on)
                    .on_click(move |_, window, cx| toggle(window, cx)),
            ),
        )
        .child(
            div()
                .pl(px(sm::SPINNER_INDENT))
                .flex()
                .items_center()
                .gap_2()
                .text_color(if limit_on {
                    theme.foreground
                } else {
                    theme.muted_foreground
                })
                .child(crate::i18n::site_label_limit_value())
                .child(step(
                    "sm-limit-dec",
                    IconName::Minus,
                    view.limit.saturating_sub(1).max(min),
                ))
                .child(
                    div()
                        .debug_selector(|| "sm-limit".into())
                        .w(px(24.0))
                        .flex()
                        .justify_center()
                        .child(view.limit.to_string()),
                )
                .child(step(
                    "sm-limit-inc",
                    IconName::Plus,
                    view.limit.saturating_add(1).min(max),
                )),
        )
        .when(view.transfer_hint, |body| {
            body.child(
                div()
                    .debug_selector(|| "sm-transfer-hint".into())
                    .text_color(theme.warning)
                    .child(crate::i18n::site_transfer_mode_notice()),
            )
        })
        .into_any_element()
}

fn charset(
    view: &SiteManagerView,
    inputs: &SiteInputs,
    on: &OnSiteManager,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let radios = sm::charset_options()
        .into_iter()
        .enumerate()
        .map(|(index, text)| {
            let custom = index == 1;
            let run = emit(
                on,
                SiteManagerEvent::Choice(SiteChoice::CharsetCustom(custom)),
            );
            div()
                .debug_selector(move || format!("sm-charset-{index}"))
                .child(
                    Radio::new(ElementId::Name(format!("sm-charset-{index}").into()))
                        .label(text)
                        .checked(view.charset_custom == custom)
                        .on_click(move |_, window, cx| run(window, cx)),
                )
        });
    div()
        .debug_selector(|| "sm-charset".into())
        .flex()
        .flex_col()
        .gap(px(sm::CHARSET_GAP))
        .child(div().child(crate::i18n::site_charset_heading()))
        .child(div().child(crate::i18n::site_charset_label()))
        .children(radios)
        .child(
            div()
                .pl(px(sm::ENCODING_INDENT))
                .flex()
                .items_center()
                .gap_2()
                .text_color(if view.charset_custom {
                    theme.foreground
                } else {
                    theme.muted_foreground
                })
                .child(crate::i18n::site_label_encoding())
                .child(div().w(px(sm::ENCODING_WIDTH)).flex().child(field(
                    inputs,
                    SiteField::Encoding,
                    "sm-field-encoding",
                    view.charset_custom,
                ))),
        )
        .when(view.charset_unknown, |body| {
            body.child(
                div()
                    .debug_selector(|| "sm-charset-unknown".into())
                    .text_color(theme.warning)
                    .child(crate::i18n::site_charset_unknown_hint()),
            )
        })
        .child(
            div()
                .text_color(theme.muted_foreground)
                .child(crate::i18n::site_charset_warning()),
        )
        .into_any_element()
}

fn sub_dialog(
    dialog: &SiteSubDialog,
    inputs: &SiteInputs,
    on: &OnSiteManager,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let on = on.clone();
    match dialog {
        SiteSubDialog::Delete { name } => {
            let buttons = [
                ButtonSpec::strong(crate::i18n::delete()),
                ButtonSpec::plain(crate::i18n::cancel()),
            ];
            let body = div()
                .flex()
                .flex_col()
                .gap_1()
                .text_sm()
                .child(crate::i18n::dynamic::site_delete_confirm(name))
                .child(crate::i18n::site_delete_detail())
                .into_any_element();
            modal(
                Dialog {
                    id: "site-manager-delete",
                    title: crate::i18n::site_delete_title().into(),
                    width: sm::DELETE_CONFIRM_WIDTH,
                    buttons: &buttons,
                },
                body,
                Rc::new(move |event, window, cx| {
                    let confirm = event == DialogEvent::Button(0);
                    on(
                        SiteViewEvent::App(SiteManagerEvent::Delete(confirm)),
                        window,
                        cx,
                    )
                }),
                cx,
            )
        }
        SiteSubDialog::ImportAsk { error } => {
            let buttons = [
                ButtonSpec::strong(crate::i18n::site_import_open()),
                ButtonSpec::plain(crate::i18n::cancel()),
            ];
            let body = div()
                .flex()
                .flex_col()
                .gap_2()
                .text_sm()
                .child(crate::i18n::site_import_passphrase_hint())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(crate::i18n::site_import_passphrase())
                        .child(field(
                            inputs,
                            SiteField::ImportPass,
                            "site-import-pass-input",
                            true,
                        )),
                )
                .children(error.clone().map(|text| {
                    div()
                        .debug_selector(|| "site-import-pass-error".into())
                        .text_color(theme.danger)
                        .child(text)
                }))
                .into_any_element();
            modal(
                Dialog {
                    id: "site-import-pass",
                    title: crate::i18n::site_import_title().into(),
                    width: SUB_DIALOG_WIDTH,
                    buttons: &buttons,
                },
                body,
                Rc::new(move |event, window, cx| {
                    let open = event == DialogEvent::Button(0);
                    on(
                        SiteViewEvent::App(SiteManagerEvent::ImportPass(open)),
                        window,
                        cx,
                    )
                }),
                cx,
            )
        }
        SiteSubDialog::ImportConflict { names } => {
            let buttons = [
                ButtonSpec::strong(crate::i18n::site_conflict_overwrite()),
                ButtonSpec::plain(crate::i18n::site_conflict_skip()),
                ButtonSpec::plain(crate::i18n::cancel()),
            ];
            let lines = names
                .iter()
                .take(CONFLICT_PREVIEW)
                .map(|name| div().truncate().child(name.clone()))
                .chain((names.len() > CONFLICT_PREVIEW).then(|| div().child("\u{2026}")));
            let body = div()
                .flex()
                .flex_col()
                .gap_1()
                .text_sm()
                .child(crate::i18n::dynamic::site_conflict_count(names.len()))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .text_color(theme.muted_foreground)
                        .children(lines),
                )
                .child(
                    div()
                        .text_color(theme.danger)
                        .child(crate::i18n::site_conflict_detail()),
                )
                .into_any_element();
            modal(
                Dialog {
                    id: "site-import-conflict",
                    title: crate::i18n::site_conflict_title().into(),
                    width: SUB_DIALOG_WIDTH,
                    buttons: &buttons,
                },
                body,
                Rc::new(move |event, window, cx| {
                    let overwrite = match event {
                        DialogEvent::Button(0) => Some(true),
                        DialogEvent::Button(1) => Some(false),
                        DialogEvent::Button(_) | DialogEvent::Dismiss => None,
                    };
                    on(
                        SiteViewEvent::App(SiteManagerEvent::ImportConflict(overwrite)),
                        window,
                        cx,
                    )
                }),
                cx,
            )
        }
    }
}

pub(crate) fn site_manager(
    view: &SiteManagerView,
    inputs: &SiteInputs,
    insert: Option<usize>,
    on: OnSiteManager,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let buttons = [
        ButtonSpec::strong(crate::i18n::site_connect()),
        ButtonSpec::plain(crate::i18n::site_ok()),
        ButtonSpec::plain(crate::i18n::cancel()),
    ];
    let page = match view.tab {
        ManagerTab::General => general(view, inputs, &on, cx),
        ManagerTab::Transfer => transfer(view, &on, cx),
        ManagerTab::Charset => charset(view, inputs, &on, cx),
    };
    let body = div()
        .h(px(BODY_HEIGHT))
        .flex()
        .flex_col()
        .text_sm()
        .child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .gap(px(sm::BODY_GAP))
                .child(left_column(view, inputs, insert, &on, cx))
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .child(tabs(view, &on, cx))
                        .child(
                            div()
                                .pt(px(sm::FORM_PAD_TOP))
                                .px(px(sm::FORM_PAD_X))
                                .child(page),
                        ),
                ),
        )
        .child(
            div()
                .debug_selector(|| "sm-error".into())
                .h(px(sm::ERROR_ROW_HEIGHT))
                .flex()
                .items_center()
                .text_color(theme.danger)
                .children(view.error.clone()),
        )
        .into_any_element();
    let shell_on = on.clone();
    let main = modal(
        Dialog {
            id: "site-manager",
            title: crate::i18n::site_title().into(),
            width: sm::DIALOG_WIDTH,
            buttons: &buttons,
        },
        body,
        Rc::new(move |event, window, cx| {
            let event = match event {
                DialogEvent::Button(index) => SiteManagerEvent::Button(index),
                DialogEvent::Dismiss => SiteManagerEvent::Dismiss,
            };
            shell_on(SiteViewEvent::App(event), window, cx)
        }),
        cx,
    );
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .child(main)
        .children(
            view.dialog
                .as_ref()
                .map(|dialog| sub_dialog(dialog, inputs, &on, cx)),
        )
        .into_any_element()
}
