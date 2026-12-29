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
const NAME_DIALOG_WIDTH: f32 = 380.0;
const CHMOD_DIALOG_WIDTH: f32 = 420.0;
const LIST_DIALOG_WIDTH: f32 = 460.0;
const LIST_MAX: usize = 8;

type OpenMenu = (
    gpui::Entity<gpui_component::menu::PopupMenu>,
    gpui::Point<gpui::Pixels>,
    gpui::Subscription,
);

#[derive(Default)]
pub(super) struct RemoteUi {
    pub(super) pending_menu: Option<(PanelId, crate::ui::geom::Point)>,
    menu: Option<OpenMenu>,
    name_input: Option<gpui::Entity<gpui_component::input::InputState>>,
    octal_input: Option<(
        gpui::Entity<gpui_component::input::InputState>,
        gpui::Subscription,
    )>,
}

fn action_key(action: &crate::ui::remote_menu::RemoteMenuAction) -> String {
    format!("remote-menu-{action:?}").to_lowercase()
}

fn path_lines(paths: &[String]) -> impl Iterator<Item = gpui::Div> + '_ {
    paths
        .iter()
        .take(LIST_MAX)
        .map(|path| div().truncate().child(path.clone()))
        .chain((paths.len() > LIST_MAX).then(|| div().child("…")))
}

impl MoaWindow {
    pub(super) fn remote_menu_overlay(
        &mut self,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        use gpui::Focusable;
        if let Some((id, at)) = self.remote.pending_menu.take()
            && let Some((rows, targets)) = self.app.remote_menu(id)
        {
            let entity = cx.entity().downgrade();
            let menu = gpui_component::menu::PopupMenu::build(window, cx, move |mut menu, _, _| {
                for row in rows {
                    if row.separator_before {
                        menu = menu.separator();
                    }
                    let (entity, targets, action) =
                        (entity.clone(), targets.clone(), row.action.clone());
                    menu = menu.item(crate::ui::view::popup::menu_item(
                        action_key(&row.action),
                        row.label,
                        "",
                        row.enabled,
                        move |_, _, cx| {
                            let _ = entity.update(cx, |this, cx| {
                                this.remote.menu = None;
                                this.app
                                    .pick_remote_menu(id, action.clone(), targets.clone());
                                cx.notify();
                            });
                        },
                    ));
                }
                menu
            });
            let subscription = cx.subscribe(&menu, |this, _, _: &gpui::DismissEvent, cx| {
                this.remote.menu = None;
                cx.notify();
            });
            window.focus(&menu.focus_handle(cx), cx);
            let at = gpui::point(gpui::px(at.x), gpui::px(at.y));
            self.remote.menu = Some((menu, at, subscription));
        }
        let (menu, at, _) = self.remote.menu.as_ref()?;
        Some(
            gpui::deferred(
                gpui::anchored().position(*at).child(
                    div()
                        .debug_selector(|| "remote-menu".into())
                        .child(menu.clone()),
                ),
            )
            .into_any_element(),
        )
    }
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

    fn ops_dialog(
        &mut self,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        use crate::ui::app::RemoteDialogView;
        use gpui::AppContext;
        use gpui_component::input::{Input, InputEvent, InputState};
        let Some(view) = self.app.remote_dialog_view() else {
            self.remote.name_input = None;
            self.remote.octal_input = None;
            return None;
        };
        let entity = cx.entity().downgrade();
        let theme = cx.theme().clone();
        match view {
            RemoteDialogView::Name {
                rename,
                initial,
                error,
            } => {
                let input = self
                    .remote
                    .name_input
                    .get_or_insert_with(|| {
                        let input = cx.new(|cx| InputState::new(window, cx).default_value(initial));
                        input.update(cx, |state, cx| state.focus(window, cx));
                        input
                    })
                    .clone();
                let value = input.clone();
                let buttons = [
                    ButtonSpec::strong(crate::i18n::remote_ok()),
                    ButtonSpec::plain(crate::i18n::cancel()),
                ];
                let body = div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .debug_selector(|| "remote-name-input".into())
                            .child(Input::new(&input)),
                    )
                    .children(error.map(|text| {
                        div()
                            .debug_selector(|| "remote-name-error".into())
                            .text_sm()
                            .text_color(theme.danger)
                            .child(text)
                    }))
                    .into_any_element();
                Some(modal(
                    Dialog {
                        id: "remote-name",
                        title: if rename {
                            crate::i18n::rename()
                        } else {
                            crate::i18n::menu_new_folder()
                        }
                        .into(),
                        width: NAME_DIALOG_WIDTH,
                        buttons: &buttons,
                    },
                    body,
                    Rc::new(move |event, _, cx| {
                        let text = value.read(cx).value().to_string();
                        let _ = entity.update(cx, |this, cx| {
                            if event == DialogEvent::Button(0) {
                                this.app.submit_remote_name(&text);
                            } else {
                                this.app.cancel_remote_dialog();
                            }
                            if this.app.remote_dialog_view().is_none() {
                                this.remote.name_input = None;
                            }
                            cx.notify();
                        });
                    }),
                    cx,
                ))
            }
            RemoteDialogView::Chmod { permissions, octal } => {
                let (octal_input, _) = self.remote.octal_input.get_or_insert_with(|| {
                    let input =
                        cx.new(|cx| InputState::new(window, cx).default_value(octal.clone()));
                    let subscription = cx.subscribe(&input, |this, input, event, cx| {
                        if matches!(event, InputEvent::Change) {
                            let text = input.read(cx).value().to_string();
                            this.app.set_remote_octal(&text);
                            cx.notify();
                        }
                    });
                    (input, subscription)
                });
                let octal_input = octal_input.clone();
                if octal_input.read(cx).value().as_ref() != octal.as_str() {
                    octal_input.update(cx, |state, cx| state.set_value(octal.clone(), window, cx));
                }
                let groups = [
                    crate::i18n::remote_owner(),
                    crate::i18n::remote_group(),
                    crate::i18n::remote_others(),
                ];
                let bits = [
                    crate::i18n::remote_read(),
                    crate::i18n::remote_write(),
                    crate::i18n::remote_execute(),
                ];
                let grid = groups.iter().enumerate().map(|(group, name)| {
                    let row = bits.iter().enumerate().map(|(bit, label)| {
                        let entity = entity.clone();
                        let id = format!("chmod-{group}-{bit}");
                        div()
                            .debug_selector({
                                let id = id.clone();
                                move || id
                            })
                            .child(
                                gpui_component::checkbox::Checkbox::new(gpui::ElementId::Name(
                                    id.into(),
                                ))
                                .label(*label)
                                .checked(permissions.bits[group][bit])
                                .on_click(
                                    move |checked, _, cx| {
                                        let checked = *checked;
                                        let _ = entity.update(cx, |this, cx| {
                                            let mut next = permissions;
                                            next.bits[group][bit] = checked;
                                            this.app.set_remote_permissions(next);
                                            cx.notify();
                                        });
                                    },
                                ),
                            )
                    });
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .w(gpui::px(72.0))
                                .text_color(theme.muted_foreground)
                                .child(*name),
                        )
                        .children(row)
                });
                let buttons = [
                    ButtonSpec::strong(crate::i18n::remote_apply()),
                    ButtonSpec::plain(crate::i18n::cancel()),
                ];
                let body = div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .text_sm()
                    .children(grid)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(crate::i18n::remote_chmod_octal())
                            .child(
                                div()
                                    .debug_selector(|| "chmod-octal".into())
                                    .w(gpui::px(80.0))
                                    .child(Input::new(&octal_input)),
                            ),
                    )
                    .into_any_element();
                Some(modal(
                    Dialog {
                        id: "remote-chmod",
                        title: crate::i18n::remote_chmod_title().into(),
                        width: CHMOD_DIALOG_WIDTH,
                        buttons: &buttons,
                    },
                    body,
                    Rc::new(move |event, _, cx| {
                        let _ = entity.update(cx, |this, cx| {
                            if event == DialogEvent::Button(0) {
                                this.app.submit_remote_chmod();
                            } else {
                                this.app.cancel_remote_dialog();
                            }
                            this.remote.octal_input = None;
                            cx.notify();
                        });
                    }),
                    cx,
                ))
            }
            RemoteDialogView::Delete { paths, has_folder } => {
                let buttons = [
                    ButtonSpec::strong(crate::i18n::delete()),
                    ButtonSpec::plain(crate::i18n::cancel()),
                ];
                let body = div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .text_sm()
                    .child(crate::i18n::dynamic::remote_delete_count(paths.len()))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .text_color(theme.muted_foreground)
                            .children(path_lines(&paths)),
                    )
                    .children(has_folder.then(crate::i18n::remote_delete_folder_contents))
                    .child(
                        div()
                            .text_color(theme.danger)
                            .child(crate::i18n::remote_delete_irreversible()),
                    )
                    .into_any_element();
                Some(modal(
                    Dialog {
                        id: "remote-delete",
                        title: crate::i18n::remote_delete_title().into(),
                        width: LIST_DIALOG_WIDTH,
                        buttons: &buttons,
                    },
                    body,
                    Rc::new(move |event, _, cx| {
                        let _ = entity.update(cx, |this, cx| {
                            if event == DialogEvent::Button(0) {
                                this.app.confirm_remote_delete();
                            } else {
                                this.app.cancel_remote_dialog();
                            }
                            cx.notify();
                        });
                    }),
                    cx,
                ))
            }
        }
    }

    fn conflict_dialog(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        use crate::ui::list_common::ConflictChoice;
        let names = self.app.conflict_prompt()?;
        let entity = cx.entity().downgrade();
        let theme = cx.theme();
        let buttons = [
            ButtonSpec::strong(crate::i18n::conflict_overwrite()),
            ButtonSpec::plain(crate::i18n::conflict_skip()),
            ButtonSpec::plain(crate::i18n::cancel()),
        ];
        let lines: Vec<String> = names
            .iter()
            .map(|(name, is_dir)| {
                if *is_dir {
                    format!("{name} {}", crate::i18n::conflict_folder_mark())
                } else {
                    name.clone()
                }
            })
            .collect();
        let body = div()
            .flex()
            .flex_col()
            .gap_1()
            .text_sm()
            .child(crate::i18n::dynamic::conflict_count(names.len()))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .text_color(theme.muted_foreground)
                    .children(path_lines(&lines)),
            )
            .child(
                div()
                    .text_color(theme.danger)
                    .child(crate::i18n::conflict_irreversible()),
            )
            .into_any_element();
        Some(modal(
            Dialog {
                id: "conflict",
                title: crate::i18n::conflict_title().into(),
                width: LIST_DIALOG_WIDTH,
                buttons: &buttons,
            },
            body,
            Rc::new(move |event, _, cx| {
                let choice = match event {
                    DialogEvent::Button(0) => Some(ConflictChoice::Overwrite),
                    DialogEvent::Button(1) => Some(ConflictChoice::Skip),
                    DialogEvent::Button(_) | DialogEvent::Dismiss => None,
                };
                let _ = entity.update(cx, |this, cx| {
                    this.app.answer_conflict(choice);
                    cx.notify();
                });
            }),
            cx,
        ))
    }

    pub(super) fn remote_dialogs(
        &mut self,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if let Some(dialog) = self.hostkey_dialog(cx) {
            return Some(dialog);
        }
        if let Some(dialog) = self.conflict_dialog(cx) {
            return Some(dialog);
        }
        if let Some(dialog) = self.ops_dialog(window, cx) {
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
    fn 사이트를_지우면_토스트로_알린다(cx: &mut TestAppContext) {
        let _guard =
            crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
        let (view, cx) = open(cx);
        let site = add_site(&view, cx, "배포 서버");
        right_click(cx, leak(format!("site-row-{}", site.0)));
        click(cx, "site-menu-delete");
        let (toast, notice) = view.update(cx, |this, _| {
            let now = this.app.now_for_test();
            (
                this.app.toast(now).map(|(text, _)| text.to_owned()),
                this.app.notice(now).map(|(text, _)| text.to_owned()),
            )
        });
        assert_eq!(
            toast.as_deref(),
            Some(crate::i18n::dynamic::site_removed("배포 서버").as_str())
        );
        assert_eq!(notice, None, "상태 줄 알림이 아니라 토스트로 알려야 한다");
        assert!(
            cx.debug_bounds("toast").is_some(),
            "토스트가 그려지지 않았다"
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
    fn 연결_줄은_워크스페이스_카드와_같은_폭과_간격으로_선다(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = open(cx);
        let first = add_site(&view, cx, "배포 서버");
        let second = add_site(&view, cx, "백업 서버");
        let card = cx.debug_bounds("workspace-0").expect("워크스페이스 카드");
        let first = cx
            .debug_bounds(leak(format!("site-row-{}", first.0)))
            .expect("첫 줄");
        let second = cx
            .debug_bounds(leak(format!("site-row-{}", second.0)))
            .expect("둘째 줄");
        assert_eq!(second.top() - first.bottom(), gpui::px(4.0));
        assert_eq!((first.left(), first.right()), (card.left(), card.right()));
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
        assert!(
            wait_until(&view, cx, |this| {
                let id = this.app.view_mut().active();
                this.app
                    .view_mut()
                    .panel(id)
                    .is_some_and(|panel| !panel.is_loading())
            }),
            "원격 목록을 다 읽지 못했다"
        );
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

    struct Scratch(std::path::PathBuf);

    impl Scratch {
        fn new(tag: &str, files: &[&str]) -> Self {
            let root = std::env::temp_dir().join(format!("moa-r-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).expect("시험 폴더");
            for name in files {
                std::fs::write(root.join(name), b"x").expect("시험 파일");
            }
            Self(root)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn connect_beside_local(
        view: &Entity<MoaWindow>,
        cx: &mut VisualTestContext,
        local: &std::path::Path,
    ) -> (PanelId, PanelId) {
        let left = active_panel(view, cx);
        let repaint = view.read_with(cx, |this, _| this.repaint.clone());
        view.update(cx, |this, _| {
            if let Some(panel) = this.app.view_mut().panel_mut(left) {
                panel.navigate_to(local.to_path_buf(), &repaint);
            }
        });
        connect(view, cx);
        let right = active_panel(view, cx);
        assert!(wait_until(view, cx, |this| {
            let view = this.app.view_mut();
            view.panel(right)
                .is_some_and(|panel| panel.list().len() >= 5)
                && view
                    .panel(left)
                    .is_some_and(|panel| !panel.list().is_empty())
        }));
        (left, right)
    }

    fn row_of(
        view: &Entity<MoaWindow>,
        cx: &mut VisualTestContext,
        panel: PanelId,
        name: &str,
    ) -> &'static str {
        let index = view.update(cx, |this, _| {
            let list = this.app.view_mut().panel(panel)?.list();
            (0..list.len()).find(|&index| {
                list.row_view(index, &[crate::ui::list_details::ColumnKind::Name])
                    .is_some_and(|row| row.cells.first().is_some_and(|cell| cell == name))
            })
        });
        let index = index.unwrap_or_else(|| panic!("{name} 줄이 없다"));
        leak(format!("pane-{}-row-{index}", panel.0))
    }

    fn bounds_in(
        cx: &mut VisualTestContext,
        pane: PanelId,
        row: &str,
    ) -> gpui::Bounds<gpui::Pixels> {
        let pane = cx
            .debug_bounds(leak(format!("pane-{}", pane.0)))
            .expect("패널");
        let index = row.rsplit('-').next().unwrap_or_default();
        let bounds = cx.debug_bounds(leak(format!("row-{index}"))).expect("줄");
        if pane.contains(&bounds.center()) {
            bounds
        } else {
            let shift = pane.origin.x - bounds.origin.x;
            gpui::Bounds {
                origin: gpui::point(bounds.origin.x + shift, bounds.origin.y),
                size: bounds.size,
            }
        }
    }

    fn row_center(
        view: &Entity<MoaWindow>,
        cx: &mut VisualTestContext,
        panel: PanelId,
        name: &str,
    ) -> gpui::Point<gpui::Pixels> {
        let row = row_of(view, cx, panel, name);
        bounds_in(cx, panel, row).center()
    }

    fn queue_len(view: &Entity<MoaWindow>, cx: &mut VisualTestContext) -> usize {
        view.read_with(cx, |this, _| this.app.queue_len())
    }

    #[gpui::test]
    fn 원격_줄_우클릭은_원격_메뉴를_연다(cx: &mut TestAppContext) {
        let local = Scratch::new("menu", &[]);
        let (view, cx) = open(cx);
        let (_, right) = connect_beside_local(&view, cx, &local.0);
        let row = row_of(&view, cx, right, "readme.txt");
        let at = bounds_in(cx, right, row).center();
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
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("remote-menu").is_some(),
            "원격 메뉴가 뜨지 않았다"
        );
        assert!(cx.debug_bounds("remote-menu-newfolder").is_some());
        assert!(cx.debug_bounds("remote-menu-delete").is_some());
    }

    fn open_menu_on(
        cx: &mut VisualTestContext,
        view: &Entity<MoaWindow>,
        at: gpui::Point<gpui::Pixels>,
    ) {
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
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
    }

    fn selected(
        view: &Entity<MoaWindow>,
        cx: &mut VisualTestContext,
        panel: PanelId,
    ) -> Vec<String> {
        view.update(cx, |this, _| {
            let state = this.app.view_mut().panel(panel)?;
            let dir = state.remote_dir()?;
            Some(
                state
                    .list()
                    .selected_remote(&dir)
                    .into_iter()
                    .map(|item| item.path.as_str().to_owned())
                    .collect(),
            )
        })
        .unwrap_or_default()
    }

    #[gpui::test]
    fn 원격_목록에서_선택_밖_줄을_우클릭하면_그_줄만_고른다(
        cx: &mut TestAppContext,
    ) {
        let local = Scratch::new("pick", &[]);
        let (view, cx) = open(cx);
        let (_, right) = connect_beside_local(&view, cx, &local.0);
        let first = row_center(&view, cx, right, "data.bin");
        cx.simulate_click(first, Modifiers::none());
        cx.run_until_parked();
        let other = row_center(&view, cx, right, "readme.txt");
        open_menu_on(cx, &view, other);
        assert_eq!(selected(&view, cx, right), vec!["/readme.txt".to_owned()]);
    }

    #[gpui::test]
    fn 원격_메뉴_조작은_고른_줄_전부를_싣는다(cx: &mut TestAppContext) {
        let local = Scratch::new("all", &[]);
        let (view, cx) = open(cx);
        let (_, right) = connect_beside_local(&view, cx, &local.0);
        let a = row_center(&view, cx, right, "data.bin");
        let b = row_center(&view, cx, right, "readme.txt");
        cx.simulate_click(a, Modifiers::none());
        cx.simulate_click(b, Modifiers::control());
        cx.run_until_parked();
        open_menu_on(cx, &view, b);
        click(cx, "remote-menu-delete");
        let paths = view.read_with(cx, |this, _| match this.app.remote_dialog_view() {
            Some(crate::ui::app::RemoteDialogView::Delete { paths, .. }) => paths,
            _ => Vec::new(),
        });
        assert_eq!(paths.len(), 2, "{paths:?}");
    }

    #[gpui::test]
    fn 원격_줄_우클릭은_셸_워커를_부르지_않는다(cx: &mut TestAppContext) {
        let local = Scratch::new("shell", &[]);
        let (view, cx) = open(cx);
        let (_, right) = connect_beside_local(&view, cx, &local.0);
        let at = row_center(&view, cx, right, "data.bin");
        open_menu_on(cx, &view, at);
        assert!(view.read_with(cx, |this, _| !this.app.shell_menu_requested()));
    }

    #[gpui::test]
    fn 새_폴더_대화로_만든_폴더가_가짜_서버에_생긴다(cx: &mut TestAppContext) {
        let local = Scratch::new("mkdir", &[]);
        let (view, cx) = open(cx);
        let (_, right) = connect_beside_local(&view, cx, &local.0);
        let at = row_center(&view, cx, right, "data.bin");
        open_menu_on(cx, &view, at);
        click(cx, "remote-menu-newfolder");
        assert!(
            cx.debug_bounds("remote-name").is_some(),
            "이름 대화가 뜨지 않았다"
        );
        cx.simulate_input("새폴더");
        click(cx, "remote-name-button-0");
        assert!(wait_until(&view, cx, |this| {
            this.app
                .fake_server()
                .is_some_and(|server| server.calls().iter().any(|call| call == "mkdir"))
        }));
        assert!(cx.debug_bounds("remote-name").is_none());
    }

    #[gpui::test]
    fn 취소한_대화는_그_자리에서_닫힌다(cx: &mut TestAppContext) {
        let local = Scratch::new("cancel", &[]);
        let (view, cx) = open(cx);
        let (_, right) = connect_beside_local(&view, cx, &local.0);
        let at = row_center(&view, cx, right, "data.bin");
        open_menu_on(cx, &view, at);
        click(cx, "remote-menu-newfolder");
        assert!(
            cx.debug_bounds("remote-name").is_some(),
            "이름 대화가 뜨지 않았다"
        );
        click(cx, "remote-name-button-1");
        assert!(
            cx.debug_bounds("remote-name").is_none(),
            "취소했는데 대화가 남았다"
        );
        assert!(
            view.read_with(cx, |this, _| this.app.remote_dialog_view().is_none()),
            "취소한 대화가 상태에 남았다"
        );
    }

    #[gpui::test]
    fn 삭제는_확인한_뒤에만_서버에서_지운다(cx: &mut TestAppContext) {
        let local = Scratch::new("delete", &[]);
        let (view, cx) = open(cx);
        let (_, right) = connect_beside_local(&view, cx, &local.0);
        let at = row_center(&view, cx, right, "readme.txt");
        open_menu_on(cx, &view, at);
        click(cx, "remote-menu-delete");
        assert!(cx.debug_bounds("remote-delete").is_some());
        assert!(server(&view, cx).deleted().is_empty(), "확인 전에 지웠다");
        click(cx, "remote-delete-button-0");
        assert!(wait_until(&view, cx, |this| {
            this.app
                .fake_server()
                .is_some_and(|server| !server.deleted().is_empty())
        }));
    }

    #[gpui::test]
    fn 원격_메뉴_받기가_큐에_넣는다(cx: &mut TestAppContext) {
        let local = Scratch::new("download", &[]);
        let (view, cx) = open(cx);
        let (_, right) = connect_beside_local(&view, cx, &local.0);
        let at = row_center(&view, cx, right, "data.bin");
        open_menu_on(cx, &view, at);
        click(cx, "remote-menu-download");
        assert!(wait_until(&view, cx, |this| this.app.queue_len() > 0));
    }

    #[gpui::test]
    fn 원격_줄을_로컬_패널로_끌면_받기가_큐에_든다(cx: &mut TestAppContext) {
        let local = Scratch::new("drag-down", &[]);
        let (view, cx) = open(cx);
        let (left, right) = connect_beside_local(&view, cx, &local.0);
        let from = row_center(&view, cx, right, "data.bin");
        let to = cx
            .debug_bounds(leak(format!("list-area-{}", left.0)))
            .expect("왼쪽 목록")
            .center();
        super::super::tests::drag_to(cx, from, to, false, |_| {});
        assert!(wait_until(&view, cx, |this| this.app.queue_len() > 0));
    }

    #[gpui::test]
    fn 로컬_줄을_원격_패널로_끌면_올리기가_큐에_든다(cx: &mut TestAppContext) {
        let local = Scratch::new("drag-up", &["up.txt"]);
        let (view, cx) = open(cx);
        let (left, right) = connect_beside_local(&view, cx, &local.0);
        let from = row_center(&view, cx, left, "up.txt");
        let to = cx
            .debug_bounds(leak(format!("list-area-{}", right.0)))
            .expect("오른쪽 목록")
            .center();
        super::super::tests::drag_to(cx, from, to, false, |_| {});
        assert!(wait_until(&view, cx, |this| this.app.queue_len() > 0));
    }

    #[gpui::test]
    fn 로컬_메뉴의_올리기_줄이_큐에_넣는다(cx: &mut TestAppContext) {
        let local = Scratch::new("menu-up", &["up.txt"]);
        let (view, cx) = open(cx);
        let (left, _) = connect_beside_local(&view, cx, &local.0);
        view.update(cx, |this, _| {
            this.app
                .set_menu_worker(crate::fs::shell_menu_worker::ShellMenuWorker::spawn(0))
        });
        let at = row_center(&view, cx, left, "up.txt");
        open_menu_on(cx, &view, at);
        let upload = cx
            .debug_bounds("shell-menu-virtual-Upload")
            .expect("올리기 묶음 줄");
        cx.simulate_mouse_move(upload.center(), None, Modifiers::none());
        cx.run_until_parked();
        click(cx, "shell-submenu-upload-0");
        assert!(wait_until(&view, cx, |this| this.app.queue_len() > 0));
    }

    #[gpui::test]
    fn 탐색기에서_원격_패널로_떨군_경로는_올리기로_큐에_든다(
        cx: &mut TestAppContext,
    ) {
        let local = Scratch::new("os-drop", &["dropped.txt"]);
        let (view, cx) = open(cx);
        let (_, right) = connect_beside_local(&view, cx, &local.0);
        let dropped = local.0.join("dropped.txt");
        view.update(cx, |this, _| this.app.os_drop(right, vec![dropped]));
        assert!(wait_until(&view, cx, |this| this.app.queue_len() > 0));
    }

    #[gpui::test]
    fn 탐색기에서_떨군_폴더는_안쪽까지_올라가고_목록에_보인다(
        cx: &mut TestAppContext,
    ) {
        let local = Scratch::new("os-drop-folder", &[]);
        let folder = local.0.join("새폴더");
        std::fs::create_dir_all(folder.join("안쪽")).expect("폴더");
        std::fs::write(folder.join("a.txt"), b"a").expect("파일");
        std::fs::write(folder.join("안쪽").join("b.txt"), b"b").expect("파일");
        let (view, cx) = open(cx);
        let (_, right) = connect_beside_local(&view, cx, &local.0);
        let server = view
            .read_with(cx, |this, _| this.app.fake_server())
            .expect("가짜 서버");
        server.set_strict_folders(true);
        view.update(cx, |this, _| this.app.os_drop(right, vec![folder]));
        assert!(
            wait_until(&view, cx, |_| server
                .calls()
                .iter()
                .filter(|call| *call == "rename")
                .count()
                == 2),
            "폴더 안 파일이 모두 올라가지 않았다: {:?}",
            server.calls()
        );
        assert!(
            wait_until(&view, cx, |this| lists_name(this, right, "새폴더")),
            "올린 폴더가 보고 있던 목록에 나타나지 않았다"
        );
    }

    fn lists_name(this: &mut MoaWindow, panel: PanelId, name: &str) -> bool {
        this.app.view_mut().panel(panel).is_some_and(|panel| {
            let list = panel.list();
            (0..list.len()).any(|index| {
                list.row_view(index, &[crate::ui::list_details::ColumnKind::Name])
                    .is_some_and(|row| row.cells.first().is_some_and(|cell| cell == name))
            })
        })
    }

    #[gpui::test]
    fn 탐색기에서_떨군_빈_폴더도_서버에_생기고_목록에_보인다(
        cx: &mut TestAppContext,
    ) {
        let local = Scratch::new("os-drop-empty", &[]);
        let folder = local.0.join("빈것");
        std::fs::create_dir_all(folder.join("안쪽")).expect("폴더");
        let (view, cx) = open(cx);
        let (_, right) = connect_beside_local(&view, cx, &local.0);
        let server = view
            .read_with(cx, |this, _| this.app.fake_server())
            .expect("가짜 서버");
        server.set_strict_folders(true);
        view.update(cx, |this, _| this.app.os_drop(right, vec![folder]));
        assert!(
            wait_until(&view, cx, |this| lists_name(this, right, "빈것")),
            "빈 폴더가 목록에 나타나지 않았다: {:?}",
            server.calls()
        );
        let made = server.calls().iter().filter(|c| *c == "mkdir").count();
        assert_eq!(made, 2, "겉과 안쪽 폴더가 하나씩 생겨야 한다");
    }

    #[gpui::test]
    fn 같은_이름이_있으면_충돌_대화가_먼저_뜨고_취소하면_큐가_비어_있다(
        cx: &mut TestAppContext,
    ) {
        let local = Scratch::new("conflict", &["data.bin"]);
        let (view, cx) = open(cx);
        let (_, right) = connect_beside_local(&view, cx, &local.0);
        let at = row_center(&view, cx, right, "data.bin");
        open_menu_on(cx, &view, at);
        click(cx, "remote-menu-download");
        assert!(wait_until(&view, cx, |this| this
            .app
            .conflict_prompt()
            .is_some()));
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("conflict").is_some(),
            "충돌 대화가 뜨지 않았다"
        );
        assert_eq!(queue_len(&view, cx), 0, "묻기 전에 큐에 넣었다");
        click(cx, "conflict-button-2");
        assert!(cx.debug_bounds("conflict").is_none());
        assert_eq!(queue_len(&view, cx), 0, "취소했는데 큐에 들었다");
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
        assert!(wait_until(&view, cx, |this| this
            .app
            .hostkey_question()
            .is_some()));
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
        assert!(wait_until(&view, cx, |this| this
            .app
            .hostkey_question()
            .is_some()));
        click(cx, "hostkey-button-1");
        assert_eq!(
            worker.join().ok(),
            Some(crate::remote::hostkey::HostKeyDecision::Reject)
        );
    }

    #[gpui::test]
    fn 원격_폴더를_열면_그_폴더의_목록을_청한다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        connect(&view, cx);
        let panel = active_panel(&view, cx);
        assert!(wait_until(&view, cx, |this| {
            this.app
                .view_mut()
                .panel(panel)
                .is_some_and(|panel| panel.list().len() >= 5)
        }));
        let lists = |view: &Entity<MoaWindow>, cx: &mut VisualTestContext| {
            view.read_with(cx, |this, _| {
                this.app.fake_server().map_or(0, |server| {
                    server.calls().iter().filter(|c| *c == "list").count()
                })
            })
        };
        let before = lists(&view, cx);
        let at = row_center(&view, cx, panel, "docs");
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
        assert!(
            wait_until(&view, cx, |this| {
                this.app.fake_server().is_some_and(|server| {
                    server.calls().iter().filter(|c| *c == "list").count() > before
                })
            }),
            "원격 폴더를 열었는데 목록을 청하지 않았다"
        );
        assert!(lists(&view, cx) > before);
    }

    #[gpui::test]
    fn 주소창에_적은_원격_주소로_사이트를_연다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let site = add_site(&view, cx, "배포 서버");
        click(cx, "address-input-0");
        cx.simulate_keystrokes("ctrl-a");
        cx.simulate_input("ftp://fake.invalid/docs");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(
            connected_to(&view, cx, site),
            "주소창의 원격 주소로 열지 않았다"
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
