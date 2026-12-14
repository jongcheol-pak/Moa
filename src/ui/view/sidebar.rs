use crate::app::workspace::WorkspaceList;
use crate::ui::sidebar::SidebarAction;
use gpui::{
    AnyElement, App, ElementId, Entity, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::input::{Input, InputState};
use gpui_component::{ActiveTheme, IconName, Sizable};
use std::rc::Rc;

pub type OnSidebar = Rc<dyn Fn(SidebarAction, &mut Window, &mut App)>;
pub type OnRename = Rc<dyn Fn(usize, &mut Window, &mut App)>;

const HEADER_HEIGHT: f32 = 32.0;
const ITEM_HEIGHT: f32 = 44.0;
const SUBTITLE_CHARS: usize = 34;

fn selector(index: usize) -> String {
    format!("workspace-{index}")
}

/// 워크스페이스 목록 (FR-16·FR-20) — 머리글 `+`, 항목(이름·경로 2줄), 고르기·두 번 눌러 이름 바꾸기
pub fn sidebar(
    list: &WorkspaceList,
    width: f32,
    editing: Option<(usize, Entity<InputState>)>,
    on_action: OnSidebar,
    on_rename: OnRename,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let add = on_action.clone();
    let header = div()
        .h(px(HEADER_HEIGHT))
        .px_3()
        .flex()
        .items_center()
        .justify_between()
        .text_sm()
        .text_color(theme.muted_foreground)
        .child(crate::i18n::sidebar_workspaces())
        .child(
            div().debug_selector(|| "sidebar-add".into()).child(
                Button::new("sidebar-add")
                    .ghost()
                    .xsmall()
                    .icon(IconName::Plus)
                    .tooltip(crate::i18n::sidebar_new_workspace())
                    .on_click(move |_, window, cx| add(SidebarAction::Add, window, cx)),
            ),
        );
    let active = list.active_index();
    let rows = list.items().iter().enumerate().map(|(index, item)| {
        let editing_this = editing
            .as_ref()
            .filter(|(at, _)| *at == index)
            .map(|(_, input)| input.clone());
        let select = on_action.clone();
        let rename = on_rename.clone();
        let subtitle: SharedString =
            crate::app::workspace::elide_path(std::path::Path::new(&item.subtitle), SUBTITLE_CHARS)
                .into();
        div()
            .id(ElementId::Name(selector(index).into()))
            .debug_selector(move || selector(index))
            .mx_2()
            .px_2()
            .h(px(ITEM_HEIGHT))
            .flex()
            .flex_col()
            .justify_center()
            .rounded(theme.radius)
            .when(index == active, |row| row.bg(theme.sidebar_accent))
            .hover(|row| row.bg(theme.sidebar_accent))
            .on_click(move |event, window, cx| {
                if event.click_count() >= 2 {
                    rename(index, window, cx);
                } else {
                    select(SidebarAction::Select(index), window, cx);
                }
            })
            .map(|row| match editing_this {
                Some(input) => row.child(Input::new(&input).xsmall()),
                None => row.child(div().text_sm().truncate().child(item.name.clone())),
            })
            .child(
                div()
                    .text_xs()
                    .truncate()
                    .text_color(theme.muted_foreground)
                    .child(subtitle),
            )
    });
    div()
        .w(px(width))
        .h_full()
        .flex()
        .flex_col()
        .bg(theme.sidebar)
        .border_r_1()
        .border_color(theme.sidebar_border)
        .child(header)
        .children(rows)
        .into_any_element()
}
