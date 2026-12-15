use super::MoaWindow;
use crate::ui::dialog::{ButtonSpec, Dialog, DialogEvent, modal};
use crate::ui::menu::Command;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div};
use std::rc::Rc;

#[cfg(test)]
#[derive(Default)]
pub(super) struct AppDialogsUi {
    pub(super) opened_urls: Vec<&'static str>,
    pub(super) titles: Vec<&'static str>,
    pub(super) quits: std::cell::Cell<usize>,
}

impl MoaWindow {
    pub(super) fn on_title_command(&mut self, command: Command, cx: &mut Context<Self>) {
        let area = self.area();
        self.app.apply_command(command, None, area, &self.repaint);
        for url in self.app.take_open_urls() {
            self.open_url(url, cx);
        }
        cx.notify();
    }

    pub(super) fn app_dialog(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if let Some(dialog) = self.update_confirm_dialog(cx) {
            return Some(dialog);
        }
        if let Some(dialog) = self.settings_dialog(cx) {
            return Some(dialog);
        }
        if let Some(dialog) = self.license_dialog(cx) {
            return Some(dialog);
        }
        self.about_dialog(_window, cx)
    }

    pub(super) fn dismiss_app_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.app.update_confirm().is_some() {
            self.app.answer_update_confirm(false);
        } else if self.app.settings_dialog_open() {
            self.on_settings(crate::ui::settings_dialog::SettingsEvent::Close, window, cx);
        } else if self.app.license_dialog_open() {
            self.app.license_dialog_mut().close();
        } else if self.app.about_dialog_open() {
            self.app.about_dialog_mut().close();
        } else {
            return false;
        }
        cx.notify();
        true
    }

    fn open_url(&mut self, url: &'static str, cx: &mut Context<Self>) {
        #[cfg(test)]
        self.app_ui.opened_urls.push(url);
        #[cfg(not(test))]
        cx.open_url(url);
        let _ = cx;
    }

    fn license_dialog(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        use crate::ui::license_dialog::{LicenseEvent, OnLicense, view};
        if !self.app.license_dialog_open() {
            return None;
        }
        let entity = cx.entity().downgrade();
        let on: OnLicense = Rc::new(move |event, _, cx| {
            let _ = entity.update(cx, |this, cx| {
                let dialog = this.app.license_dialog_mut();
                match event {
                    LicenseEvent::Select(index) => dialog.select(index),
                    LicenseEvent::Close => dialog.close(),
                }
                cx.notify();
            });
        });
        Some(view(self.app.license_dialog_mut(), on, cx))
    }

    fn about_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        use crate::ui::about_dialog::{AboutEvent, OnAbout, view};
        if !self.app.about_dialog_open() {
            return None;
        }
        let icon = self.app.about_dialog_mut().icon(window.scale_factor());
        let entity = cx.entity().downgrade();
        let on: OnAbout = Rc::new(move |event, _, cx| {
            let _ = entity.update(cx, |this, cx| {
                match event {
                    AboutEvent::OpenRepository => {
                        this.open_url(crate::i18n::about_repository_url(), cx)
                    }
                    AboutEvent::Close => this.app.about_dialog_mut().close(),
                }
                cx.notify();
            });
        });
        Some(view(icon, on, cx))
    }

    fn settings_dialog(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        use crate::ui::settings_dialog::{FontChoices, OnSettings, SettingsView, view};
        if !self.app.settings_dialog_open() {
            return None;
        }
        self.app
            .ensure_font_scan(cx.text_system().clone(), &self.repaint);
        let auto_start = self.app.autostart_enabled();
        let names = self.app.font_names().map(<[String]>::to_vec);
        let entity = cx.entity().downgrade();
        let on: OnSettings = Rc::new(move |event, window, cx| {
            let _ = entity.update(cx, |this, cx| this.on_settings(event, window, cx));
        });
        Some(view(
            SettingsView {
                settings: self.app.settings(),
                fonts: FontChoices {
                    names: names.as_deref(),
                },
                auto_start,
            },
            on,
            cx,
        ))
    }

    fn on_settings(
        &mut self,
        event: crate::ui::settings_dialog::SettingsEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let outcome = self.app.settings_event(event);
        if outcome.font_changed {
            let family = self.app.font_family(cx.text_system());
            gpui_component::Theme::global_mut(cx).font_family = family.into();
            window.refresh();
        }
        if outcome.language_changed {
            #[cfg(test)]
            self.app_ui.titles.push(crate::i18n::app_name());
            window.set_window_title(crate::i18n::app_name());
        }
        cx.notify();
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
        click(cx, "settings-button-0");
        pick(&view, cx, "settings-menu-item-licenses");
        assert!(view.read_with(cx, |this, _| this.app.license_dialog_open()));
        click(cx, "licenses-button-0");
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
        let installed =
            super::super::tests::wait_until(&view, cx, |this| !this.app.installer_log.is_empty());
        assert!(installed, "받은 판을 설치하지 않았다");
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        assert_eq!(view.read_with(cx, |this, _| this.app_ui.quits.get()), 1);
    }

    type Win<'a> = (
        crate::i18n::LanguageGuard,
        gpui::Entity<MoaWindow>,
        &'a mut gpui::VisualTestContext,
    );

    fn open_settings(cx: &mut TestAppContext) -> Win<'_> {
        let guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
        let (view, cx) = open(cx);
        let fake = Rc::new(std::cell::Cell::new(false));
        view.update(cx, |this, cx| {
            this.app.autostart_fake = Some(fake);
            this.app
                .set_font_names_for_test(vec!["굴림".to_owned(), "바탕".to_owned()]);
            cx.notify();
        });
        cx.run_until_parked();
        pick(&view, cx, "settings-menu-item-settings");
        (guard, view, cx)
    }

    fn settings_of(
        view: &gpui::Entity<MoaWindow>,
        cx: &mut gpui::VisualTestContext,
    ) -> crate::app::settings::AppSettings {
        view.read_with(cx, |this, _| this.app.collect_session().settings)
    }

    fn choose(cx: &mut gpui::VisualTestContext, field: &'static str, item: &'static str) {
        click(cx, field);
        click(cx, item);
    }

    #[gpui::test]
    fn 본문은_여섯_그룹을_쌓고_구분선_다섯을_긋는다(cx: &mut TestAppContext) {
        let (_guard, _, cx) = open_settings(cx);
        let groups = [
            "appearance",
            "startup",
            "exit",
            "files",
            "remote",
            "language",
        ];
        let tops: Vec<f32> = groups
            .iter()
            .map(|key| {
                let selector: &'static str =
                    Box::leak(format!("settings-group-{key}").into_boxed_str());
                f32::from(cx.debug_bounds(selector).expect(selector).origin.y)
            })
            .collect();
        assert!(tops.windows(2).all(|pair| pair[0] < pair[1]), "{tops:?}");
        assert!(cx.debug_bounds("settings-divider-appearance").is_none());
        for key in &groups[1..] {
            let selector: &'static str =
                Box::leak(format!("settings-divider-{key}").into_boxed_str());
            assert!(cx.debug_bounds(selector).is_some(), "{selector}");
        }
    }

    #[gpui::test]
    fn 토글마다_누르면_값이_뒤집히고_저장된다(cx: &mut TestAppContext) {
        let (_guard, view, cx) = open_settings(cx);
        let before = settings_of(&view, cx);
        for key in [
            "auto-start",
            "extensions",
            "hidden",
            "system",
            "remote-refresh",
        ] {
            let selector: &'static str =
                Box::leak(format!("settings-toggle-{key}").into_boxed_str());
            click(cx, selector);
        }
        let after = settings_of(&view, cx);
        assert_eq!(after.auto_start, !before.auto_start);
        assert_eq!(after.show_extensions, !before.show_extensions);
        assert_eq!(after.show_hidden, !before.show_hidden);
        assert_eq!(after.show_system, !before.show_system);
        assert_eq!(after.remote_auto_refresh, !before.remote_auto_refresh);
        let fake = view.read_with(cx, |this, _| this.app.autostart_fake.clone());
        assert_eq!(fake.map(|cell| cell.get()), Some(after.auto_start));
    }

    #[gpui::test]
    fn 파일_보기_설정은_패널_목록에_내려간다(cx: &mut TestAppContext) {
        let (_guard, view, cx) = open_settings(cx);
        let rules = |view: &gpui::Entity<MoaWindow>, cx: &mut gpui::VisualTestContext| {
            view.update(cx, |this, _| {
                let view = this.app.view_mut();
                let active = view.active();
                view.panel(active).map(|panel| panel.list().hidden_rules())
            })
        };
        let before = settings_of(&view, cx);
        assert_eq!(
            rules(&view, cx),
            Some((before.show_hidden, before.show_system))
        );
        click(cx, "settings-toggle-hidden");
        click(cx, "settings-toggle-system");
        assert_eq!(
            rules(&view, cx),
            Some((!before.show_hidden, !before.show_system))
        );
    }

    #[gpui::test]
    fn 트레이_토글을_누르면_값이_뒤집힌다(cx: &mut TestAppContext) {
        use crate::ui::settings_dialog::SettingsEvent;
        let (_guard, view, cx) = open_settings(cx);
        let before = settings_of(&view, cx).tray_on_close;
        let outcome = view.update(cx, |this, _| {
            this.app.settings_event(SettingsEvent::TrayOnClose)
        });
        assert!(outcome.changed);
        assert_eq!(settings_of(&view, cx).tray_on_close, !before);
        let outcome = view.update(cx, |this, _| {
            this.app.settings_event(SettingsEvent::TrayOnClose)
        });
        assert!(outcome.changed);
        assert_eq!(settings_of(&view, cx).tray_on_close, before);
    }

    #[gpui::test]
    fn 트레이를_켜도_아이콘을_못_올리면_되돌리고_알린다(
        cx: &mut TestAppContext,
    ) {
        let (_guard, view, cx) = open_settings(cx);
        assert!(!settings_of(&view, cx).tray_on_close);
        click(cx, "settings-toggle-tray");
        assert!(!settings_of(&view, cx).tray_on_close);
        let notice = view.update(cx, |this, _| {
            this.app.notice(0.0).map(|(text, _)| text.to_owned())
        });
        assert_eq!(notice.as_deref(), Some(crate::i18n::app_tray_failed()));
    }

    #[gpui::test]
    fn 원격_자동_갱신을_끄면_갱신_주기만_흐려진다(cx: &mut TestAppContext) {
        let (_guard, view, cx) = open_settings(cx);
        assert!(settings_of(&view, cx).remote_auto_refresh);
        assert!(cx.debug_bounds("settings-refresh-disabled").is_none());
        click(cx, "settings-toggle-remote-refresh");
        assert!(cx.debug_bounds("settings-refresh-disabled").is_some());
        assert!(cx.debug_bounds("settings-retry-disabled").is_none());
    }

    #[gpui::test]
    fn 재시도_횟수는_자동_갱신을_꺼도_고를_수_있다(cx: &mut TestAppContext) {
        let (_guard, view, cx) = open_settings(cx);
        click(cx, "settings-toggle-remote-refresh");
        choose(cx, "settings-retry", "settings-retry-6");
        assert_eq!(settings_of(&view, cx).transfer_retry_count, 7);
    }

    #[gpui::test]
    fn 갱신_주기와_재시도_횟수를_고르면_값이_바뀐다(cx: &mut TestAppContext) {
        let (_guard, view, cx) = open_settings(cx);
        choose(cx, "settings-refresh", "settings-refresh-3");
        choose(cx, "settings-retry", "settings-retry-9");
        let settings = settings_of(&view, cx);
        assert_eq!(settings.remote_refresh_secs, 300);
        assert_eq!(settings.transfer_retry_count, 10);
    }

    #[gpui::test]
    fn 언어를_고르면_화면_문구와_창_제목이_바뀐다(cx: &mut TestAppContext) {
        let (_guard, view, cx) = open_settings(cx);
        choose(cx, "settings-language", "settings-language-2");
        assert_eq!(
            settings_of(&view, cx).language,
            crate::app::settings::LanguageSetting::English
        );
        assert_eq!(crate::i18n::settings_title(), "Settings");
        let titles = view.read_with(cx, |this, _| this.app_ui.titles.clone());
        assert_eq!(titles, ["MOA"]);
    }

    #[gpui::test]
    fn 글꼴을_고르면_테마_글꼴이_바뀌고_저장된다(cx: &mut TestAppContext) {
        let (_guard, view, cx) = open_settings(cx);
        choose(cx, "settings-font", "settings-font-1");
        assert_eq!(settings_of(&view, cx).font_family.as_deref(), Some("굴림"));
        let (theme, expected) = cx.update(|_, cx| {
            (
                gpui_component::Theme::global(cx).font_family.to_string(),
                crate::ui::theme::ui_font_family(cx.text_system(), Some("굴림")),
            )
        });
        assert_eq!(theme, expected);
    }

    #[gpui::test]
    fn 긴_글꼴_목록은_스크롤해_끝_항목까지_닿는다(cx: &mut TestAppContext) {
        let (_guard, view, cx) = open_settings(cx);
        let names: Vec<String> = (0..60).map(|index| format!("글꼴{index:02}")).collect();
        view.update(cx, |this, cx| {
            this.app.set_font_names_for_test(names);
            cx.notify();
        });
        cx.run_until_parked();
        click(cx, "settings-font");
        let first = cx.debug_bounds("settings-font-1").expect("첫 항목");
        let last_before = cx.debug_bounds("settings-font-60").expect("끝 항목");
        let viewport = cx.update(|window, _| window.viewport_size());
        assert!(
            f32::from(last_before.origin.y) > f32::from(viewport.height),
            "끝 항목이 처음부터 보이면 스크롤을 잴 수 없다"
        );
        cx.simulate_event(gpui::ScrollEvent {
            position: first.center(),
            delta: gpui::ScrollDelta::Pixels(gpui::point(gpui::px(0.0), gpui::px(-5000.0))),
            ..Default::default()
        });
        cx.run_until_parked();
        let last_after = cx.debug_bounds("settings-font-60").expect("끝 항목");
        assert!(
            f32::from(last_after.bottom()) <= f32::from(viewport.height),
            "스크롤해도 끝 항목이 창 안에 들어오지 않는다: {last_after:?}"
        );
    }

    #[gpui::test]
    fn 닫기를_누르면_대화가_닫힌다(cx: &mut TestAppContext) {
        let (_guard, view, cx) = open_settings(cx);
        assert!(cx.debug_bounds("settings").is_some());
        click(cx, "settings-button-0");
        assert!(!view.read_with(cx, |this, _| this.app.settings_dialog_open()));
        assert!(cx.debug_bounds("settings").is_none());
    }

    #[gpui::test]
    fn 고르기_전에는_아무것도_바꾸지_않는다(cx: &mut TestAppContext) {
        let (_guard, view, cx) = open_settings(cx);
        let before = settings_of(&view, cx);
        click(cx, "settings-language");
        click(cx, "settings-button-0");
        assert_eq!(settings_of(&view, cx), before);
    }

    #[gpui::test]
    fn 정보_대화는_이름_버전_저작권_라이선스_저장소를_그린다(
        cx: &mut TestAppContext,
    ) {
        let _guard =
            crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
        let (view, cx) = open(cx);
        pick(&view, cx, "settings-menu-item-about");
        for selector in [
            "about",
            "about-icon",
            "about-version",
            "about-copyright",
            "about-license",
            "about-repository",
        ] {
            assert!(cx.debug_bounds(selector).is_some(), "{selector} 가 없다");
        }
        assert!(
            cx.debug_bounds("about-title").is_none(),
            "제목 줄을 두지 않는다"
        );
        click(cx, "about-repository");
        let opened = view.read_with(cx, |this, _| this.app_ui.opened_urls.clone());
        assert_eq!(opened, ["https://github.com/jongcheol-pak/Moa"]);
    }

    #[gpui::test]
    fn 라이선스_대화에서_항목을_고르면_그_전문이_보인다(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = open(cx);
        pick(&view, cx, "settings-menu-item-licenses");
        assert!(cx.debug_bounds("license-row-0-selected").is_some());
        let data = crate::app::licenses::load();
        assert!(data.crates.len() > 3);
        click(cx, "license-row-2");
        assert!(cx.debug_bounds("license-row-2-selected").is_some());
        assert!(cx.debug_bounds("license-row-0-selected").is_none());
        assert!(view.read_with(cx, |this, _| this.app.license_dialog_open()));
        assert!(cx.debug_bounds("license-detail-name").is_some());
        assert!(cx.debug_bounds("license-text-0").is_some());
    }

    #[gpui::test]
    fn 라이선스_대화는_목록이_길어도_고정_높이_안에서_스크롤한다(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = open(cx);
        pick(&view, cx, "settings-menu-item-licenses");
        let frame = cx.debug_bounds("licenses").expect("라이선스 대화");
        assert!(
            f32::from(frame.size.height) < 760.0,
            "대화가 목록 길이만큼 늘어났다: {frame:?}"
        );
        for area in ["license-list", "license-detail"] {
            let bounds = cx.debug_bounds(area).expect(area);
            assert!(
                bounds.bottom() <= frame.bottom() && bounds.origin.y >= frame.origin.y,
                "{area} 가 대화 밖으로 늘어났다: {bounds:?} / {frame:?}"
            );
        }
    }

    #[gpui::test]
    fn 라이선스_대화는_이중_라이선스_전문을_모두_보인다(
        cx: &mut TestAppContext,
    ) {
        let data = crate::app::licenses::load();
        let (index, count) = data
            .crates
            .iter()
            .enumerate()
            .map(|(index, entry)| (index, entry.texts(data).len()))
            .find(|(_, count)| *count >= 2)
            .expect("전문이 둘 이상인 구성 요소가 자산에 없다");
        let (view, cx) = open(cx);
        pick(&view, cx, "settings-menu-item-licenses");
        view.update(cx, |this, cx| {
            this.app.license_dialog_mut().select(index);
            cx.notify();
        });
        cx.run_until_parked();
        for text in 0..count {
            let selector: &'static str = Box::leak(format!("license-text-{text}").into_boxed_str());
            assert!(cx.debug_bounds(selector).is_some(), "{selector} 가 없다");
        }
    }

    #[gpui::test]
    fn 대화_닫기와_바깥_누름과_esc_는_대화를_닫는다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        pick(&view, cx, "settings-menu-item-about");
        click(cx, "about-button-0");
        assert!(!view.read_with(cx, |this, _| this.app.about_dialog_open()));
        pick(&view, cx, "settings-menu-item-licenses");
        cx.simulate_click(
            gpui::point(gpui::px(5.0), gpui::px(300.0)),
            gpui::Modifiers::none(),
        );
        cx.run_until_parked();
        assert!(!view.read_with(cx, |this, _| this.app.license_dialog_open()));
        pick(&view, cx, "settings-menu-item-about");
        view.update_in(cx, |this, window, cx| {
            assert!(this.dismiss_app_dialog(window, cx));
        });
        assert!(!view.read_with(cx, |this, _| this.app.about_dialog_open()));
    }
}
