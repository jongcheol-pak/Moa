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

pub fn app_status_bar(
    status: crate::ui::app::AppStatus,
    on: crate::ui::view::dock::OnDock,
    cx: &App,
) -> AnyElement {
    use crate::remote::connection::TransferDirection;
    use crate::ui::status_bar::{self as sb, StatusTone};
    use gpui::{StatefulInteractiveElement, prelude::FluentBuilder, px};
    let theme = cx.theme();
    let caret = if status.dock_open {
        IconName::ChevronDown
    } else {
        IconName::ChevronUp
    };
    let mark = if status.dock_open {
        "status-caret-open"
    } else {
        "status-caret-closed"
    };
    let message = status.message;
    let notice = message.tone == StatusTone::Error;
    let color = match message.tone {
        StatusTone::Plain => theme.foreground,
        StatusTone::Muted => theme.muted_foreground,
        StatusTone::Error => theme.danger,
    };
    let arrow = message.direction.map(|direction| match direction {
        TransferDirection::Upload => IconName::ArrowUp,
        TransferDirection::Download => IconName::ArrowDown,
    });
    let ratio = status.progress.unwrap_or(0.0).clamp(0.0, 1.0);
    div()
        .debug_selector(|| "app-status".into())
        .h(px(sb::HEIGHT))
        .flex_none()
        .px(px(sb::PAD_X))
        .flex()
        .items_center()
        .gap(px(sb::GAP))
        .text_sm()
        .border_t_1()
        .border_color(theme.border)
        .bg(theme.secondary)
        .text_color(theme.muted_foreground)
        .child(
            div()
                .id("status-queue-toggle")
                .debug_selector(|| "status-queue-toggle".into())
                .flex()
                .items_center()
                .gap_1()
                .cursor_pointer()
                .text_color(theme.foreground)
                .child(
                    div()
                        .debug_selector(move || mark.into())
                        .child(gpui_component::Icon::new(caret).xsmall()),
                )
                .child(crate::i18n::status_queue())
                .on_click(move |_, window, cx| {
                    on(crate::ui::app::DockEvent::ToggleQueue, window, cx)
                }),
        )
        .when(!status.summary.is_empty(), |bar| {
            bar.child(
                div()
                    .debug_selector(|| "status-summary".into())
                    .flex_none()
                    .child(status.summary),
            )
        })
        .child(
            div()
                .debug_selector(|| "status-progress".into())
                .w(px(sb::BAR_WIDTH))
                .h(px(sb::BAR_HEIGHT))
                .flex_none()
                .rounded_full()
                .bg(theme.muted)
                .child(
                    div()
                        .h_full()
                        .rounded_full()
                        .w(px(sb::BAR_WIDTH * ratio))
                        .bg(theme.primary),
                ),
        )
        .child(
            div()
                .debug_selector(|| "status-message".into())
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap_1()
                .text_color(color)
                .when(notice, |line| {
                    line.child(div().debug_selector(|| "notice-line".into()))
                })
                .children(arrow.map(|glyph| gpui_component::Icon::new(glyph).xsmall()))
                .child(div().truncate().child(message.text)),
        )
        .when(status.failures > 0, |bar| {
            bar.child(
                div()
                    .debug_selector(|| "status-fail-pill".into())
                    .h(px(sb::PILL_HEIGHT))
                    .px(px(sb::PILL_PAD_X))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(6.0))
                    .border_1()
                    .border_color(theme.danger)
                    .rounded(theme.radius)
                    .text_color(theme.danger)
                    .child(div().size(px(sb::DOT)).rounded_full().bg(theme.danger))
                    .child(crate::i18n::dynamic::status_failed_count(status.failures)),
            )
        })
        .into_any_element()
}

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
                .relative()
                .child(
                    div()
                        .debug_selector(move || {
                            format!("view-mode-{panel}-icon-{}", current.as_key())
                        })
                        .absolute(),
                )
                .child(
                    Button::new(ElementId::Name(format!("view-mode-{panel}").into()))
                        .ghost()
                        .xsmall()
                        .icon(current.icon().lucide())
                        .tooltip(crate::i18n::menu_view())
                        .dropdown_menu(move |mut menu, _, _| {
                            for mode in ViewMode::ALL {
                                let pick = view.clone();
                                menu = menu.item(menu_row(
                                    format!("view-mode-item-{}", mode.as_key()),
                                    mode.label(),
                                    Some(mode.icon()),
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
