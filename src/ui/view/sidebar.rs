use crate::app::workspace::WorkspaceList;
use crate::ui::sidebar::SidebarAction;
use crate::ui::view::popup::menu_item;
use gpui::{
    AnyElement, App, AppContext, ElementId, Entity, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::input::{Input, InputState};
use gpui_component::menu::ContextMenuExt;
use gpui_component::{ActiveTheme, IconName, Sizable};
use std::rc::Rc;

pub type OnSidebar = Rc<dyn Fn(SidebarAction, &mut Window, &mut App)>;
pub type OnRename = Rc<dyn Fn(usize, &mut Window, &mut App)>;
pub type OnReorder = Rc<dyn Fn(ReorderEvent, &mut Window, &mut App)>;
pub type OnFocusTab = Rc<dyn Fn(usize, usize, usize, &mut Window, &mut App)>;

pub struct SidebarHandlers {
    pub on_action: OnSidebar,
    pub on_rename: OnRename,
    pub on_reorder: OnReorder,
    pub on_focus_tab: OnFocusTab,
}

#[derive(Clone)]
pub struct WsDrag {
    pub from: usize,
    pub label: SharedString,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReorderEvent {
    Hover(usize),
    Drop(usize),
}

const HEADER_HEIGHT: f32 = 32.0;
const ITEM_HEIGHT: f32 = 44.0;
pub const ITEM_GAP: f32 = 4.0;

fn selector(index: usize) -> String {
    format!("workspace-{index}")
}

/// 워크스페이스 목록 (FR-16·FR-20) — 머리글 `+`, 항목(이름·경로 2줄), 고르기·두 번 눌러 이름 바꾸기
pub fn sidebar(
    list: &WorkspaceList,
    width: f32,
    editing: Option<(usize, Entity<InputState>)>,
    insert_at: Option<usize>,
    handlers: SidebarHandlers,
    connections: AnyElement,
    cx: &App,
) -> AnyElement {
    let SidebarHandlers {
        on_action,
        on_rename,
        on_reorder,
        on_focus_tab,
    } = handlers;
    let count = list.items().len();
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
        let (menu_rename, menu_remove) = (on_rename.clone(), on_action.clone());
        let (hover, drop) = (on_reorder.clone(), on_reorder.clone());
        let line = match insert_at {
            Some(slot) if slot == index => Some(true),
            Some(slot) if slot == count && index + 1 == count => Some(false),
            _ => None,
        };
        let drag = WsDrag {
            from: index,
            label: item.name.clone().into(),
        };
        let fold = on_action.clone();
        let collapsed = item.collapsed;
        let lines = (!collapsed).then(|| {
            item.tab_lines
                .iter()
                .enumerate()
                .map(|(n, line)| {
                    let focus = on_focus_tab.clone();
                    let (panel, tab) = (line.panel, line.tab);
                    let text: SharedString = line.text.clone().into();
                    let tip = text.clone();
                    div()
                        .id(ElementId::Name(format!("workspace-{index}-tab-{n}").into()))
                        .debug_selector(move || format!("workspace-{index}-tab-{n}"))
                        .ml_6()
                        .text_xs()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis_middle()
                        .when(!tip.is_empty(), |line| {
                            line.child(
                                div().debug_selector(move || {
                                    format!("workspace-{index}-tab-{n}-tip")
                                }),
                            )
                            .tooltip(move |window, cx| {
                                gpui_component::tooltip::Tooltip::new(tip.clone()).build(window, cx)
                            })
                        })
                        .text_color(theme.muted_foreground)
                        .hover(|line| line.text_color(theme.foreground))
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            focus(index, panel, tab, window, cx);
                        })
                        .child(text)
                })
                .collect::<Vec<_>>()
        });
        let fold_button = div()
            .debug_selector(move || format!("workspace-{index}-fold"))
            .when(collapsed, |slot| {
                slot.child(div().debug_selector(move || format!("workspace-{index}-folded")))
            })
            .child(
                Button::new(ElementId::Name(format!("workspace-{index}-fold").into()))
                    .ghost()
                    .xsmall()
                    .icon(if collapsed {
                        IconName::ChevronRight
                    } else {
                        IconName::ChevronDown
                    })
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        fold(SidebarAction::ToggleFold(index), window, cx);
                    }),
            );
        let card = div()
            .id(ElementId::Name(selector(index).into()))
            .debug_selector(move || selector(index))
            .px_2()
            .py_1()
            .min_h(px(ITEM_HEIGHT))
            .flex()
            .flex_col()
            .justify_center()
            .rounded(theme.radius)
            .when(index == active, |row| row.bg(theme.sidebar_accent))
            .hover(|row| row.bg(theme.sidebar_accent))
            .on_drag(drag, |drag, offset, _, cx| {
                cx.new(|_| {
                    crate::ui::view::file_list::DragPreview::label(drag.label.clone(), offset)
                })
            })
            .on_click(move |event, window, cx| {
                if event.click_count() >= 2 {
                    rename(index, window, cx);
                } else {
                    select(SidebarAction::Select(index), window, cx);
                }
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .debug_selector(move || format!("workspace-{index}-icon"))
                            .flex_none()
                            .child(gpui_component::Icon::new(IconName::Folder).xsmall()),
                    )
                    .map(|head| match editing_this {
                        Some(input) => {
                            head.child(div().flex_1().child(Input::new(&input).xsmall()))
                        }
                        None => head.child(
                            div()
                                .debug_selector(move || format!("workspace-{index}-name"))
                                .flex_1()
                                .min_w_0()
                                .text_sm()
                                .truncate()
                                .child(item.name.clone()),
                        ),
                    })
                    .child(fold_button),
            )
            .children(lines.into_iter().flatten())
            .context_menu(move |menu, _, _| {
                let (rename, remove) = (menu_rename.clone(), menu_remove.clone());
                menu.item(menu_item(
                    "workspace-menu-rename".into(),
                    crate::i18n::rename(),
                    "",
                    true,
                    move |_, window, cx| rename(index, window, cx),
                ))
                .item(menu_item(
                    "workspace-menu-delete".into(),
                    crate::i18n::delete(),
                    "",
                    count > 1,
                    move |_, window, cx| remove(SidebarAction::Remove(index), window, cx),
                ))
            });
        div()
            .mx_2()
            .py(px(ITEM_GAP / 2.0))
            .relative()
            .on_drag_move(move |event: &gpui::DragMoveEvent<WsDrag>, window, cx| {
                let bounds = event.bounds;
                if !bounds.contains(&event.event.position) {
                    return;
                }
                let span = [(f32::from(bounds.top()), f32::from(bounds.bottom()))];
                let y = f32::from(event.event.position.y);
                let slot = index + crate::ui::widgets::insert_index_at(y, &span);
                hover(ReorderEvent::Hover(slot), window, cx);
            })
            .on_drop(move |drag: &WsDrag, window, cx| {
                drop(ReorderEvent::Drop(drag.from), window, cx)
            })
            .child(card)
            .when_some(line, |row, top| {
                let edge = px(-crate::ui::widgets::INSERT_LINE_HEIGHT / 2.0);
                row.child(
                    div()
                        .debug_selector(|| "workspace-insert-line".into())
                        .absolute()
                        .left_0()
                        .right_0()
                        .h(px(crate::ui::widgets::INSERT_LINE_HEIGHT))
                        .when(top, |line| line.top(edge))
                        .when(!top, |line| line.bottom(edge))
                        .bg(theme.ring),
                )
            })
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
        .child(connections)
        .into_any_element()
}
