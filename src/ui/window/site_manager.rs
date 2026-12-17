use super::MoaWindow;
use crate::ui::site_manager::{ListAction, SiteField, SiteManagerEvent};
use crate::ui::view::site_manager::{OnSiteManager, SiteInputs, SiteViewEvent};
use gpui::{AnyElement, AppContext, Context, Entity, Subscription, Window};
use gpui_component::input::{InputEvent, InputState};
use std::collections::HashMap;
use std::rc::Rc;

const FIELDS: [SiteField; 8] = [
    SiteField::Host,
    SiteField::Port,
    SiteField::User,
    SiteField::Password,
    SiteField::KeyPath,
    SiteField::KeyPassphrase,
    SiteField::Encoding,
    SiteField::ImportPass,
];

#[derive(Default)]
pub(super) struct SiteManagerUi {
    inputs: HashMap<SiteField, (Entity<InputState>, Subscription)>,
    pub(super) insert: Option<usize>,
}

fn masked(field: SiteField) -> bool {
    matches!(
        field,
        SiteField::Password | SiteField::KeyPassphrase | SiteField::ImportPass
    )
}

impl MoaWindow {
    fn site_input(
        &mut self,
        field: SiteField,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        let text = self.app.site_manager_text(field).to_owned();
        if let Some((input, _)) = self.site_ui.inputs.get(&field) {
            let input = input.clone();
            if input.read(cx).value().as_ref() != text {
                input.update(cx, |state, cx| state.set_value(text, window, cx));
            }
            return input;
        }
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(masked(field))
                .default_value(text)
        });
        let subscription = cx.subscribe_in(&input, window, move |this, input, event, _, cx| {
            let event = match event {
                InputEvent::Change => {
                    SiteManagerEvent::Field(field, input.read(cx).value().to_string())
                }
                InputEvent::PressEnter { .. } | InputEvent::Blur if field == SiteField::Rename => {
                    SiteManagerEvent::FinishRename
                }
                _ => return,
            };
            this.site_event(event);
            cx.notify();
        });
        self.site_ui
            .inputs
            .insert(field, (input.clone(), subscription));
        input
    }

    fn site_event(&mut self, event: SiteManagerEvent) {
        let now = self.started.elapsed().as_secs_f64();
        let area = self.area();
        self.app.site_manager_event(event, area, now);
    }

    pub(super) fn site_manager_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let Some(view) = self.app.site_manager_view() else {
            self.site_ui.inputs.clear();
            self.site_ui.insert = None;
            return None;
        };
        let mut inputs: SiteInputs = FIELDS
            .into_iter()
            .map(|field| (field, self.site_input(field, window, cx)))
            .collect();
        if view.renaming {
            let input = self.site_input(SiteField::Rename, window, cx);
            if self.app.take_site_rename_focus() {
                input.update(cx, |state, cx| state.focus(window, cx));
            }
            inputs.insert(SiteField::Rename, input);
        } else {
            self.site_ui.inputs.remove(&SiteField::Rename);
        }
        if !cx.has_active_drag() {
            self.site_ui.insert = None;
        }
        let entity = cx.entity().downgrade();
        let on: OnSiteManager = Rc::new(move |event, window, cx| {
            let _ = entity.update(cx, |this, cx| this.on_site_manager(event, window, cx));
        });
        Some(crate::ui::view::site_manager::site_manager(
            &view,
            &inputs,
            self.site_ui.insert,
            on,
            cx,
        ))
    }

    fn on_site_manager(
        &mut self,
        event: SiteViewEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            SiteViewEvent::Hover(slot) => {
                if self.site_ui.insert != Some(slot) {
                    self.site_ui.insert = Some(slot);
                    cx.notify();
                }
                return;
            }
            SiteViewEvent::Drop(from) => {
                let target = self
                    .site_ui
                    .insert
                    .take()
                    .and_then(|slot| crate::ui::widgets::reorder_target(from, slot));
                if let Some(to) = target {
                    self.site_event(SiteManagerEvent::List(ListAction::Reorder(from, to)));
                }
            }
            SiteViewEvent::App(event) => self.site_event(event),
        }
        if self.app.site_manager_view().is_none() {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    pub(super) fn dismiss_site_manager(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        use crate::ui::site_manager::SiteSubDialog;
        let Some(view) = self.app.site_manager_view() else {
            return false;
        };
        let event = match view.dialog {
            Some(SiteSubDialog::Delete { .. }) => SiteManagerEvent::Delete(false),
            Some(SiteSubDialog::ImportAsk { .. }) => SiteManagerEvent::ImportPass(false),
            Some(SiteSubDialog::ImportConflict { .. }) => SiteManagerEvent::ImportConflict(None),
            None => SiteManagerEvent::Dismiss,
        };
        self.on_site_manager(SiteViewEvent::App(event), window, cx);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{click, drag_to, leak, open, wait_until};
    use super::*;
    use crate::remote::types::SiteId;
    use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext};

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

    fn open_manager(cx: &mut VisualTestContext) {
        click(cx, "sites-add");
        cx.simulate_keystrokes("up enter");
        assert!(
            cx.debug_bounds("site-manager").is_some(),
            "사이트 관리자가 뜨지 않았다"
        );
    }

    fn row(site: SiteId) -> &'static str {
        leak(format!("sm-row-{}", site.0))
    }

    fn names(view: &Entity<MoaWindow>, cx: &mut VisualTestContext) -> Vec<String> {
        view.read_with(cx, |this, _| {
            this.app
                .sites()
                .sites()
                .iter()
                .map(|record| record.name.clone())
                .collect()
        })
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

    fn type_into(cx: &mut VisualTestContext, selector: &'static str, text: &str) {
        click(cx, selector);
        cx.simulate_keystrokes("ctrl-a");
        cx.simulate_input(text);
        cx.run_until_parked();
    }

    #[gpui::test]
    fn 사이트_관리자에서_새_사이트를_만들어_저장하면_사이드바에_선다(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = open(cx);
        open_manager(cx);
        type_into(cx, "sm-field-host", "fake.invalid");
        click(cx, "sm-logon");
        click(cx, "sm-logon-1");
        click(cx, "site-manager-button-1");
        assert!(
            cx.debug_bounds("site-manager").is_none(),
            "확인 뒤에도 떠 있다"
        );
        let site = view.read_with(cx, |this, _| {
            this.app
                .sites()
                .sites()
                .iter()
                .find(|record| record.host == "fake.invalid")
                .map(|record| (record.id, record.logon))
        });
        let (site, logon) = site.expect("저장된 사이트가 없다");
        assert_eq!(logon, crate::remote::types::LogonType::Anonymous);
        assert!(
            cx.debug_bounds(leak(format!("site-row-{}", site.0)))
                .is_some(),
            "사이드바에 새 사이트가 서지 않았다"
        );
    }

    #[gpui::test]
    fn 사이트를_등록하면_토스트가_뜨고_3_2초_뒤_사라진다(
        cx: &mut TestAppContext,
    ) {
        let _guard =
            crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
        let (view, cx) = open(cx);
        open_manager(cx);
        type_into(cx, "sm-field-host", "fake.invalid");
        click(cx, "sm-logon");
        click(cx, "sm-logon-1");
        click(cx, "site-manager-button-1");
        let shown = view.update(cx, |this, _| this.app.now_for_test());
        let text = view.update(cx, |this, _| {
            this.app.toast(shown).map(|(text, _)| text.to_owned())
        });
        assert_eq!(
            text.as_deref(),
            Some("fake.invalid 등록됨 · 더블클릭하여 연결")
        );
        assert!(
            cx.debug_bounds("toast").is_some(),
            "토스트가 그려지지 않았다"
        );
        let notice = view.update(cx, |this, _| {
            this.app.notice(shown).map(|(text, _)| text.to_owned())
        });
        assert_eq!(notice, None, "상태 줄이 아니라 토스트로 알려야 한다");
        view.update(cx, |this, _| {
            assert!(this.app.toast(shown + 3.1).is_some());
            assert!(this.app.toast(shown + 3.2).is_none(), "3.2초 뒤에도 남았다");
        });
    }

    #[gpui::test]
    fn 연달아_알리면_토스트는_하나만_보인다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        view.update(cx, |this, cx| {
            this.app.show_toast_for_test("첫 알림");
            this.app.show_toast_for_test("둘째 알림");
            cx.notify();
        });
        cx.run_until_parked();
        let now = view.update(cx, |this, _| this.app.now_for_test());
        let text = view.update(cx, |this, _| this.app.toast(now).map(|(t, _)| t.to_owned()));
        assert_eq!(text.as_deref(), Some("둘째 알림"));
        assert!(cx.debug_bounds("toast").is_some());
        assert!(cx.debug_bounds("toast-1").is_none(), "토스트를 쌓지 않는다");
    }

    #[gpui::test]
    fn 사이트_관리자_연결_버튼으로_연결한다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let site = add_site(&view, cx, "배포 서버");
        open_manager(cx);
        click(cx, row(site));
        click(cx, "site-manager-button-0");
        assert!(cx.debug_bounds("site-manager").is_none());
        assert!(
            wait_until(&view, cx, |this| {
                let view = this.app.view_mut();
                let active = view.active();
                view.panel(active).is_some_and(|panel| {
                    panel.active_site() == Some(site) && panel.is_remote_connected()
                })
            }),
            "연결된 원격 탭이 서지 않았다"
        );
    }

    #[gpui::test]
    fn 목록_끌기로_사이트_차례를_바꾼다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let a = add_site(&view, cx, "가");
        add_site(&view, cx, "나");
        let c = add_site(&view, cx, "다");
        open_manager(cx);
        let from = cx.debug_bounds(row(c)).expect("다 줄").center();
        let target = cx.debug_bounds(row(a)).expect("가 줄");
        let to = gpui::point(target.center().x, target.top() + gpui::px(2.0));
        drag_to(cx, from, to, false, |cx| {
            assert!(
                cx.debug_bounds("sm-insert-line").is_some(),
                "끄는 동안 삽입 선이 없다"
            );
        });
        assert_eq!(names(&view, cx), ["다", "가", "나"]);
    }

    #[gpui::test]
    fn 임계를_못_넘은_끌기는_차례를_바꾸지_않는다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        add_site(&view, cx, "가");
        let b = add_site(&view, cx, "나");
        open_manager(cx);
        let at = cx.debug_bounds(row(b)).expect("나 줄").center();
        cx.simulate_event(gpui::MouseDownEvent {
            button: MouseButton::Left,
            position: at,
            modifiers: Modifiers::none(),
            click_count: 1,
            first_mouse: false,
        });
        let near = gpui::point(at.x, at.y - gpui::px(1.0));
        cx.simulate_mouse_move(near, MouseButton::Left, Modifiers::none());
        cx.simulate_event(gpui::MouseUpEvent {
            button: MouseButton::Left,
            position: near,
            modifiers: Modifiers::none(),
            click_count: 1,
        });
        cx.run_until_parked();
        assert_eq!(names(&view, cx), ["가", "나"]);
        assert!(
            view.read_with(cx, |this, _| this
                .app
                .site_manager_view()
                .is_some_and(|view| view.rows[1].selected)),
            "누른 줄이 골라지지 않았다"
        );
    }

    #[gpui::test]
    fn 아랫줄_버튼과_빈_자리_메뉴는_같은_조작을_같은_차례로_싣는다(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = open(cx);
        add_site(&view, cx, "배포 서버");
        open_manager(cx);
        let effect = |view: &Entity<MoaWindow>, cx: &mut VisualTestContext| {
            view.read_with(cx, |this, _| {
                (
                    this.app.sites().sites().len(),
                    this.app.site_file_log.last().cloned(),
                )
            })
        };
        let mut by_button = Vec::new();
        let mut by_menu = Vec::new();
        for index in 0..3 {
            let before = effect(&view, cx);
            click(cx, leak(format!("sm-bottom-{index}")));
            let after = effect(&view, cx);
            by_button.push((after.0 - before.0, after.1 != before.1, after.1));
            let before = effect(&view, cx);
            right_click(cx, "sm-well-empty");
            click(cx, leak(format!("sm-well-menu-{index}")));
            let after = effect(&view, cx);
            by_menu.push((after.0 - before.0, after.1.is_some(), after.1));
        }
        assert_eq!(by_button[0].0, 1, "새 사이트가 목록에 더해지지 않았다");
        assert!(matches!(
            by_button[1].2,
            Some(crate::ui::site_manager::FileRequest::Save { .. })
        ));
        assert_eq!(
            by_button[2].2,
            Some(crate::ui::site_manager::FileRequest::Open)
        );
        assert_eq!(by_button, by_menu);
    }

    #[gpui::test]
    fn 비밀번호_칸은_가려_그린다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        open_manager(cx);
        assert!(cx.debug_bounds("sm-field-password").is_some());
        let masked = view.update(cx, |this, cx| {
            [
                SiteField::Password,
                SiteField::KeyPassphrase,
                SiteField::Host,
            ]
            .map(|field| {
                this.site_ui
                    .inputs
                    .get(&field)
                    .is_some_and(|(input, _)| input.read(cx).presentation().is_masked())
            })
        });
        assert_eq!(masked, [true, true, false]);
    }

    fn export_file(
        view: &Entity<MoaWindow>,
        cx: &mut VisualTestContext,
        tag: &str,
    ) -> std::path::PathBuf {
        let path = std::env::temp_dir()
            .join(format!(
                "moa-site-manager-window-test-{}",
                std::process::id()
            ))
            .join(format!("{tag}.moasites"));
        let _ = std::fs::create_dir_all(path.parent().expect("부모 폴더"));
        view.read_with(cx, |this, _| {
            let document = crate::remote::site_export::build(this.app.sites())
                .expect("내보내기")
                .document;
            crate::remote::site_export::write_file(&path, &document).expect("파일 쓰기");
        });
        path
    }

    fn name_of(view: &Entity<MoaWindow>, cx: &mut VisualTestContext, site: SiteId) -> String {
        view.read_with(cx, |this, _| {
            this.app
                .sites()
                .get(site)
                .map(|record| record.name.clone())
                .unwrap_or_default()
        })
    }

    #[gpui::test]
    fn 가져오기에서_겹치는_사이트는_확인한_뒤에만_바꾼다(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = open(cx);
        let site = add_site(&view, cx, "옛 이름");
        let path = export_file(&view, cx, "conflict");
        view.update(cx, |this, _| this.app.sites_mut().rename(site, "지금 이름"));
        open_manager(cx);
        view.update(cx, |this, cx| {
            this.app.import_site_file(path.clone());
            cx.notify();
        });
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("site-import-conflict").is_some(),
            "묻지 않았다"
        );
        assert_eq!(name_of(&view, cx, site), "지금 이름", "묻기 전에 바꿨다");
        click(cx, "site-import-conflict-button-2");
        assert!(cx.debug_bounds("site-import-conflict").is_none());
        assert_eq!(name_of(&view, cx, site), "지금 이름", "취소했는데 바꿨다");
        view.update(cx, |this, cx| {
            this.app.import_site_file(path.clone());
            cx.notify();
        });
        cx.run_until_parked();
        click(cx, "site-import-conflict-button-0");
        assert_eq!(
            name_of(&view, cx, site),
            "옛 이름",
            "덮어쓰기를 골랐는데 그대로다"
        );
        let _ = std::fs::remove_file(&path);
    }

    #[gpui::test]
    fn 가져오기_암호_대화는_틀린_암호를_대화_안에_알린다(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = open(cx);
        add_site(&view, cx, "배포 서버");
        let path = std::env::temp_dir()
            .join(format!(
                "moa-site-manager-window-test-{}",
                std::process::id()
            ))
            .join("legacy.moasites");
        let _ = std::fs::create_dir_all(path.parent().expect("부모 폴더"));
        view.update(cx, |this, _| {
            let sites = crate::remote::site_export::build(this.app.sites())
                .expect("내보내기")
                .document
                .sites;
            let legacy =
                crate::remote::site_export::legacy_document(&sites, &[String::new()], "맞는 암호");
            crate::remote::site_export::write_file(&path, &legacy).expect("파일 쓰기");
            let first = this.app.sites().sites()[0].id;
            this.app.sites_mut().remove(first);
        });
        open_manager(cx);
        view.update(cx, |this, cx| {
            this.app.import_site_file(path.clone());
            cx.notify();
        });
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("site-import-pass").is_some(),
            "암호를 묻지 않았다"
        );
        type_into(cx, "site-import-pass-input", "틀린 암호");
        click(cx, "site-import-pass-button-0");
        assert!(
            cx.debug_bounds("site-import-pass-error").is_some(),
            "틀린 암호를 대화 안에 알리지 않았다"
        );
        type_into(cx, "site-import-pass-input", "맞는 암호");
        click(cx, "site-import-pass-button-0");
        assert!(cx.debug_bounds("site-import-pass").is_none());
        assert_eq!(names(&view, cx), ["배포 서버"]);
        let _ = std::fs::remove_file(&path);
    }

    #[gpui::test]
    fn 사이트_관리자_세_탭이_모두_그려진다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        add_site(&view, cx, "배포 서버");
        open_manager(cx);
        assert!(cx.debug_bounds("sm-general").is_some());
        for (tab, body) in [(1, "sm-transfer"), (2, "sm-charset"), (0, "sm-general")] {
            click(cx, leak(format!("sm-tab-{tab}")));
            assert!(cx.debug_bounds(body).is_some(), "{body} 가 그려지지 않았다");
        }
    }

    #[gpui::test]
    fn 버튼_두_줄은_목록_웰과_좌우가_같다(cx: &mut TestAppContext) {
        let (_view, cx) = open(cx);
        open_manager(cx);
        let well = cx.debug_bounds("sm-well").expect("목록 웰");
        for selector in ["sm-top", "sm-bottom"] {
            let grid = cx.debug_bounds(selector).expect("버튼 줄");
            assert_eq!(grid.left(), well.left(), "{selector} 왼쪽이 웰과 어긋난다");
            assert_eq!(
                grid.right(),
                well.right(),
                "{selector} 오른쪽이 웰과 어긋난다"
            );
        }
    }

    #[gpui::test]
    fn 연결된_서버의_전송_모드를_바꾸면_안내가_뜬다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let site = add_site(&view, cx, "배포 서버");
        open_manager(cx);
        click(cx, row(site));
        click(cx, "sm-tab-1");
        click(cx, "sm-mode-2");
        assert!(
            cx.debug_bounds("sm-transfer-hint").is_none(),
            "연결되지 않은 서버에 안내가 떴다"
        );
        click(cx, "site-manager-button-2");
        view.update(cx, |this, _| {
            this.app.connect_site(site);
        });
        open_manager(cx);
        click(cx, row(site));
        click(cx, "sm-tab-1");
        click(cx, "sm-mode-2");
        assert!(
            cx.debug_bounds("sm-transfer-hint").is_some(),
            "연결된 서버의 전송 모드를 바꿨는데 안내가 없다"
        );
    }

    #[gpui::test]
    fn 웰을_넘치는_사이트도_전부_자리를_갖는다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let mut last = None;
        for index in 0..30 {
            last = Some(add_site(&view, cx, &format!("사이트 {index}")));
        }
        open_manager(cx);
        let last = last.expect("마지막 사이트");
        assert!(
            cx.debug_bounds(row(last)).is_some(),
            "웰을 넘친 마지막 줄이 자리를 갖지 않았다"
        );
        let well = cx.debug_bounds("sm-well").expect("목록 웰");
        let top = cx.debug_bounds("sm-top").expect("버튼 줄");
        assert!(well.bottom() <= top.top(), "목록이 버튼 줄을 덮었다");
    }

    #[gpui::test]
    fn 편집기_밖을_누르면_이름이_확정된다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let site = add_site(&view, cx, "배포 서버");
        click(cx, "sites-add");
        click(cx, "connect-menu-manager");
        assert!(
            cx.debug_bounds("site-manager").is_some(),
            "메뉴의 사이트 관리자 줄을 눌러도 관리자가 뜨지 않았다"
        );
        double_click(cx, row(site));
        assert!(
            cx.debug_bounds("sm-rename").is_some(),
            "이름 편집기가 뜨지 않았다"
        );
        cx.simulate_keystrokes("ctrl-a");
        cx.simulate_input("스테이징");
        cx.run_until_parked();
        assert_eq!(
            names(&view, cx),
            ["배포 서버"],
            "편집기가 막 떴을 뿐인데 확정됐다"
        );
        assert_eq!(
            view.read_with(cx, |this, _| this
                .app
                .site_manager_text(SiteField::Rename)
                .to_owned()),
            "스테이징",
            "편집기에 적은 글자가 초안에 닿지 않았다"
        );
        click(cx, "sm-field-host");
        assert_eq!(names(&view, cx), ["스테이징"]);
        assert!(cx.debug_bounds("sm-rename").is_none());
    }
}
