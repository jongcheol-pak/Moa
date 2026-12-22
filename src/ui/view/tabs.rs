use crate::remote::types::SiteId;
use crate::ui::menu::{Command, CompareMenu, PanelMenuState, SplitTo};
use crate::ui::tabs::TabAction;
use crate::ui::view::connections::SiteDrag;
use crate::ui::view::file_list::RowDrag;
use crate::ui::view::popup::{menu_item, menu_row};
use gpui::{
    AnyElement, App, ElementId, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::menu::{DropdownMenu, PopupMenu};
use gpui_component::{ActiveTheme, IconName, Sizable};
use std::rc::Rc;

pub type OnTab = Rc<dyn Fn(TabAction, &mut Window, &mut App)>;
pub type OnCommand = Rc<dyn Fn(Command, &mut Window, &mut App)>;
pub type OnTabDrop = Rc<dyn Fn(usize, &RowDrag, &mut Window, &mut App)>;
pub type OnTabInsert = Rc<dyn Fn(TabInsert, &mut Window, &mut App)>;
pub type OnTabMove = Rc<dyn Fn(&TabDrag, &mut Window, &mut App)>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabInsert {
    Slot(usize),
    InStrip(usize),
    Left,
}

#[derive(Clone)]
pub struct TabDrag {
    pub panel: u32,
    pub index: usize,
    pub label: SharedString,
    pub mark: crate::ui::tabs::TabMark,
    pub remote: bool,
}

pub struct TabHandlers {
    pub on_tab: OnTab,
    pub on_command: OnCommand,
    pub on_drop: OnTabDrop,
    pub on_insert: OnTabInsert,
    pub on_move: OnTabMove,
    pub insert_at: Option<usize>,
}

fn compare_rows(
    mut menu: PopupMenu,
    compare: &CompareMenu,
    on: &OnCommand,
    window: &mut Window,
    cx: &mut gpui::Context<PopupMenu>,
) -> PopupMenu {
    let label = crate::i18n::menu_compare();
    match compare {
        CompareMenu::Pick(candidates) => {
            let candidates = candidates.clone();
            let on = on.clone();
            menu = menu.submenu(label, window, cx, move |mut sub, _, _| {
                for (panel, name) in &candidates {
                    let on = on.clone();
                    let panel = *panel;
                    sub = sub.item(menu_item(
                        format!("panel-menu-compare-{}", panel.0),
                        name.clone(),
                        "",
                        true,
                        move |_, window, cx| on(Command::CompareWith(panel), window, cx),
                    ));
                }
                sub
            });
        }
        CompareMenu::On => {
            let off = on.clone();
            menu = menu.item(menu_row(
                "panel-menu-item-compare".to_owned(),
                label,
                None,
                true,
                move |_, window, cx| off(Command::CompareOff, window, cx),
            ));
            let pick = on.clone();
            menu = menu.item(menu_item(
                "panel-menu-item-compare-only".to_owned(),
                crate::i18n::menu_compare_select_only(),
                "",
                true,
                move |_, window, cx| pick(Command::SelectCompareOnly, window, cx),
            ));
        }
        CompareMenu::With(_) | CompareMenu::Unavailable => {
            let command = compare.direct_command();
            let on = on.clone();
            menu = menu.item(menu_item(
                "panel-menu-item-compare".to_owned(),
                label,
                "",
                command.is_some(),
                move |_, window, cx| {
                    if let Some(command) = command {
                        on(command, window, cx)
                    }
                },
            ));
        }
    }
    menu
}

fn panel_menu(
    mut menu: PopupMenu,
    state: &PanelMenuState,
    on: &OnCommand,
    window: &mut Window,
    cx: &mut gpui::Context<PopupMenu>,
) -> PopupMenu {
    let item = |menu: PopupMenu,
                key: &str,
                label: &'static str,
                shortcut: &'static str,
                enabled: bool,
                command: Command| {
        let on = on.clone();
        menu.item(menu_item(
            format!("panel-menu-item-{key}"),
            label,
            shortcut,
            enabled,
            move |_, window, cx| on(command, window, cx),
        ))
    };
    for (key, label, shortcut, to) in [
        (
            "split-right",
            crate::i18n::menu_split_right(),
            "Ctrl+Alt+→",
            SplitTo::Right,
        ),
        (
            "split-left",
            crate::i18n::menu_split_left(),
            "Ctrl+Alt+←",
            SplitTo::Left,
        ),
        (
            "split-up",
            crate::i18n::menu_split_up(),
            "Ctrl+Alt+↑",
            SplitTo::Up,
        ),
        (
            "split-down",
            crate::i18n::menu_split_down(),
            "Ctrl+Alt+↓",
            SplitTo::Down,
        ),
    ] {
        menu = item(menu, key, label, shortcut, true, Command::Split(to));
    }
    menu = menu.separator();
    menu = item(
        menu,
        "refresh",
        crate::i18n::menu_refresh(),
        "F5",
        true,
        Command::Refresh,
    );
    menu = compare_rows(menu, &state.compare, on, window, cx);
    menu = menu.separator();
    menu = item(
        menu,
        "new-file",
        crate::i18n::menu_new_file(),
        "",
        state.can_write,
        Command::NewFile,
    );
    menu = item(
        menu,
        "new-folder",
        crate::i18n::menu_new_folder(),
        "Ctrl+Shift+N",
        state.can_write,
        Command::NewFolder,
    );
    menu = menu.separator();
    item(
        menu,
        "close",
        crate::i18n::close(),
        "Ctrl+Shift+W",
        state.can_close_panel,
        Command::ClosePanel,
    )
}

#[derive(Clone)]
pub struct NewTabSite {
    pub site: SiteId,
    pub name: SharedString,
    pub protocol: &'static str,
}

fn new_tab_menu(mut menu: PopupMenu, sites: &[NewTabSite], on: &OnTab) -> PopupMenu {
    let new = on.clone();
    menu = menu.item(menu_item(
        "new-tab-menu-new".into(),
        crate::i18n::tabs_new(),
        "Ctrl+T",
        true,
        move |_, window, cx| new(TabAction::New, window, cx),
    ));
    if !sites.is_empty() {
        menu = menu.separator();
    }
    for row in sites {
        let (site, on) = (row.site, on.clone());
        menu = menu.item(menu_item(
            format!("new-tab-menu-site-{}", site.0),
            row.name.clone(),
            row.protocol,
            true,
            move |_, window, cx| on(TabAction::OpenSite(site), window, cx),
        ));
    }
    menu
}

pub const STRIP_HEIGHT: f32 = 32.0;
const TAB_MAX_WIDTH: f32 = 280.0;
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
    pub badge: Option<(SharedString, crate::ui::remote_states::BadgeTone)>,
    pub mark: crate::ui::tabs::TabMark,
    pub dim: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MarkSymbol {
    Down,
    Up,
    Globe,
    Folder,
}

fn mark_symbol(mark: crate::ui::tabs::TabMark, remote: bool) -> MarkSymbol {
    use crate::ui::tabs::TabMark;
    match mark {
        TabMark::Download => MarkSymbol::Down,
        TabMark::Upload => MarkSymbol::Up,
        TabMark::Plain if remote => MarkSymbol::Globe,
        TabMark::Plain => MarkSymbol::Folder,
    }
}

fn mark_tooltip(mark: crate::ui::tabs::TabMark) -> Option<&'static str> {
    use crate::ui::tabs::TabMark;
    match mark {
        TabMark::Download => Some(crate::i18n::tabs_mark_download()),
        TabMark::Upload => Some(crate::i18n::tabs_mark_upload()),
        TabMark::Plain => None,
    }
}

pub fn mark_icon(mark: crate::ui::tabs::TabMark, remote: bool) -> gpui_component::Icon {
    match mark_symbol(mark, remote) {
        MarkSymbol::Down => gpui_component::Icon::new(crate::ui::icon::Icon::ArrowDown.lucide()),
        MarkSymbol::Up => gpui_component::Icon::new(crate::ui::icon::Icon::ArrowUp.lucide()),
        MarkSymbol::Globe => gpui_component::Icon::new(IconName::Globe),
        MarkSymbol::Folder => gpui_component::Icon::new(IconName::Folder),
    }
}

/// 패널 하나의 탭 줄 (FR-3) — 고르기·닫기·새 탭. `panel` 은 요소 id 를 패널마다 가르는 데 쓴다
pub fn tab_strip(
    panel: u32,
    tabs: Vec<TabRow>,
    active: usize,
    menu_state: PanelMenuState,
    handlers: TabHandlers,
    sites: Vec<NewTabSite>,
    cx: &App,
) -> AnyElement {
    let TabHandlers {
        on_tab,
        on_command,
        on_drop,
        on_insert,
        on_move,
        insert_at,
    } = handlers;
    let theme = cx.theme();
    let count = tabs.len();
    let guide = move |slot: usize| {
        div()
            .debug_selector(move || format!("tab-insert-{panel}-{slot}"))
            .absolute()
            .top_0()
            .h_full()
            .w(px(crate::ui::widgets::INSERT_LINE_HEIGHT))
            .bg(theme.ring)
    };
    let items = tabs.into_iter().enumerate().map(|(index, tab)| {
        let hover = on_insert.clone();
        let land = on_move.clone();
        let switch = on_tab.clone();
        let site_drop = on_tab.clone();
        let dropped = on_drop.clone();
        let close = on_tab.clone();
        let close_id = format!("tab-close-{index}");
        let tip = tab.title.clone();
        let drag = TabDrag {
            panel,
            index,
            label: tab.title.clone(),
            mark: tab.mark,
            remote: tab.remote,
        };
        div()
            .id(ElementId::Name(format!("tab-{panel}-{index}").into()))
            .debug_selector(move || format!("tab-{panel}-{index}"))
            .relative()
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
            .tooltip(move |window, cx| {
                let tip = tip.clone();
                gpui_component::tooltip::Tooltip::element(move |_, _| {
                    div()
                        .debug_selector(move || format!("tab-tip-{panel}-{index}"))
                        .child(tip.clone())
                })
                .build(window, cx)
            })
            .on_drag(drag, |drag, offset, _, cx| {
                gpui::AppContext::new(cx, |_| {
                    crate::ui::view::file_list::DragPreview::label(drag.label.clone(), offset)
                        .with_icon(mark_icon(drag.mark, drag.remote))
                })
            })
            .on_drag_move(move |event: &gpui::DragMoveEvent<TabDrag>, window, cx| {
                let at = event.event.position;
                if event.bounds.contains(&at) {
                    let after = at.x > event.bounds.center().x;
                    hover(TabInsert::Slot(index + usize::from(after)), window, cx);
                }
            })
            .when(insert_at == Some(index), |tab| {
                tab.child(guide(index).left_0())
            })
            .when(index + 1 == count && insert_at == Some(count), |tab| {
                tab.child(guide(count).right_0())
            })
            .drag_over::<RowDrag>(|tab, _, _, cx| tab.bg(cx.theme().accent))
            .on_drop(move |drag: &RowDrag, window, cx| dropped(index, drag, window, cx))
            .drag_over::<SiteDrag>(|tab, _, _, cx| tab.bg(cx.theme().accent))
            .on_drop(move |drag: &SiteDrag, window, cx| {
                site_drop(TabAction::OpenSite(drag.site), window, cx)
            })
            .child(
                div()
                    .debug_selector(move || format!("tab-icon-{index}"))
                    .size(px(TAB_ICON_PX))
                    .flex_none()
                    .when(tab.dim, |icon| icon.opacity(0.4))
                    .when(tab.mark != crate::ui::tabs::TabMark::Plain, |icon| {
                        let mark = format!("tab-mark-{index}-{:?}", tab.mark).to_lowercase();
                        icon.child(div().debug_selector(move || mark))
                    })
                    .id(("tab-icon", index))
                    .when_some(mark_tooltip(tab.mark), |icon, tip| {
                        icon.tooltip(move |window, cx| {
                            gpui_component::tooltip::Tooltip::new(tip).build(window, cx)
                        })
                    })
                    .child(
                        mark_icon(tab.mark, tab.remote)
                            .xsmall()
                            .text_color(match tab.mark {
                                crate::ui::tabs::TabMark::Download => theme.success,
                                crate::ui::tabs::TabMark::Upload => theme.info,
                                crate::ui::tabs::TabMark::Plain => theme.foreground,
                            }),
                    ),
            )
            .children(tab.badge.map(|(label, tone)| {
                let color = crate::ui::view::remote::badge_color(tone, cx);
                div()
                    .debug_selector(move || format!("tab-badge-{index}"))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_1()
                    .rounded_sm()
                    .border_1()
                    .border_color(color)
                    .text_xs()
                    .text_color(color)
                    .child(div().size(px(5.0)).rounded_full().bg(color))
                    .child(label)
            }))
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
                    .on_drop(move |drag: &TabDrag, window, cx| land(drag, window, cx))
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
    let items: Vec<_> = items.collect();
    let new = on_tab.clone();
    let strip = div()
        .id(ElementId::Name(format!("tab-strip-{panel}").into()))
        .debug_selector(|| "tab-strip".into())
        .flex_1()
        .min_w_0()
        .h_full()
        .overflow_x_scroll()
        .flex()
        .items_center()
        .on_drag_move(move |event: &gpui::DragMoveEvent<TabDrag>, window, cx| {
            let signal = if event.bounds.contains(&event.event.position) {
                TabInsert::InStrip(count)
            } else {
                TabInsert::Left
            };
            on_insert(signal, window, cx)
        })
        .on_drop(move |drag: &TabDrag, window, cx| on_move(drag, window, cx))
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
                        .tooltip(crate::i18n::tabs_new_menu())
                        .dropdown_menu(move |menu, _, _| new_tab_menu(menu, &sites, &new)),
                ),
        );
    div()
        .h(px(STRIP_HEIGHT))
        .w_full()
        .flex()
        .items_center()
        .bg(theme.tab_bar)
        .border_b_1()
        .border_color(theme.border)
        .child(strip)
        .child(
            div()
                .debug_selector(move || format!("panel-menu-{panel}"))
                .flex_none()
                .px_1()
                .child(
                    Button::new(ElementId::Name(format!("panel-menu-{panel}").into()))
                        .ghost()
                        .xsmall()
                        .icon(IconName::Ellipsis)
                        .tooltip(crate::i18n::tabs_menu())
                        .dropdown_menu(move |menu, window, cx| {
                            panel_menu(menu, &menu_state, &on_command, window, cx)
                        }),
                ),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tabs::TabMark;

    #[test]
    fn 두_방향_아이콘은_서로_다르다() {
        let down = mark_symbol(TabMark::Download, false);
        let up = mark_symbol(TabMark::Upload, true);
        assert_ne!(down, up);
        for plain in [
            mark_symbol(TabMark::Plain, false),
            mark_symbol(TabMark::Plain, true),
        ] {
            assert_ne!(down, plain);
            assert_ne!(up, plain);
        }
    }
}
