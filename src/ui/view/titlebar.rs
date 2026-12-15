use crate::ui::menu::Command;
use crate::ui::titlebar::{UpdateBadge, badge_label, update_menu_enabled};
use crate::ui::view::popup::menu_item;
use gpui::{
    App, ClickEvent, ImageFormat, InteractiveElement, IntoElement, ParentElement, SharedString,
    Styled, Window, div, img, prelude::FluentBuilder, px,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::menu::DropdownMenu;
use gpui_component::{Disableable, IconName, Sizable, TitleBar};
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

pub const SIDEBAR_TOGGLE: &str = "sidebar-toggle";
pub const SETTINGS_MENU: &str = "settings-menu";
pub const UPDATE_BADGE: &str = "update-badge";
const APP_ICON_PX: f32 = 20.0;
const APP_ICON_PNG: &[u8] = include_bytes!("../../../assets/app_icon_256.png");

pub type OnTitleCommand = Rc<dyn Fn(Command, &mut Window, &mut App)>;

fn app_icon() -> Arc<gpui::Image> {
    static ICON: OnceLock<Arc<gpui::Image>> = OnceLock::new();
    ICON.get_or_init(|| {
        Arc::new(gpui::Image::from_bytes(
            ImageFormat::Png,
            APP_ICON_PNG.to_vec(),
        ))
    })
    .clone()
}

fn settings_rows(update_enabled: bool) -> [(&'static str, &'static str, Command, bool); 5] {
    [
        (
            "settings",
            crate::i18n::settings_title(),
            Command::OpenAppSettings,
            true,
        ),
        (
            "updates",
            crate::i18n::titlebar_updates(),
            Command::CheckUpdate,
            update_enabled,
        ),
        (
            "release-notes",
            crate::i18n::titlebar_release_notes(),
            Command::OpenReleaseNotes,
            true,
        ),
        (
            "licenses",
            crate::i18n::titlebar_licenses(),
            Command::OpenLicenses,
            true,
        ),
        (
            "about",
            crate::i18n::titlebar_about(),
            Command::OpenAbout,
            true,
        ),
    ]
}

fn update_badge(badge: UpdateBadge, on_command: OnTitleCommand) -> impl IntoElement {
    div()
        .occlude()
        .debug_selector(|| UPDATE_BADGE.into())
        .when(badge.downloading, |cell| {
            cell.child(div().debug_selector(|| format!("{UPDATE_BADGE}-disabled")))
        })
        .child(
            Button::new(UPDATE_BADGE)
                .ghost()
                .small()
                .icon(gpui_component::Icon::new(
                    crate::ui::icon::Icon::ArrowCircleDown.lucide(),
                ))
                .loading(badge.downloading)
                .label(badge_label(badge))
                .disabled(badge.downloading)
                .on_click(move |_, window, cx| on_command(Command::StartUpdate, window, cx)),
        )
}

fn settings_menu(badge: UpdateBadge, on_command: OnTitleCommand) -> impl IntoElement {
    let update_enabled = update_menu_enabled(badge);
    div()
        .occlude()
        .debug_selector(|| SETTINGS_MENU.into())
        .child(
            Button::new(SETTINGS_MENU)
                .ghost()
                .icon(gpui_component::Icon::new(
                    crate::ui::icon::Icon::Gear.lucide(),
                ))
                .tooltip(crate::i18n::settings_title())
                .dropdown_menu(move |mut menu, _, _| {
                    for (index, (key, label, command, enabled)) in
                        settings_rows(update_enabled).into_iter().enumerate()
                    {
                        if index == 3 {
                            menu = menu.separator();
                        }
                        let on = on_command.clone();
                        menu = menu.item(menu_item(
                            format!("{SETTINGS_MENU}-item-{key}"),
                            label,
                            "",
                            enabled,
                            move |_, window, cx| on(command, window, cx),
                        ));
                    }
                    menu
                }),
        )
}

/// 제목 표시줄 (FR-22) — 앱 아이콘 · 사이드바 토글 · 활성 워크스페이스 이름 · 업데이트 배지 · 설정 메뉴 · 창 버튼
pub fn titlebar(
    title: SharedString,
    sidebar_collapsed: bool,
    badge: UpdateBadge,
    on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_command: OnTitleCommand,
) -> impl IntoElement {
    let hint = if sidebar_collapsed {
        crate::i18n::titlebar_show_workspaces()
    } else {
        crate::i18n::titlebar_hide_workspaces()
    };
    TitleBar::new()
        .child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(img(app_icon()).size(px(APP_ICON_PX)))
                .child(
                    div()
                        .occlude()
                        .debug_selector(|| SIDEBAR_TOGGLE.into())
                        .child(
                            Button::new(SIDEBAR_TOGGLE)
                                .ghost()
                                .icon(IconName::PanelLeft)
                                .tooltip(hint)
                                .on_click(on_toggle),
                        ),
                ),
        )
        .child(div().flex_1().flex().justify_center().child(title))
        .child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .when(badge.visible, |row| {
                    row.child(update_badge(badge, on_command.clone()))
                })
                .child(settings_menu(badge, on_command)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{AppContext, Context, Modifiers, Render, TestAppContext, VisualTestContext};

    struct Probe {
        collapsed: bool,
        badge: UpdateBadge,
        commands: Rc<std::cell::RefCell<Vec<Command>>>,
    }

    impl Render for Probe {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Probe>) -> impl IntoElement {
            let sink = self.commands.clone();
            div().size_full().child(titlebar(
                "워크스페이스 1".into(),
                self.collapsed,
                self.badge,
                cx.listener(|this, _, _, cx| {
                    this.collapsed = !this.collapsed;
                    cx.notify();
                }),
                Rc::new(move |command, _, _| sink.borrow_mut().push(command)),
            ))
        }
    }

    fn installed() -> UpdateBadge {
        UpdateBadge {
            visible: false,
            downloading: false,
            percent: None,
            update_enabled: true,
        }
    }

    fn open(
        cx: &mut TestAppContext,
        badge: UpdateBadge,
    ) -> (
        Rc<std::cell::RefCell<Vec<Command>>>,
        gpui::Entity<Probe>,
        &mut VisualTestContext,
    ) {
        cx.update(gpui_component::init);
        let commands: Rc<std::cell::RefCell<Vec<Command>>> = Rc::default();
        let sink = commands.clone();
        let slot: Rc<std::cell::RefCell<Option<gpui::Entity<Probe>>>> = Rc::default();
        let (_root, cx) = cx.add_window_view({
            let slot = slot.clone();
            move |window, cx| {
                let view = cx.new(|_| Probe {
                    collapsed: false,
                    badge,
                    commands: sink,
                });
                *slot.borrow_mut() = Some(view.clone());
                gpui_component::Root::new(view, window, cx)
            }
        });
        cx.run_until_parked();
        let probe = slot.borrow_mut().take().expect("Probe 뷰");
        (commands, probe, cx)
    }

    fn click(cx: &mut VisualTestContext, selector: &'static str) -> bool {
        let Some(bounds) = cx.debug_bounds(selector) else {
            return false;
        };
        cx.simulate_click(bounds.center(), Modifiers::none());
        cx.run_until_parked();
        true
    }

    #[gpui::test]
    fn 사이드바_토글을_누르면_접힘_상태가_뒤집힌다(cx: &mut TestAppContext) {
        let (_, probe, cx) = open(cx, installed());
        assert!(click(cx, SIDEBAR_TOGGLE), "사이드바 토글이 그려지지 않았다");
        assert!(probe.read_with(cx, |probe, _| probe.collapsed));
        assert!(click(cx, SIDEBAR_TOGGLE));
        assert!(!probe.read_with(cx, |probe, _| probe.collapsed));
    }

    #[gpui::test]
    fn 설정_메뉴의_다섯_항목이_각자_명령을_낸다(cx: &mut TestAppContext) {
        let (commands, _, cx) = open(cx, installed());
        let cases: [(&'static str, Command); 5] = [
            ("settings-menu-item-settings", Command::OpenAppSettings),
            ("settings-menu-item-updates", Command::CheckUpdate),
            (
                "settings-menu-item-release-notes",
                Command::OpenReleaseNotes,
            ),
            ("settings-menu-item-licenses", Command::OpenLicenses),
            ("settings-menu-item-about", Command::OpenAbout),
        ];
        for (selector, expected) in cases {
            assert!(click(cx, SETTINGS_MENU), "설정 버튼이 그려지지 않았다");
            assert!(click(cx, selector), "{selector} 줄이 그려지지 않았다");
            assert_eq!(
                commands.borrow().last().copied(),
                Some(expected),
                "{selector}"
            );
        }
        assert_eq!(commands.borrow().len(), 5);
    }

    #[gpui::test]
    fn 받는_중에는_배지와_업데이트_항목이_눌리지_않는다(
        cx: &mut TestAppContext,
    ) {
        let downloading = UpdateBadge {
            visible: true,
            downloading: true,
            percent: Some(42),
            ..installed()
        };
        let (commands, _, cx) = open(cx, downloading);
        assert!(cx.debug_bounds("update-badge-disabled").is_some());
        assert!(click(cx, UPDATE_BADGE), "배지가 그려지지 않았다");
        assert!(click(cx, SETTINGS_MENU));
        assert!(
            cx.debug_bounds("settings-menu-item-updates-disabled")
                .is_some()
        );
        assert!(click(cx, "settings-menu-item-updates"));
        assert!(commands.borrow().is_empty(), "{:?}", commands.borrow());
    }

    #[gpui::test]
    fn 새_판이_있으면_배지를_눌러_업데이트를_시작한다(cx: &mut TestAppContext) {
        let available = UpdateBadge {
            visible: true,
            ..installed()
        };
        let (commands, _, cx) = open(cx, available);
        assert!(click(cx, UPDATE_BADGE), "배지가 그려지지 않았다");
        assert_eq!(commands.borrow().as_slice(), [Command::StartUpdate]);
    }

    #[gpui::test]
    fn 새_판이_없으면_배지가_없다(cx: &mut TestAppContext) {
        let (_, _, cx) = open(cx, installed());
        assert!(cx.debug_bounds(UPDATE_BADGE).is_none());
        assert!(cx.debug_bounds(SETTINGS_MENU).is_some());
    }
}
