use crate::ui::address_bar::{ADDRESS_MIN_WIDTH, FILTER_WIDTH};
use crate::ui::panel::AddressView;
use gpui::{
    AnyElement, App, ElementId, Entity, InteractiveElement, IntoElement, ParentElement, Styled,
    Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::input::{Input, InputState};
use gpui_component::{ActiveTheme, Disableable, IconName, Sizable};
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddressEvent {
    Back,
    Forward,
    Up,
}

pub type OnAddress = Rc<dyn Fn(AddressEvent, &mut Window, &mut App)>;

/// 주소 줄 (FR-6) — 뒤로·앞으로·위로와 경로 입력칸. Enter 는 입력칸 구독이 받는다
pub fn address_bar(
    panel: u32,
    view: &AddressView,
    inputs: (&Entity<InputState>, &Entity<InputState>),
    on: OnAddress,
    cx: &App,
) -> AnyElement {
    let (input, filter) = inputs;
    let theme = cx.theme();
    let button = |name: &str, icon: IconName, enabled: bool, event: AddressEvent| {
        let on = on.clone();
        Button::new(ElementId::Name(format!("{name}-{panel}").into()))
            .ghost()
            .xsmall()
            .icon(icon)
            .disabled(!enabled)
            .on_click(move |_, window, cx| on(event, window, cx))
    };
    div()
        .h_8()
        .px_1()
        .flex()
        .items_center()
        .gap_1()
        .border_b_1()
        .border_color(theme.border)
        .child(button(
            "back",
            IconName::ArrowLeft,
            view.can_back,
            AddressEvent::Back,
        ))
        .child(button(
            "forward",
            IconName::ArrowRight,
            view.can_forward,
            AddressEvent::Forward,
        ))
        .child(button(
            "up",
            IconName::ArrowUp,
            view.can_up,
            AddressEvent::Up,
        ))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .flex()
                .items_center()
                .gap_1()
                .child(
                    div()
                        .debug_selector(move || format!("address-input-{panel}"))
                        .flex_1()
                        .min_w(px(ADDRESS_MIN_WIDTH))
                        .child(Input::new(input).small()),
                )
                .child(
                    div()
                        .debug_selector(move || format!("filter-input-{panel}"))
                        .flex_shrink(1.0)
                        .min_w_0()
                        .w(px(FILTER_WIDTH))
                        .child(Input::new(filter).small()),
                ),
        )
        .into_any_element()
}
