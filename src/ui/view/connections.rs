use crate::remote::sites::SiteStore;
use crate::remote::types::SiteId;
use crate::ui::sidebar::{
    CONNECT_HEADER_TOP as HEADER_TOP, DELETE_SITE_SHORTCUT, SITE_DOT as DOT,
    SITE_EDGE_WIDTH as EDGE_WIDTH, SITE_ROW_HEIGHT as ROW_HEIGHT, SidebarAction,
};
use crate::ui::view::popup::menu_item;
use crate::ui::view::sidebar::{ITEM_GAP, OnSidebar};
use gpui::{
    AnyElement, App, AppContext, ElementId, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, div, prelude::FluentBuilder, px,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::menu::{ContextMenuExt, DropdownMenu};
use gpui_component::{ActiveTheme, IconName, Sizable};

const HEADER_HEIGHT: f32 = 32.0;

#[derive(Clone)]
pub struct SiteDrag {
    pub site: SiteId,
    pub label: SharedString,
}

pub fn site_row_selector(site: SiteId) -> String {
    format!("site-row-{}", site.0)
}

pub fn connections(
    sites: &SiteStore,
    connected: &[SiteId],
    selected: Option<SiteId>,
    on: OnSidebar,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let records: Vec<(SiteId, SharedString, &'static str)> = sites
        .visible()
        .map(|record| {
            (
                record.id,
                record.name.clone().into(),
                record.protocol.label(),
            )
        })
        .collect();
    let refresh = on.clone();
    let menu_on = on.clone();
    let menu_sites = records.clone();
    let header = div()
        .mt(px(HEADER_TOP))
        .h(px(HEADER_HEIGHT))
        .px_3()
        .flex()
        .items_center()
        .justify_between()
        .text_sm()
        .text_color(theme.muted_foreground)
        .child(crate::i18n::connect())
        .child(
            div()
                .flex()
                .items_center()
                .child(
                    div().debug_selector(|| "sites-refresh".into()).child(
                        Button::new("sites-refresh")
                            .ghost()
                            .xsmall()
                            .icon(gpui_component::Icon::new(
                                crate::ui::icon::Icon::ArrowClockwise.lucide(),
                            ))
                            .tooltip(crate::i18n::sidebar_refresh_sites())
                            .on_click(move |_, window, cx| {
                                refresh(SidebarAction::RefreshSites, window, cx)
                            }),
                    ),
                )
                .child(
                    div().debug_selector(|| "sites-add".into()).child(
                        Button::new("sites-add")
                            .ghost()
                            .xsmall()
                            .icon(IconName::Plus)
                            .tooltip(crate::i18n::sidebar_connect_menu())
                            .dropdown_menu(move |mut menu, _, _| {
                                menu = menu.label(crate::i18n::sidebar_saved_sites());
                                for (site, name, protocol) in &menu_sites {
                                    let (site, on) = (*site, menu_on.clone());
                                    menu = menu.item(menu_item(
                                        format!("connect-menu-site-{}", site.0),
                                        name.clone(),
                                        protocol,
                                        true,
                                        move |_, window, cx| {
                                            on(SidebarAction::ConnectSite(site), window, cx)
                                        },
                                    ));
                                }
                                let on = menu_on.clone();
                                menu.separator().item(menu_item(
                                    "connect-menu-manager".into(),
                                    crate::i18n::sidebar_site_manager(),
                                    "",
                                    true,
                                    move |_, window, cx| {
                                        on(SidebarAction::OpenSiteManager, window, cx)
                                    },
                                ))
                            }),
                    ),
                ),
        );
    let empty = records.is_empty().then(|| {
        div()
            .debug_selector(|| "sites-empty".into())
            .h(px(ROW_HEIGHT))
            .px_3()
            .flex()
            .items_center()
            .text_sm()
            .text_color(theme.muted_foreground)
            .child(crate::i18n::sidebar_no_sites())
    });
    let rows = records.into_iter().map(|(site, name, protocol)| {
        let live = connected.contains(&site);
        let chosen = selected == Some(site);
        let (click, menu_on) = (on.clone(), on.clone());
        let drag = SiteDrag {
            site,
            label: name.clone(),
        };
        div()
            .id(ElementId::Name(site_row_selector(site).into()))
            .debug_selector(move || site_row_selector(site))
            .mx_2()
            .my(px(ITEM_GAP / 2.0))
            .px_2()
            .h(px(ROW_HEIGHT))
            .relative()
            .flex()
            .items_center()
            .gap_2()
            .rounded(theme.radius)
            .when(chosen, |row| {
                row.bg(theme.sidebar_accent).child(
                    div()
                        .absolute()
                        .left_0()
                        .top(theme.radius)
                        .bottom(theme.radius)
                        .w(px(EDGE_WIDTH))
                        .bg(theme.ring),
                )
            })
            .hover(|row| row.bg(theme.sidebar_accent))
            .child(
                div()
                    .when(live, |dot| {
                        let mark = format!("{}-live", site_row_selector(site));
                        dot.debug_selector(move || mark)
                    })
                    .size(px(DOT))
                    .flex_none()
                    .rounded_full()
                    .bg(if live {
                        theme.success
                    } else {
                        theme.muted_foreground
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_sm()
                    .truncate()
                    .child(name.clone()),
            )
            .child(
                div()
                    .flex_none()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(protocol),
            )
            .on_click(move |event, window, cx| {
                if event.click_count() >= 2 {
                    click(SidebarAction::ConnectSite(site), window, cx);
                } else {
                    click(SidebarAction::SelectSite(site), window, cx);
                }
            })
            .on_drag(drag, |drag, offset, _, cx| {
                cx.new(|_| {
                    crate::ui::view::file_list::DragPreview::label(drag.label.clone(), offset)
                })
            })
            .context_menu(move |menu, _, _| {
                let (connect, remove) = (menu_on.clone(), menu_on.clone());
                menu.label(name.clone())
                    .separator()
                    .item(menu_item(
                        "site-menu-connect".into(),
                        crate::i18n::connect(),
                        "",
                        true,
                        move |_, window, cx| connect(SidebarAction::ConnectSite(site), window, cx),
                    ))
                    .item(menu_item(
                        "site-menu-delete".into(),
                        crate::i18n::delete(),
                        DELETE_SITE_SHORTCUT,
                        true,
                        move |_, window, cx| remove(SidebarAction::RemoveSite(site), window, cx),
                    ))
            })
    });
    div()
        .flex()
        .flex_col()
        .child(header)
        .children(empty)
        .children(rows)
        .into_any_element()
}
