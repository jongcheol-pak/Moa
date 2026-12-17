use crate::remote::queue::QueueFilter;
use crate::ui::app::{DockEvent, DockStrip};
use crate::ui::dock::{
    DockAction, DockPanel, ICON_SIZE, STRIP_HEIGHT, STRIP_PAD_RIGHT, TAB_DIVIDER_GAP,
    TAB_DIVIDER_INSET, TAB_PAD_X,
};
use gpui::{
    AnyElement, App, ElementId, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::{ActiveTheme, IconName, Sizable};
use std::rc::Rc;

pub type OnDock = Rc<dyn Fn(DockEvent, &mut Window, &mut App)>;

fn tab(
    key: &'static str,
    text: String,
    active: bool,
    event: DockEvent,
    on: &OnDock,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let on = on.clone();
    div()
        .id(key)
        .debug_selector(move || key.into())
        .h_full()
        .px(px(TAB_PAD_X))
        .flex()
        .items_center()
        .when(active, |tab| tab.bg(theme.tab_active))
        .text_color(if active {
            theme.foreground
        } else {
            theme.muted_foreground
        })
        .hover(|tab| tab.text_color(theme.foreground))
        .when(active, |tab| {
            tab.child(div().debug_selector(move || format!("{key}-active")))
        })
        .child(text)
        .on_click(move |_, window, cx| on(event.clone(), window, cx))
        .into_any_element()
}

fn icon(
    key: &'static str,
    glyph: impl Into<gpui_component::Icon>,
    tip: &'static str,
    event: DockEvent,
    on: &OnDock,
) -> AnyElement {
    let on = on.clone();
    div()
        .debug_selector(move || key.into())
        .size(px(ICON_SIZE))
        .flex()
        .items_center()
        .justify_center()
        .child(
            Button::new(key)
                .ghost()
                .xsmall()
                .icon(glyph)
                .tooltip(tip)
                .on_click(move |_, window, cx| on(event.clone(), window, cx)),
        )
        .into_any_element()
}

pub fn dock_strip(strip: &DockStrip, on: &OnDock, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let log = strip.panel == Some(DockPanel::Log);
    let filters = [
        (
            "dock-tab-queue",
            crate::i18n::dock_queue(),
            QueueFilter::All,
        ),
        (
            "dock-tab-done",
            crate::i18n::dock_success(),
            QueueFilter::Done,
        ),
        (
            "dock-tab-error",
            crate::i18n::dock_failed(),
            QueueFilter::Error,
        ),
    ]
    .into_iter()
    .zip(strip.counts)
    .map(|((key, label, filter), count)| {
        tab(
            key,
            format!("{label} ({count})"),
            !log && strip.filter == filter,
            DockEvent::Filter(filter),
            on,
            cx,
        )
    });
    let icons: Vec<AnyElement> = if log {
        vec![icon(
            "dock-copy-log",
            IconName::Copy,
            crate::i18n::dock_copy_log(),
            DockEvent::Action(DockAction::CopyLog),
            on,
        )]
    } else {
        let (glyph, tip) = if strip.paused {
            (IconName::Play, crate::i18n::dock_resume())
        } else {
            (IconName::Pause, crate::i18n::dock_pause())
        };
        vec![
            icon(
                "dock-pause",
                glyph,
                tip,
                DockEvent::Action(DockAction::TogglePause),
                on,
            ),
            icon(
                "dock-clear",
                gpui_component::Icon::new(crate::ui::icon::Icon::Trash.lucide()),
                crate::i18n::dock_clear_done(),
                DockEvent::Action(DockAction::ClearDone),
                on,
            ),
        ]
    };
    div()
        .debug_selector(|| "dock-strip".into())
        .h(px(STRIP_HEIGHT))
        .flex_none()
        .flex()
        .items_center()
        .text_sm()
        .bg(theme.tab_bar)
        .border_b_1()
        .border_color(theme.border)
        .children(filters)
        .child(
            div()
                .w(px(1.0))
                .h(px(STRIP_HEIGHT - TAB_DIVIDER_INSET * 2.0))
                .mx(px((TAB_DIVIDER_GAP - 1.0) / 2.0))
                .bg(theme.border),
        )
        .child(tab(
            "dock-tab-log",
            crate::i18n::dock_log().to_owned(),
            log,
            DockEvent::Log,
            on,
            cx,
        ))
        .child(div().flex_1())
        .children(icons)
        .child(icon(
            "dock-collapse",
            IconName::ChevronDown,
            crate::i18n::dock_collapse(),
            DockEvent::Collapse,
            on,
        ))
        .child(div().w(px(STRIP_PAD_RIGHT)))
        .into_any_element()
}

pub fn dock(height: f32, strip: AnyElement, body: AnyElement, cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .id(ElementId::Name("dock".into()))
        .debug_selector(|| "dock".into())
        .h(px(height))
        .flex_none()
        .flex()
        .flex_col()
        .border_t_1()
        .border_color(theme.border)
        .bg(theme.background)
        .child(strip)
        .child(div().flex_1().min_h_0().flex().flex_col().child(body))
        .into_any_element()
}
