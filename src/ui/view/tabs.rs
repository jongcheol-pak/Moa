use crate::ui::tabs::TabAction;
use gpui::{
    AnyElement, App, ElementId, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::{ActiveTheme, IconName, Sizable};
use std::rc::Rc;

pub type OnTab = Rc<dyn Fn(TabAction, &mut Window, &mut App)>;

pub const STRIP_HEIGHT: f32 = 32.0;
const TAB_MAX_WIDTH: f32 = 200.0;
const TAB_PAD_LEFT: f32 = 12.0;
const TAB_PAD_RIGHT: f32 = 4.0;
const TAB_GAP: f32 = 4.0;
const TAB_ICON_PX: f32 = 12.0;
const TAB_CLOSE_PX: f32 = 20.0;
const TAB_MIN_WIDTH: f32 =
    TAB_PAD_LEFT + TAB_ICON_PX + TAB_GAP * 2.0 + TAB_CLOSE_PX + TAB_PAD_RIGHT + 1.0;

/// 탭 하나의 표시 자료
pub struct TabRow {
    pub title: SharedString,
    pub remote: bool,
}

/// 패널 하나의 탭 줄 (FR-3) — 고르기·닫기·새 탭. `panel` 은 요소 id 를 패널마다 가르는 데 쓴다
pub fn tab_strip(
    panel: u32,
    tabs: Vec<TabRow>,
    active: usize,
    on_tab: OnTab,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let items = tabs.into_iter().enumerate().map(|(index, tab)| {
        let switch = on_tab.clone();
        let close = on_tab.clone();
        let close_id = format!("tab-close-{index}");
        div()
            .id(ElementId::Name(format!("tab-{panel}-{index}").into()))
            .debug_selector(move || format!("tab-{index}"))
            .h_full()
            .max_w(px(TAB_MAX_WIDTH))
            .min_w(px(TAB_MIN_WIDTH))
            .pl(px(TAB_PAD_LEFT))
            .pr(px(TAB_PAD_RIGHT))
            .flex()
            .items_center()
            .gap(px(TAB_GAP))
            .border_r_1()
            .border_color(theme.border)
            .when(index == active, |tab| tab.bg(theme.tab_active))
            .when(index != active, |tab| {
                tab.text_color(theme.muted_foreground)
            })
            .on_click(move |_, window, cx| switch(TabAction::Switch(index), window, cx))
            .child(
                div()
                    .debug_selector(move || format!("tab-icon-{index}"))
                    .size(px(TAB_ICON_PX))
                    .flex_none()
                    .child(
                        gpui_component::Icon::new(if tab.remote {
                            IconName::Globe
                        } else {
                            IconName::Folder
                        })
                        .xsmall(),
                    ),
            )
            .child(
                div()
                    .debug_selector(move || format!("tab-title-{index}"))
                    .min_w_0()
                    .text_sm()
                    .truncate()
                    .child(tab.title),
            )
            .child(
                div()
                    .block_mouse_except_scroll()
                    .flex_none()
                    .debug_selector(move || close_id.clone())
                    .size(px(TAB_CLOSE_PX))
                    .child(
                        Button::new(ElementId::Name(format!("tab-close-{panel}-{index}").into()))
                            .ghost()
                            .xsmall()
                            .icon(IconName::Close)
                            .on_click(move |_, window, cx| {
                                close(TabAction::Close(index), window, cx)
                            }),
                    ),
            )
    });
    let new = on_tab.clone();
    div()
        .id(ElementId::Name(format!("tab-strip-{panel}").into()))
        .debug_selector(|| "tab-strip".into())
        .h(px(STRIP_HEIGHT))
        .w_full()
        .overflow_x_scroll()
        .flex()
        .items_center()
        .bg(theme.tab_bar)
        .border_b_1()
        .border_color(theme.border)
        .children(items)
        .child(
            div()
                .debug_selector(|| "tab-new".into())
                .flex_none()
                .px_1()
                .child(
                    Button::new(ElementId::Name(format!("tab-new-{panel}").into()))
                        .ghost()
                        .xsmall()
                        .icon(IconName::Plus)
                        .tooltip(crate::i18n::tabs_new())
                        .on_click(move |_, window, cx| new(TabAction::New, window, cx)),
                ),
        )
        .into_any_element()
}
