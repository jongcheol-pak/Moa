use super::{MoaWindow, REMOVE_DIALOG_WIDTH};
use crate::app::layout::PanelId;
use crate::panel::tabs::TabSource;
use crate::remote::hostkey::HostKeyCheck;
use crate::remote::types::RemotePath;
use crate::ui::dialog::{ButtonSpec, Dialog, DialogEvent, modal};
use crate::ui::remote_states::{BadgeTone, RemoteScreen};
use crate::ui::view::sidebar::OnSidebar;
use crate::ui::view::tabs::NewTabSite;
use crate::ui::view::tree::{TreeEvent, TreeMenu, TreeRow, TreeRowKind};
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, SharedString, Styled, div,
};
use gpui_component::ActiveTheme;
use std::rc::Rc;

const HOSTKEY_DIALOG_WIDTH: f32 = 460.0;

impl MoaWindow {
    pub(super) fn connections(&self, on: OnSidebar, cx: &Context<Self>) -> AnyElement {
        crate::ui::view::connections::connections(
            self.app.sites(),
            &self.app.connected_sites(),
            self.app.selected_site(),
            on,
            cx,
        )
    }

    pub(super) fn new_tab_sites(&self) -> Vec<NewTabSite> {
        self.app
            .sites()
            .visible()
            .map(|record| NewTabSite {
                site: record.id,
                name: record.name.clone().into(),
                protocol: record.protocol.label(),
            })
            .collect()
    }

    pub(super) fn tab_badge(&self, source: &TabSource) -> Option<(SharedString, BadgeTone)> {
        let TabSource::Remote { site, phase, .. } = source else {
            return None;
        };
        let protocol = self.app.site_protocol(*site)?;
        Some((
            crate::ui::remote_states::badge_label(phase, protocol).into(),
            crate::ui::remote_states::badge_tone(phase),
        ))
    }

    pub(super) fn remote_tree_rows(&mut self, id: PanelId) -> Vec<TreeRow> {
        let lines = self.app.remote_tree_lines(id).unwrap_or_default();
        let himl = self.app.icons_mut().himl();
        let folder = self.app.icons_mut().dir_icon();
        lines
            .into_iter()
            .map(|line| TreeRow {
                icon: self.icon_images.get(himl, folder),
                path: std::path::PathBuf::from(line.path.as_str()),
                label: line.label.into(),
                depth: line.depth,
                expandable: line.expandable,
                expanded: line.expanded,
                chosen: line.chosen,
                kind: TreeRowKind::Remote,
                menu: TreeMenu::None,
                reorder: None,
            })
            .collect()
    }

    pub(super) fn on_remote_tree(&mut self, id: PanelId, event: &TreeEvent) -> bool {
        if !self
            .app
            .view_mut()
            .panel(id)
            .is_some_and(|panel| panel.is_remote())
        {
            return false;
        }
        match event {
            TreeEvent::Toggle(path) => self
                .app
                .toggle_remote_tree(id, &RemotePath::new(&path.to_string_lossy())),
            TreeEvent::Choose(path) => self
                .app
                .choose_remote_tree(id, RemotePath::new(&path.to_string_lossy())),
            TreeEvent::Favorite(_) | TreeEvent::InsertHover(_) | TreeEvent::Reorder(_) => {}
        }
        true
    }

    pub(super) fn remote_column_menu(
        &mut self,
        id: PanelId,
        cx: &Context<Self>,
    ) -> Option<crate::ui::view::file_list::ColumnMenu> {
        use crate::ui::list_details::MENU_COLUMNS;
        let panel = self.app.view_mut().panel(id)?;
        if !panel.is_remote() {
            return None;
        }
        let flags = panel.list().column_flags();
        let entity = cx.entity().downgrade();
        Some(Rc::new(move |menu, _, _| {
            let rows = MENU_COLUMNS
                .iter()
                .map(|kind| crate::ui::view::popup::ColumnMenuRow {
                    key: format!("{kind:?}").to_lowercase(),
                    label: kind.label().into(),
                    checked: flags.shows(*kind),
                    enabled: !kind.is_fixed(),
                })
                .collect();
            let entity = entity.clone();
            crate::ui::view::popup::column_menu(
                menu,
                "column-menu-item",
                rows,
                Rc::new(move |index, _, cx| {
                    let Some(kind) = MENU_COLUMNS.get(index).copied() else {
                        return;
                    };
                    let _ = entity.update(cx, |this, cx| {
                        if let Some(panel) = this.app.view_mut().panel_mut(id) {
                            panel.list_mut().toggle_column(kind);
                        }
                        cx.notify();
                    });
                }),
            )
        }))
    }

    pub(super) fn remote_body(
        &self,
        id: PanelId,
        screen: &RemoteScreen,
        cx: &Context<Self>,
    ) -> AnyElement {
        let entity = cx.entity().downgrade();
        let on: crate::ui::view::remote::OnRemote = Rc::new(move |action, _, cx| {
            let _ = entity.update(cx, |this, cx| {
                this.app.apply_remote_action(id, action);
                cx.notify();
            });
        });
        crate::ui::view::remote::remote_body(screen, on, cx)
    }

    fn hostkey_dialog(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (host, check) = self.app.hostkey_question()?;
        let (title, fingerprint, warning) = match &check {
            HostKeyCheck::Match => return None,
            HostKeyCheck::Unknown { fingerprint } => (
                crate::i18n::remote_hostkey_first(),
                fingerprint.clone(),
                None,
            ),
            HostKeyCheck::Changed { old, new } => (
                crate::i18n::remote_hostkey_changed(),
                new.clone(),
                Some(crate::i18n::dynamic::hostkey_changed_detail(old.as_str())),
            ),
        };
        let entity = cx.entity().downgrade();
        let buttons = [
            ButtonSpec::strong(crate::i18n::remote_hostkey_accept()),
            ButtonSpec::plain(crate::i18n::cancel()),
        ];
        let theme = cx.theme();
        let body = div()
            .flex()
            .flex_col()
            .gap_2()
            .text_sm()
            .child(div().text_color(theme.muted_foreground).child(host))
            .child(
                div()
                    .debug_selector(|| "hostkey-fingerprint".into())
                    .font_family("Consolas")
                    .text_color(theme.success)
                    .child(fingerprint),
            )
            .children(warning.map(|text| div().text_color(theme.danger).child(text)))
            .into_any_element();
        Some(modal(
            Dialog {
                id: "hostkey",
                title: title.into(),
                width: HOSTKEY_DIALOG_WIDTH,
                buttons: &buttons,
            },
            body,
            Rc::new(move |event, _, cx| {
                let _ = entity.update(cx, |this, cx| {
                    this.app.answer_hostkey(event == DialogEvent::Button(0));
                    cx.notify();
                });
            }),
            cx,
        ))
    }

    pub(super) fn remote_dialogs(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if let Some(dialog) = self.hostkey_dialog(cx) {
            return Some(dialog);
        }
        let (name, running) = self.app.site_remove_prompt()?;
        let entity = cx.entity().downgrade();
        let buttons = [
            ButtonSpec::strong(crate::i18n::delete()),
            ButtonSpec::plain(crate::i18n::cancel()),
        ];
        let body = div()
            .flex()
            .flex_col()
            .gap_1()
            .text_sm()
            .child(crate::i18n::dynamic::sidebar_site_remove_confirm(
                &name, running,
            ))
            .child(crate::i18n::sidebar_site_remove_detail())
            .into_any_element();
        Some(modal(
            Dialog {
                id: "site-delete",
                title: crate::i18n::sidebar_site_remove_title().into(),
                width: REMOVE_DIALOG_WIDTH,
                buttons: &buttons,
            },
            body,
            Rc::new(move |event, _, cx| {
                let _ = entity.update(cx, |this, cx| {
                    let area = this.area();
                    this.app
                        .answer_site_remove(event == DialogEvent::Button(0), area);
                    cx.notify();
                });
            }),
            cx,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{click, leak, open, wait_until};
    use super::*;
    use crate::remote::types::SiteId;
    use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext};

    fn add_site(view: &Entity<MoaWindow>, cx: &mut VisualTestContext, name: &str) -> SiteId {
        let site = view.update(cx, |this, cx| {
            this.app.use_fake_remote();
            let site = this.app.sites_mut().add(name);
            if let Some(record) = this.app.sites_mut().get_mut(site) {
                record.host = "fake.invalid".to_owned();
            }
            cx.notify();
            site
        });
        cx.run_until_parked();
        site
    }

    fn double_click(cx: &mut VisualTestContext, selector: &'static str) {
        let at = cx
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("{selector} 가 그려지지 않았다"))
            .center();
        for click_count in [1, 2] {
            cx.simulate_event(gpui::MouseDownEvent {
                button: MouseButton::Left,
                position: at,
                modifiers: Modifiers::none(),
                click_count,
                first_mouse: false,
            });
            cx.simulate_event(gpui::MouseUpEvent {
                button: MouseButton::Left,
                position: at,
                modifiers: Modifiers::none(),
                click_count,
            });
        }
        cx.run_until_parked();
    }

    fn right_click(cx: &mut VisualTestContext, selector: &'static str) {
        let at = cx
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("{selector} 가 그려지지 않았다"))
            .center();
        cx.simulate_event(gpui::MouseDownEvent {
            button: MouseButton::Right,
            position: at,
            modifiers: Modifiers::none(),
            click_count: 1,
            first_mouse: false,
        });
        cx.simulate_event(gpui::MouseUpEvent {
            button: MouseButton::Right,
            position: at,
            modifiers: Modifiers::none(),
            click_count: 1,
        });
        cx.run_until_parked();
    }

    fn connected_to(view: &Entity<MoaWindow>, cx: &mut VisualTestContext, site: SiteId) -> bool {
        wait_until(view, cx, |this| {
            let view = this.app.view_mut();
            let active = view.active();
            view.panel(active).is_some_and(|panel| {
                panel.active_site() == Some(site) && panel.is_remote_connected()
            })
        }) && view.read_with(cx, |this, _| {
            this.app
                .fake_server()
                .is_some_and(|server| server.calls().iter().any(|call| call == "login"))
        })
    }

    #[gpui::test]
    fn 사이트를_두_번_누르면_가짜_서버에_연결된_원격_탭이_열린다(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = open(cx);
        let site = add_site(&view, cx, "배포 서버");
        double_click(cx, leak(format!("site-row-{}", site.0)));
        assert!(
            connected_to(&view, cx, site),
            "사이트 줄을 두 번 눌러도 가짜 서버에 연결된 원격 탭이 서지 않았다"
        );
    }

    #[gpui::test]
    fn 더하기_메뉴의_사이트_줄로_연결한다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let site = add_site(&view, cx, "배포 서버");
        click(cx, "sites-add");
        click(cx, leak(format!("connect-menu-site-{}", site.0)));
        assert!(connected_to(&view, cx, site));
    }

    #[gpui::test]
    fn 사이트_우클릭_연결로_연결한다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let site = add_site(&view, cx, "배포 서버");
        right_click(cx, leak(format!("site-row-{}", site.0)));
        click(cx, "site-menu-connect");
        assert!(connected_to(&view, cx, site));
    }

    #[gpui::test]
    fn 새_탭_메뉴의_사이트_줄로_연결한다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let site = add_site(&view, cx, "배포 서버");
        click(cx, "tab-new");
        click(cx, leak(format!("new-tab-menu-site-{}", site.0)));
        assert!(connected_to(&view, cx, site));
        let tabs = view.update(cx, |this, _| {
            let view = this.app.view_mut();
            let active = view.active();
            view.panel(active).map_or(0, |panel| panel.tabs().len())
        });
        assert_eq!(tabs, 2, "새 탭 메뉴는 그 패널에 탭을 하나 더해야 한다");
    }

    #[gpui::test]
    fn 사이트_삭제는_확인한_뒤에만_목록에서_사라진다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let site = add_site(&view, cx, "배포 서버");
        let row = leak(format!("site-row-{}", site.0));
        view.update(cx, |this, _| this.app.queue_pending_for_test(site));
        right_click(cx, row);
        click(cx, "site-menu-delete");
        assert!(
            cx.debug_bounds("site-delete").is_some(),
            "도는 전송이 있는데 확인 없이 지웠다"
        );
        assert!(cx.debug_bounds(row).is_some());
        click(cx, "site-delete-button-1");
        assert!(cx.debug_bounds(row).is_some(), "취소했는데 사라졌다");
        right_click(cx, row);
        click(cx, "site-menu-delete");
        click(cx, "site-delete-button-0");
        assert!(cx.debug_bounds(row).is_none(), "확인했는데 남았다");
        assert!(
            view.read_with(cx, |this, _| this.app.sites().get(site).is_some()),
            "사이드바에서 지운 사이트는 사이트 관리자에는 남아야 한다"
        );
    }

    #[gpui::test]
    fn 연결_섹션은_사이트를_이름과_프로토콜로_보인다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let site = add_site(&view, cx, "배포 서버");
        assert!(
            cx.debug_bounds(leak(format!("site-row-{}", site.0)))
                .is_some()
        );
        let label = view.read_with(cx, |this, _| {
            this.app
                .sites()
                .get(site)
                .map(|record| record.protocol.label())
        });
        assert_eq!(label, Some("ftp"));
        assert!(cx.debug_bounds("sites-empty").is_none());
    }

    #[gpui::test]
    fn 사이트가_없으면_헤더만_남는다(cx: &mut TestAppContext) {
        let (_view, cx) = open(cx);
        assert!(cx.debug_bounds("sites-add").is_some(), "연결 머리글이 없다");
        assert!(cx.debug_bounds("sites-empty").is_some());
    }

    #[gpui::test]
    fn 숨긴_사이트는_사이드바에서만_사라진다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let site = add_site(&view, cx, "배포 서버");
        view.update(cx, |this, cx| {
            this.app.sites_mut().hide(site);
            cx.notify();
        });
        cx.run_until_parked();
        assert!(
            cx.debug_bounds(leak(format!("site-row-{}", site.0)))
                .is_none()
        );
        assert!(view.read_with(cx, |this, _| this.app.sites().get(site).is_some()));
    }

    #[gpui::test]
    fn 사이트가_있으면_메뉴가_그_사이트를_싣는다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let site = add_site(&view, cx, "배포 서버");
        click(cx, "tab-new");
        assert!(cx.debug_bounds("new-tab-menu-new").is_some());
        assert!(
            cx.debug_bounds(leak(format!("new-tab-menu-site-{}", site.0)))
                .is_some()
        );
    }

    fn connect(view: &Entity<MoaWindow>, cx: &mut VisualTestContext) -> SiteId {
        let site = add_site(view, cx, "배포 서버");
        double_click(cx, leak(format!("site-row-{}", site.0)));
        assert!(connected_to(view, cx, site), "가짜 서버에 붙지 못했다");
        site
    }

    fn server(
        view: &Entity<MoaWindow>,
        cx: &mut VisualTestContext,
    ) -> std::sync::Arc<crate::remote::testing::FakeServer> {
        view.read_with(cx, |this, _| this.app.fake_server())
            .expect("가짜 서버가 꽂혀 있지 않다")
    }

    fn active_panel(view: &Entity<MoaWindow>, cx: &mut VisualTestContext) -> PanelId {
        view.update(cx, |this, _| this.app.view_mut().active())
    }

    fn badge_index(view: &Entity<MoaWindow>, cx: &mut VisualTestContext) -> usize {
        view.update(cx, |this, _| {
            let view = this.app.view_mut();
            let active = view.active();
            view.panel(active).map_or(0, |panel| panel.active_tab())
        })
    }

    #[gpui::test]
    fn 연결_중에는_스켈레톤과_취소가_보이고_연결되면_목록이_선다(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = open(cx);
        let site = add_site(&view, cx, "배포 서버");
        server(&view, cx).set_delay(std::time::Duration::from_millis(400));
        double_click(cx, leak(format!("site-row-{}", site.0)));
        assert!(
            cx.debug_bounds("remote-skeleton").is_some(),
            "스켈레톤이 없다"
        );
        assert!(cx.debug_bounds("remote-cancel").is_some(), "취소가 없다");
        assert!(connected_to(&view, cx, site));
        server(&view, cx).set_delay(std::time::Duration::ZERO);
        assert!(wait_until(&view, cx, |this| {
            let view = this.app.view_mut();
            let active = view.active();
            view.panel(active)
                .is_some_and(|panel| panel.list().len() >= 5)
        }));
        assert!(cx.debug_bounds("remote-skeleton").is_none());
        assert!(cx.debug_bounds("remote-cancel").is_none());
    }

    #[gpui::test]
    fn 연결이_실패하면_사유와_다시_시도가_보인다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let site = add_site(&view, cx, "배포 서버");
        view.update(cx, |this, _| this.app.use_fast_retry());
        server(&view, cx).fail_connects(10);
        double_click(cx, leak(format!("site-row-{}", site.0)));
        assert!(wait_until(&view, cx, |this| {
            let id = this.app.view_mut().active();
            matches!(
                this.app.remote_screen(id),
                Some(RemoteScreen::Failed { .. })
            )
        }));
        assert!(cx.debug_bounds("remote-failed").is_some());
        assert!(cx.debug_bounds("remote-retry").is_some());
        assert!(cx.debug_bounds("remote-view-log").is_some());
    }

    #[gpui::test]
    fn 다시_시도를_누르면_다시_연결한다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let site = add_site(&view, cx, "배포 서버");
        view.update(cx, |this, _| this.app.use_fast_retry());
        server(&view, cx).fail_connects(2);
        double_click(cx, leak(format!("site-row-{}", site.0)));
        assert!(wait_until(&view, cx, |this| {
            let id = this.app.view_mut().active();
            matches!(
                this.app.remote_screen(id),
                Some(RemoteScreen::Failed { .. })
            )
        }));
        server(&view, cx).fail_connects(0);
        click(cx, "remote-retry");
        assert!(connected_to(&view, cx, site));
    }

    #[gpui::test]
    fn 원격_탭에는_사이트_이름과_단계_배지가_함께_보인다(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = open(cx);
        connect(&view, cx);
        let tab = badge_index(&view, cx);
        assert!(cx.debug_bounds(leak(format!("tab-badge-{tab}"))).is_some());
        let badge = view.update(cx, |this, _| {
            let view = this.app.view_mut();
            let active = view.active();
            let source = view
                .panel(active)
                .map(|panel| panel.tabs()[panel.active_tab()].source.clone());
            source.and_then(|source| this.tab_badge(&source))
        });
        assert_eq!(
            badge.map(|(label, tone)| (label.to_string(), tone)),
            Some(("ftp".to_owned(), BadgeTone::Live))
        );
    }

    #[gpui::test]
    fn 배지는_아이콘과_제목_사이에_앉는다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        connect(&view, cx);
        let tab = badge_index(&view, cx);
        let bounds = |part: &str, cx: &mut VisualTestContext| {
            cx.debug_bounds(leak(format!("{part}-{tab}")))
                .unwrap_or_else(|| panic!("{part}-{tab} 가 없다"))
        };
        let icon = bounds("tab-icon", cx);
        let badge = bounds("tab-badge", cx);
        let title = bounds("tab-title", cx);
        assert!(icon.origin.x + icon.size.width <= badge.origin.x);
        assert!(badge.origin.x + badge.size.width <= title.origin.x);
    }

    #[gpui::test]
    fn 원격_머리글_우클릭으로_권한_열을_켜고_끈다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        connect(&view, cx);
        let shows_permissions =
            |view: &Entity<MoaWindow>, cx: &mut VisualTestContext| {
                view.update(cx, |this, _| {
                    let id = this.app.view_mut().active();
                    this.app.view_mut().panel(id).is_some_and(|panel| {
                        panel.list().display_columns(800.0).iter().any(|(kind, _)| {
                            *kind == crate::ui::list_details::ColumnKind::Permissions
                        })
                    })
                })
            };
        assert!(!shows_permissions(&view, cx));
        right_click(cx, "details-header");
        click(cx, "column-menu-item-permissions");
        assert!(shows_permissions(&view, cx), "켠 권한 열이 서지 않았다");
        right_click(cx, "details-header");
        click(cx, "column-menu-item-permissions");
        assert!(!shows_permissions(&view, cx), "끈 권한 열이 남았다");
    }

    #[gpui::test]
    fn 로컬_머리글_우클릭은_열_메뉴를_열지_않는다(cx: &mut TestAppContext) {
        let (_view, cx) = open(cx);
        right_click(cx, "details-header");
        assert!(cx.debug_bounds("column-menu-item-permissions").is_none());
    }

    #[gpui::test]
    fn 원격_트리는_뿌리를_펼쳐_하위_폴더를_보이고_한_번만_청한다(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = open(cx);
        connect(&view, cx);
        let id = active_panel(&view, cx);
        view.update(cx, |this, cx| {
            if let Some(panel) = this.app.view_mut().panel_mut(id) {
                panel.toggle_tree();
            }
            cx.notify();
        });
        assert!(wait_until(&view, cx, |this| {
            this.app.remote_tree_lines(id).is_some_and(|lines| {
                lines.iter().any(|line| line.path.as_str() == "/docs")
                    && lines.iter().any(|line| line.path.as_str() == "/logs")
            })
        }));
        let lists = |cx: &mut VisualTestContext| {
            server(&view, cx)
                .calls()
                .iter()
                .filter(|call| call.as_str() == "list")
                .count()
        };
        let before = lists(cx);
        view.update(cx, |this, _| {
            let _ = this.app.remote_tree_lines(id);
            let _ = this.app.remote_tree_lines(id);
        });
        cx.run_until_parked();
        assert_eq!(lists(cx), before, "이미 읽은 뿌리를 다시 청했다");
        assert!(cx.debug_bounds("tree-row-1").is_some());
        assert!(
            cx.debug_bounds("tree-favorites-title").is_none(),
            "원격 트리에 즐겨찾기가 섰다"
        );
    }

    #[gpui::test]
    fn 원격_트리_노드에는_메뉴가_뜨지_않는다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        connect(&view, cx);
        let id = active_panel(&view, cx);
        view.update(cx, |this, cx| {
            if let Some(panel) = this.app.view_mut().panel_mut(id) {
                panel.toggle_tree();
            }
            cx.notify();
        });
        assert!(wait_until(&view, cx, |this| {
            this.app
                .remote_tree_lines(id)
                .is_some_and(|lines| lines.len() > 1)
        }));
        right_click(cx, "tree-row-1");
        assert!(cx.debug_bounds("tree-menu-add").is_none());
        assert!(cx.debug_bounds("tree-menu-remove").is_none());
    }

    #[gpui::test]
    fn 원격_항목도_격자로_그려진다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        connect(&view, cx);
        assert!(wait_until(&view, cx, |this| {
            let view = this.app.view_mut();
            let active = view.active();
            view.panel(active)
                .is_some_and(|panel| panel.list().len() >= 5)
        }));
        view.update(cx, |this, cx| {
            let view = this.app.view_mut();
            let active = view.active();
            if let Some(panel) = view.panel_mut(active) {
                panel.set_view_mode(crate::ui::view_mode::ViewMode::LargeIcons);
            }
            cx.notify();
        });
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("cell-1").is_some(),
            "격자에 원격 항목이 서지 않았다"
        );
        assert!(
            cx.debug_bounds("thumb-1").is_none(),
            "원격 항목에 썸네일을 청했다"
        );
    }

    #[gpui::test]
    fn 마지막_원격_탭을_닫으면_연결이_접힌다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        connect(&view, cx);
        let tab = badge_index(&view, cx);
        click(cx, leak(format!("tab-close-{tab}")));
        assert!(wait_until(&view, cx, |this| this
            .app
            .connected_sites()
            .is_empty()));
    }

    #[gpui::test]
    fn 로컬_패널의_마지막_탭을_닫으면_패널이_닫힌다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        cx.simulate_keystrokes("ctrl-alt-right");
        cx.run_until_parked();
        let count = |view: &Entity<MoaWindow>, cx: &mut VisualTestContext| {
            view.update(cx, |this, _| this.app.view_mut().layout().panel_count())
        };
        assert_eq!(count(&view, cx), 2);
        click(cx, "tab-close-0");
        assert_eq!(count(&view, cx), 1, "마지막 탭을 닫았는데 패널이 남았다");
    }

    #[gpui::test]
    fn 호스트_키_대화에서_수락하면_연결이_이어진다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let mut prompt = view.read_with(cx, |this, _| this.app.hostkey_prompt("fake.invalid:22"));
        let worker = std::thread::spawn(move || {
            prompt(&HostKeyCheck::Unknown {
                fingerprint: "SHA256:가짜".to_owned(),
            })
        });
        assert!(wait_until(&view, cx, |_| true));
        for _ in 0..100 {
            view.update(cx, |_, cx| cx.notify());
            cx.run_until_parked();
            if cx.debug_bounds("hostkey").is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(
            cx.debug_bounds("hostkey-fingerprint").is_some(),
            "지문 대화가 뜨지 않았다"
        );
        click(cx, "hostkey-button-0");
        assert_eq!(
            worker.join().ok(),
            Some(crate::remote::hostkey::HostKeyDecision::Accept)
        );
    }

    #[gpui::test]
    fn 거부하면_연결이_실패로_끝난다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let mut prompt = view.read_with(cx, |this, _| this.app.hostkey_prompt("fake.invalid:22"));
        let worker = std::thread::spawn(move || {
            prompt(&HostKeyCheck::Unknown {
                fingerprint: "SHA256:가짜".to_owned(),
            })
        });
        for _ in 0..100 {
            view.update(cx, |_, cx| cx.notify());
            cx.run_until_parked();
            if cx.debug_bounds("hostkey").is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        click(cx, "hostkey-button-1");
        assert_eq!(
            worker.join().ok(),
            Some(crate::remote::hostkey::HostKeyDecision::Reject)
        );
    }

    #[gpui::test]
    fn 사이트가_없으면_새_탭만_남는다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let site = add_site(&view, cx, "배포 서버");
        view.update(cx, |this, cx| {
            this.app.sites_mut().hide(site);
            cx.notify();
        });
        click(cx, "tab-new");
        assert!(cx.debug_bounds("new-tab-menu-new").is_some());
        assert!(
            cx.debug_bounds(leak(format!("new-tab-menu-site-{}", site.0)))
                .is_none()
        );
    }
}
