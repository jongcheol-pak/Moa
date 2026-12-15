use super::{MoaWindow, REMOVE_DIALOG_WIDTH};
use crate::ui::dialog::{ButtonSpec, Dialog, DialogEvent, modal};
use crate::ui::view::sidebar::OnSidebar;
use crate::ui::view::tabs::NewTabSite;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div};
use std::rc::Rc;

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

    pub(super) fn remote_dialogs(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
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
