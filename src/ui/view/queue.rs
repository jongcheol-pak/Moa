use crate::remote::connection::TransferDirection;
use crate::remote::types::SiteId;
use crate::ui::app::{DockEvent, QueueCell, QueueMenuRow, QueueRowView};
use crate::ui::queue_panel::{self as qp, QueueColumnKind, QueueTone, RowMenuItem, SiteTab};
use crate::ui::view::dock::OnDock;
use crate::ui::view::popup::{ColumnMenuRow, OnColumnPick, column_menu, menu_item};
use gpui::{
    AnyElement, App, ElementId, Hsla, InteractiveElement, IntoElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};
use gpui_component::menu::ContextMenuExt;
use gpui_component::{ActiveTheme, Icon, IconName, Sizable};
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum QueueHeaderEvent {
    Press { slot: usize, resize: bool, x: f32 },
    Release { slot: usize, x: f32 },
}

pub type OnQueueHeader = Rc<dyn Fn(QueueHeaderEvent, &mut Window, &mut App)>;
pub type QueueMenuSource = Rc<dyn Fn(usize, &App) -> Vec<QueueMenuRow>>;

pub fn tone_color(tone: QueueTone, cx: &App) -> Hsla {
    let theme = cx.theme();
    match tone {
        QueueTone::Plain => theme.foreground,
        QueueTone::Muted => theme.muted_foreground,
        QueueTone::Accent => theme.primary,
        QueueTone::Ok => theme.success,
        QueueTone::Error => theme.danger,
    }
}

fn site_key(site: Option<SiteId>) -> String {
    match site {
        Some(site) => format!("queue-site-{}", site.0),
        None => "queue-site-all".to_owned(),
    }
}

pub fn site_tab_row(
    selected: Option<SiteId>,
    tabs: Vec<SiteTab>,
    on: &OnDock,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let items = tabs.into_iter().map(|tab| {
        let key = site_key(tab.site);
        let active = selected == tab.site;
        let on = on.clone();
        let site = tab.site;
        let dot = tab.dot.map(|tone| {
            let mark = format!(
                "{key}-dot-{}",
                if tone == QueueTone::Error {
                    "failed"
                } else {
                    "ok"
                }
            );
            div()
                .debug_selector(move || mark)
                .size(px(qp::SITE_DOT))
                .rounded_full()
                .bg(tone_color(tone, cx))
        });
        div()
            .id(ElementId::Name(key.clone().into()))
            .debug_selector({
                let key = key.clone();
                move || key
            })
            .h_full()
            .px(px(qp::SITE_TAB_PAD_X))
            .flex()
            .items_center()
            .gap(px(qp::SITE_TAB_INNER_GAP))
            .border_b(px(qp::SITE_TAB_EDGE))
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
            .when(active, |tab| {
                let mark = format!("{key}-active");
                tab.child(div().debug_selector(move || mark))
            })
            .children(dot)
            .child(tab.label)
            .on_click(move |_, window, cx| on(DockEvent::Site(site), window, cx))
    });
    div()
        .debug_selector(|| "queue-sites".into())
        .h(px(qp::SITE_ROW_HEIGHT))
        .flex_none()
        .px(px(qp::SITE_ROW_PAD_X))
        .flex()
        .gap(px(qp::SITE_TAB_GAP))
        .text_sm()
        .border_b_1()
        .border_color(theme.border)
        .children(items)
        .into_any_element()
}

pub struct QueueHeader {
    pub kinds: Vec<QueueColumnKind>,
    pub widths: Vec<f32>,
    pub guide: Option<f32>,
    pub menu: Vec<(QueueColumnKind, bool)>,
}

pub fn header(
    head: QueueHeader,
    on: OnQueueHeader,
    on_column: OnColumnPick,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let menu_rows = Rc::new(head.menu);
    let cells = head
        .kinds
        .iter()
        .zip(&head.widths)
        .enumerate()
        .map(|(slot, (kind, width))| {
            let key = format!("queue-head-{}", kind.as_key());
            let (press, release, pick, rows) =
                (on.clone(), on.clone(), on_column.clone(), menu_rows.clone());
            div()
                .id(ElementId::Name(key.clone().into()))
                .debug_selector(move || key.clone())
                .w(px(*width))
                .h_full()
                .flex_none()
                .px(px(qp::CELL_PAD_X))
                .flex()
                .items_center()
                .truncate()
                .child(kind.header())
                .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                    let x = f32::from(event.position.x);
                    press(
                        QueueHeaderEvent::Press {
                            slot,
                            resize: false,
                            x,
                        },
                        window,
                        cx,
                    )
                })
                .on_mouse_up(MouseButton::Left, move |event, window, cx| {
                    let x = f32::from(event.position.x);
                    release(QueueHeaderEvent::Release { slot, x }, window, cx)
                })
                .context_menu(move |menu, _, _| {
                    let rows = rows
                        .iter()
                        .map(|(kind, checked)| ColumnMenuRow {
                            key: kind.as_key().to_owned(),
                            label: kind.header().into(),
                            checked: *checked,
                            enabled: !kind.is_fixed(),
                        })
                        .collect();
                    column_menu(menu, "queue-column", rows, pick.clone())
                })
        });
    let mut boundary = 0.0;
    let handles: Vec<AnyElement> = head
        .widths
        .iter()
        .take(head.widths.len().saturating_sub(1))
        .enumerate()
        .map(|(slot, width)| {
            boundary += width;
            let press = on.clone();
            let key = format!("queue-handle-{slot}");
            div()
                .id(ElementId::Name(key.clone().into()))
                .debug_selector(move || key.clone())
                .absolute()
                .top_0()
                .bottom_0()
                .left(px(boundary - qp::HANDLE_WIDTH / 2.0))
                .w(px(qp::HANDLE_WIDTH))
                .cursor_col_resize()
                .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                    cx.stop_propagation();
                    let x = f32::from(event.position.x);
                    press(
                        QueueHeaderEvent::Press {
                            slot,
                            resize: true,
                            x,
                        },
                        window,
                        cx,
                    )
                })
                .into_any_element()
        })
        .collect();
    div()
        .debug_selector(|| "queue-header".into())
        .h(px(qp::HEADER_HEIGHT))
        .flex_none()
        .relative()
        .flex()
        .text_xs()
        .text_color(theme.muted_foreground)
        .border_b_1()
        .border_color(theme.border)
        .children(cells)
        .children(handles)
        .when_some(head.guide, |row, x| {
            row.child(
                div()
                    .debug_selector(|| "queue-reorder-guide".into())
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(px(x - 1.0))
                    .w(px(2.0))
                    .bg(theme.ring),
            )
        })
        .into_any_element()
}

fn menu_key(item: RowMenuItem) -> &'static str {
    match item {
        RowMenuItem::Retry => "queue-menu-retry",
        RowMenuItem::RetryAll => "queue-menu-retryall",
        RowMenuItem::Cancel => "queue-menu-cancel",
        RowMenuItem::Remove => "queue-menu-remove",
        RowMenuItem::RemoveAll => "queue-menu-removeall",
    }
}

fn menu_label(item: RowMenuItem) -> &'static str {
    match item {
        RowMenuItem::Retry => crate::i18n::queue_retry(),
        RowMenuItem::RetryAll => crate::i18n::queue_retry_all(),
        RowMenuItem::Cancel => crate::i18n::queue_cancel(),
        RowMenuItem::Remove => crate::i18n::queue_remove(),
        RowMenuItem::RemoveAll => crate::i18n::queue_remove_all(),
    }
}

fn cell(kind: QueueColumnKind, value: QueueCell, width: f32, index: usize, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let key = format!("queue-cell-{index}-{}", kind.as_key());
    let frame = div()
        .debug_selector(move || key)
        .w(px(width))
        .h_full()
        .flex_none()
        .px(px(qp::CELL_PAD_X))
        .flex()
        .items_center()
        .overflow_hidden();
    match value {
        QueueCell::Text(text, tone) => frame
            .text_color(tone_color(tone, cx))
            .child(div().truncate().child(text))
            .into_any_element(),
        QueueCell::Direction(direction) => {
            let (glyph, color) = match direction {
                TransferDirection::Upload => (IconName::ArrowUp, theme.primary),
                TransferDirection::Download => (IconName::ArrowDown, theme.success),
            };
            frame
                .child(Icon::new(glyph).xsmall().text_color(color))
                .into_any_element()
        }
        QueueCell::Progress(ratio, tone) => frame
            .child(
                div()
                    .w(px(qp::BAR_WIDTH))
                    .h(px(qp::BAR_HEIGHT))
                    .rounded_full()
                    .bg(theme.muted)
                    .child(
                        div()
                            .h_full()
                            .rounded_full()
                            .w(px(qp::BAR_WIDTH * ratio.unwrap_or(0.0).clamp(0.0, 1.0)))
                            .bg(tone_color(tone, cx)),
                    ),
            )
            .into_any_element(),
    }
}

pub fn row(
    view: QueueRowView,
    widths: &[f32],
    on: &OnDock,
    menu: &QueueMenuSource,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let index = view.index;
    let key = format!("queue-row-{index}");
    let (click, secondary, menu_on, source) = (on.clone(), on.clone(), on.clone(), menu.clone());
    let cells = view
        .cells
        .into_iter()
        .zip(widths)
        .map(|((kind, value), width)| cell(kind, value, *width, index, cx));
    div()
        .id(ElementId::Name(key.clone().into()))
        .debug_selector(move || key.clone())
        .h(px(qp::ROW_HEIGHT))
        .w_full()
        .flex()
        .text_sm()
        .when(view.selected, |row| {
            row.bg(theme.list_active)
                .child(div().debug_selector(move || format!("queue-row-{index}-selected")))
        })
        .when(!view.selected && qp::stripe(index), |row| {
            row.bg(theme.list_even)
        })
        .when(!view.selected, |row| {
            row.hover(|row| row.bg(theme.list_hover))
        })
        .children(cells)
        .on_click(move |event, window, cx| {
            let modifiers = event.modifiers();
            click(
                DockEvent::Click {
                    index,
                    ctrl: modifiers.control,
                    shift: modifiers.shift,
                },
                window,
                cx,
            )
        })
        .on_mouse_down(MouseButton::Right, move |_, window, cx| {
            secondary(DockEvent::Secondary(index), window, cx)
        })
        .context_menu(move |mut menu, _, cx| {
            for entry in source(index, cx) {
                let (on, action) = (menu_on.clone(), entry.action.clone());
                menu = menu.item(menu_item(
                    menu_key(entry.item).to_owned(),
                    menu_label(entry.item),
                    "",
                    true,
                    move |_, window, cx| on(DockEvent::Queue(action.clone()), window, cx),
                ));
            }
            menu
        })
        .into_any_element()
}

pub fn empty(cx: &App) -> AnyElement {
    div()
        .debug_selector(|| "queue-empty".into())
        .pt(px(qp::EMPTY_HINT_TOP))
        .flex()
        .justify_center()
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .child(crate::i18n::queue_empty())
        .into_any_element()
}
