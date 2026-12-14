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
            .h_full()
            .max_w(px(TAB_MAX_WIDTH))
            .pl_3()
            .pr_1()
            .flex()
            .items_center()
            .gap_1()
            .border_r_1()
            .border_color(theme.border)
            .when(index == active, |tab| tab.bg(theme.tab_active))
            .when(index != active, |tab| {
                tab.text_color(theme.muted_foreground)
            })
            .on_click(move |_, window, cx| switch(TabAction::Switch(index), window, cx))
            .child(
                gpui_component::Icon::new(if tab.remote {
                    IconName::Globe
                } else {
                    IconName::Folder
                })
                .xsmall(),
            )
            .child(div().text_sm().truncate().child(tab.title))
            .child(
                div()
                    .occlude()
                    .debug_selector(move || close_id.clone())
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
        .h(px(STRIP_HEIGHT))
        .w_full()
        .flex()
        .items_center()
        .bg(theme.tab_bar)
        .border_b_1()
        .border_color(theme.border)
        .children(items)
        .child(
            div().px_1().child(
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
