use super::MoaWindow;
use crate::ui::dialog::{ButtonSpec, Dialog, DialogEvent, modal};
use crate::ui::menu::Command;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div};
use std::rc::Rc;

#[cfg(test)]
#[derive(Default)]
pub(super) struct AppDialogsUi {
    pub(super) opened_urls: Vec<&'static str>,
}

impl MoaWindow {
    pub(super) fn on_title_command(&mut self, command: Command, cx: &mut Context<Self>) {
        let area = self.area();
        self.app.apply_command(command, None, area, &self.repaint);
        for url in self.app.take_open_urls() {
            #[cfg(test)]
            self.app_ui.opened_urls.push(url);
            #[cfg(not(test))]
            cx.open_url(url);
        }
        cx.notify();
    }

    pub(super) fn app_dialog(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        self.update_confirm_dialog(cx)
    }

    fn update_confirm_dialog(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let active = self.app.update_confirm()?;
        let entity = cx.entity().downgrade();
        let buttons = [
            ButtonSpec::strong(crate::i18n::update_confirm_ok()),
            ButtonSpec::plain(crate::i18n::cancel()),
        ];
        let body = div()
            .text_sm()
            .child(crate::i18n::dynamic::update_confirm_body(active))
            .into_any_element();
        Some(modal(
            Dialog {
                id: "update-confirm",
                title: crate::i18n::update_confirm_title().into(),
                width: crate::ui::app::UPDATE_DIALOG_WIDTH,
                buttons: &buttons,
            },
            body,
            Rc::new(move |event, _, cx| {
                let _ = entity.update(cx, |this, cx| {
                    this.app
                        .answer_update_confirm(event == DialogEvent::Button(0));
                    cx.notify();
                });
            }),
            cx,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{click, open};
    use super::*;
    use crate::app::update::{ReleaseInfo, UpdateService, UpdateStatus};
    use gpui::TestAppContext;

    fn available() -> UpdateService {
        let mut service = UpdateService::new(true);
        service.start_check_with(
            || {
                Ok(Some(ReleaseInfo {
                    version: "99.0.0".to_owned(),
                    asset_name: "MOA-Setup-99.0.0.exe".to_owned(),
                    asset_url: "https://example.invalid/MOA-Setup-99.0.0.exe".to_owned(),
                    sha256: "0".repeat(64),
                }))
            },
            std::sync::Arc::new(|| {}),
        );
        for _ in 0..200 {
            service.pump();
            if matches!(service.status(), UpdateStatus::Available(_)) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        service
    }

    fn pick(view: &gpui::Entity<MoaWindow>, cx: &mut gpui::VisualTestContext, item: &'static str) {
        click(cx, crate::ui::view::titlebar::SETTINGS_MENU);
        click(cx, item);
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
    }

    #[gpui::test]
    fn 설정_메뉴_항목이_그_대화를_연다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        pick(&view, cx, "settings-menu-item-settings");
        assert!(view.read_with(cx, |this, _| this.app.settings_dialog_open()));
        pick(&view, cx, "settings-menu-item-licenses");
        assert!(view.read_with(cx, |this, _| this.app.license_dialog_open()));
        pick(&view, cx, "settings-menu-item-about");
        assert!(view.read_with(cx, |this, _| this.app.about_dialog_open()));
    }

    #[gpui::test]
    fn 릴리즈_노트는_릴리즈_목록_주소를_연다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        pick(&view, cx, "settings-menu-item-release-notes");
        let opened = view.read_with(cx, |this, _| this.app_ui.opened_urls.clone());
        assert_eq!(opened, ["https://github.com/jongcheol-pak/Moa/releases"]);
    }

    #[gpui::test]
    fn 전송이_돌면_업데이트_확인_대화가_건수를_묻는다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        view.update(cx, |this, cx| {
            this.app.set_update_for_test(available());
            this.app
                .queue_pending_for_test(crate::remote::types::SiteId(1));
            cx.notify();
        });
        cx.run_until_parked();
        click(cx, crate::ui::view::titlebar::UPDATE_BADGE);
        assert_eq!(
            view.read_with(cx, |this, _| this.app.update_confirm()),
            Some(1)
        );
        assert!(cx.debug_bounds("update-confirm").is_some());
        click(cx, "update-confirm-button-0");
        assert_eq!(
            view.read_with(cx, |this, _| this.app.update_confirm()),
            None
        );
        assert!(view.read_with(cx, |this, _| matches!(
            this.app.update_badge(),
            crate::ui::titlebar::UpdateBadge {
                downloading: true,
                ..
            }
        )));
    }

    #[gpui::test]
    fn 확인_대화의_취소는_설치하지_않는다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        view.update(cx, |this, cx| {
            this.app.set_update_for_test(available());
            this.app
                .queue_pending_for_test(crate::remote::types::SiteId(1));
            cx.notify();
        });
        cx.run_until_parked();
        click(cx, crate::ui::view::titlebar::UPDATE_BADGE);
        click(cx, "update-confirm-button-1");
        assert_eq!(
            view.read_with(cx, |this, _| this.app.update_confirm()),
            None
        );
        let badge = view.read_with(cx, |this, _| this.app.update_badge());
        assert!(badge.visible && !badge.downloading, "{badge:?}");
        assert!(view.read_with(cx, |this, _| this.app.installer_log.is_empty()));
    }

    #[gpui::test]
    fn 다_받은_판은_배지를_누르면_설치하고_앱을_닫는다(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = open(cx);
        view.update(cx, |this, cx| {
            let mut service = available();
            service.start_download_with(
                |_| Ok(std::path::PathBuf::from("MOA-Setup-99.0.0.exe")),
                std::sync::Arc::new(|| {}),
            );
            this.app.set_update_for_test(service);
            cx.notify();
        });
        let quits = view.update(cx, |this, _| {
            this.app.logic(0.0, &this.repaint.clone());
            this.app.window_chores(0.0)
        });
        assert!(
            view.read_with(cx, |this, _| !this.app.installer_log.is_empty()),
            "받은 판을 설치하지 않았다"
        );
        assert!(quits.contains(&crate::ui::app::WindowRequest::Quit));
        assert!(view.update(cx, |this, _| this.app.close_requested()));
    }
}
