use crate::ui::panel::RemoteAction;
use crate::ui::remote_states::{
    BadgeTone, RemoteScreen, SKELETON_BAR_HEIGHT, SKELETON_BARS, SKELETON_GAP, SKELETON_TOP,
};
use gpui::{
    AnyElement, App, Hsla, InteractiveElement, IntoElement, ParentElement, Styled, Window, div,
    prelude::FluentBuilder, px, relative,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::{ActiveTheme, Sizable};
use std::rc::Rc;

pub type OnRemote = Rc<dyn Fn(RemoteAction, &mut Window, &mut App)>;

pub fn badge_color(tone: BadgeTone, cx: &App) -> Hsla {
    let theme = cx.theme();
    match tone {
        BadgeTone::Live => theme.success,
        BadgeTone::Busy => theme.warning,
        BadgeTone::Idle => theme.muted_foreground,
    }
}

fn action_button(
    id: &'static str,
    label: &'static str,
    primary: bool,
    action: RemoteAction,
    on: &OnRemote,
) -> impl IntoElement {
    let on = on.clone();
    div().debug_selector(move || id.into()).child(
        Button::new(id)
            .label(label)
            .small()
            .when(primary, |button| button.primary())
            .when(!primary, |button| button.ghost())
            .on_click(move |_, window, cx| on(action, window, cx)),
    )
}

fn skeleton(cx: &App) -> impl IntoElement {
    let fill = cx.theme().muted;
    div()
        .debug_selector(|| "remote-skeleton".into())
        .w_full()
        .pt(px(SKELETON_TOP))
        .px_3()
        .flex()
        .flex_col()
        .gap(px(SKELETON_GAP))
        .children((0..SKELETON_BARS).map(move |index| {
            let width = 1.0 - (index % 3) as f32 * 0.15;
            div()
                .h(px(SKELETON_BAR_HEIGHT))
                .w(relative(width))
                .rounded_sm()
                .bg(fill)
        }))
}

pub fn remote_body(screen: &RemoteScreen, on: OnRemote, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let centered = || {
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_2()
            .text_sm()
    };
    match screen {
        RemoteScreen::Hint => centered()
            .debug_selector(|| "remote-hint".into())
            .text_color(theme.muted_foreground)
            .child(format!(
                "{}{}{}",
                crate::i18n::remote_hint_head(),
                crate::ui::remote_states::EMPTY_HINT_SCHEME,
                crate::i18n::remote_hint_tail()
            ))
            .child(crate::i18n::remote_hint_drag())
            .into_any_element(),
        RemoteScreen::Reconnect => centered()
            .child(action_button(
                "remote-reconnect",
                crate::i18n::remote_reconnect(),
                true,
                RemoteAction::Reconnect,
                &on,
            ))
            .into_any_element(),
        RemoteScreen::Connecting => div()
            .flex_1()
            .flex()
            .flex_col()
            .child(div().flex().justify_end().p_2().child(action_button(
                "remote-cancel",
                crate::i18n::cancel(),
                false,
                RemoteAction::CancelConnect,
                &on,
            )))
            .child(skeleton(cx))
            .into_any_element(),
        RemoteScreen::Loading => div().flex_1().child(skeleton(cx)).into_any_element(),
        RemoteScreen::Failed { detail, .. } => centered()
            .debug_selector(|| "remote-failed".into())
            .child(div().text_color(theme.danger).text_lg().child("!"))
            .child(div().child(crate::i18n::remote_fail_title()))
            .child(
                div()
                    .max_w(px(420.0))
                    .text_center()
                    .text_color(theme.muted_foreground)
                    .child(detail.clone()),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(action_button(
                        "remote-retry",
                        crate::i18n::remote_fail_retry(),
                        true,
                        RemoteAction::Retry,
                        &on,
                    ))
                    .child(action_button(
                        "remote-settings",
                        crate::i18n::remote_fail_settings(),
                        false,
                        RemoteAction::OpenSettings,
                        &on,
                    )),
            )
            .child(action_button(
                "remote-view-log",
                crate::i18n::remote_fail_view_log(),
                false,
                RemoteAction::ViewLog,
                &on,
            ))
            .into_any_element(),
        RemoteScreen::List => div().flex_1().into_any_element(),
    }
}
