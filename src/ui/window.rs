use crate::app::layout::{PanelId, Rect as LayoutRect, SplitDir, SplitterRect};
use crate::ui::app::{ExplorerApp, WindowRequest};
use crate::ui::geom::{Key, Modifiers};
use crate::ui::menu::KeyOwner;
use crate::ui::repaint::Repaint;
use crate::ui::shell_host::ShellHost;
use crate::ui::sidebar::SidebarAction;
use crate::ui::tabs::TabAction;
use crate::ui::view::tabs::TabRow;
use crate::ui::window_start::StartRect;
use gpui::{
    AnyElement, AppContext, Bounds, Context, Entity, FocusHandle, InteractiveElement, IntoElement,
    KeyDownEvent, MouseButton, MouseMoveEvent, ParentElement, Pixels, Render, Styled, Subscription,
    Task, WeakEntity, Window, WindowBounds, canvas, div, prelude::FluentBuilder, px,
};
use gpui_component::ActiveTheme;
use gpui_component::input::{InputEvent, InputState};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

pub type WakeReceiver = async_channel::Receiver<Option<Duration>>;

/// 다시 그리기 손잡이와 그 요청을 받는 쪽 — 손잡이는 아무 스레드에서나 부를 수 있다
pub fn wake_channel() -> (Repaint, WakeReceiver) {
    let (tx, rx) = async_channel::unbounded();
    let repaint = Repaint::new(move |delay| {
        let _ = tx.try_send(delay);
    });
    (repaint, rx)
}

pub struct MoaWindow {
    app: ExplorerApp,
    repaint: Repaint,
    started: Instant,
    focus: FocusHandle,
    body: Rc<Cell<Bounds<Pixels>>>,
    drag: Option<SplitterRect>,
    rename: Option<(usize, Entity<InputState>, Subscription)>,
    _wake: Task<()>,
    _subscriptions: Vec<Subscription>,
}

impl MoaWindow {
    pub fn new(
        mut app: ExplorerApp,
        repaint: Repaint,
        wake: WakeReceiver,
        window: &mut Window,
        cx: &mut Context<MoaWindow>,
    ) -> MoaWindow {
        window.set_window_title(crate::i18n::app_name());
        app.attach_window(ShellHost::attach(window, repaint.wake()));
        let wake = cx.spawn(async move |this, cx| pump_wake(this, wake, cx).await);
        let bounds = cx.observe_window_bounds(window, |this, window, _| {
            let (rect, maximized) = observed(window);
            this.app.observe_window(rect, maximized);
        });
        let quit = cx.on_app_quit(|this, _| {
            this.app.shutdown();
            async {}
        });
        let entity = cx.entity().downgrade();
        window.on_window_should_close(cx, move |_, cx| {
            entity
                .update(cx, |this, _| this.app.close_requested())
                .unwrap_or(true)
        });
        let closed = cx.on_window_closed(|cx, _| cx.quit());
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        MoaWindow {
            app,
            repaint,
            started: Instant::now(),
            focus,
            body: Rc::default(),
            drag: None,
            rename: None,
            _wake: wake,
            _subscriptions: vec![bounds, quit, closed],
        }
    }

    fn area(&self) -> LayoutRect {
        let size = self.body.get().size;
        LayoutRect {
            x: 0,
            y: 0,
            w: f32::from(size.width).round() as i32,
            h: f32::from(size.height).round() as i32,
        }
    }

    fn on_sidebar(&mut self, action: SidebarAction, window: &mut Window, cx: &mut Context<Self>) {
        self.commit_rename(cx);
        window.focus(&self.focus, cx);
        self.app.set_key_owner(KeyOwner::Sidebar);
        let added = action == SidebarAction::Add;
        self.app.handle_sidebar(action);
        if added {
            let index = self.app.workspace_list().active_index();
            self.begin_rename(index, window, cx);
        }
        cx.notify();
    }

    fn begin_rename(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self
            .app
            .workspace_list()
            .items()
            .get(index)
            .map(|item| item.name.clone())
        else {
            return;
        };
        let input = cx.new(|cx| InputState::new(window, cx).default_value(name));
        let subscription = cx.subscribe_in(&input, window, |this, _, event, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                this.commit_rename(cx);
                if matches!(event, InputEvent::PressEnter { .. }) {
                    window.focus(&this.focus, cx);
                }
                cx.notify();
            }
        });
        input.update(cx, |state, cx| state.focus(window, cx));
        self.rename = Some((index, input, subscription));
        cx.notify();
    }

    fn commit_rename(&mut self, cx: &mut Context<Self>) {
        let Some((index, input, _)) = self.rename.take() else {
            return;
        };
        let name = input.read(cx).value().to_string();
        self.app.handle_sidebar(SidebarAction::Rename(index, name));
    }

    fn on_tab(&mut self, panel: PanelId, action: TabAction, cx: &mut Context<Self>) {
        self.app.set_key_owner(KeyOwner::FileList);
        self.app.view_mut().set_active(panel);
        let area = self.area();
        let command = match action {
            TabAction::Switch(index) => {
                let repaint = self.repaint.clone();
                if let Some(state) = self.app.view_mut().panel_mut(panel) {
                    state.switch_tab(index, &repaint);
                }
                None
            }
            TabAction::Close(index) => {
                let repaint = self.repaint.clone();
                if let Some(state) = self.app.view_mut().panel_mut(panel) {
                    state.switch_tab(index, &repaint);
                }
                Some(crate::ui::menu::Command::CloseTab)
            }
            TabAction::New => Some(crate::ui::menu::Command::NewTab),
        };
        if let Some(command) = command {
            self.app
                .apply_command(command, Some(panel), area, &self.repaint);
        }
        cx.notify();
    }

    fn on_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        if self.rename.is_some() {
            return;
        }
        let keystroke = &event.keystroke;
        let Some(key) = geom_key(&keystroke.key) else {
            return;
        };
        let mut modifiers = Modifiers::NONE;
        modifiers.ctrl = keystroke.modifiers.control;
        modifiers.shift = keystroke.modifiers.shift;
        modifiers.alt = keystroke.modifiers.alt;
        let Some(command) = crate::ui::menu::shortcut_command(modifiers, key, self.app.key_owner())
        else {
            return;
        };
        let area = self.area();
        self.app.apply_command(command, None, area, &self.repaint);
        cx.stop_propagation();
        cx.notify();
    }

    fn on_drag(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(splitter) = self.drag else {
            return;
        };
        if event.pressed_button != Some(MouseButton::Left) {
            self.drag = None;
            return;
        }
        let origin = self.body.get().origin;
        let node = splitter.node_area;
        let (start, len, at) = match splitter.dir {
            SplitDir::Horizontal => (
                node.x as f32,
                node.w,
                f32::from(event.position.x - origin.x),
            ),
            SplitDir::Vertical => (
                node.y as f32,
                node.h,
                f32::from(event.position.y - origin.y),
            ),
        };
        if len > 0 {
            self.app
                .view_mut()
                .set_ratio(splitter.node_path, (at - start) / len as f32, len);
            cx.notify();
        }
    }

    fn panes(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let area = self.area();
        let view = self.app.view_mut();
        let computed = view.layout().compute_rects(area);
        let active = view.active();
        let rows: Vec<(PanelId, Vec<crate::panel::tabs::TabSource>, usize)> = computed
            .panes
            .iter()
            .filter_map(|(id, _)| {
                let panel = view.panel(*id)?;
                let sources = panel.tabs().iter().map(|tab| tab.source.clone()).collect();
                Some((*id, sources, panel.active_tab()))
            })
            .collect();
        let entity = cx.entity().downgrade();
        let mut panes = Vec::new();
        for (id, sources, active_tab) in rows {
            let remote_active = sources.get(active_tab).is_some_and(|s| s.is_remote());
            let tabs = sources
                .iter()
                .map(|source| TabRow {
                    title: source
                        .title(source.site().and_then(|site| self.app.site_name(site)))
                        .into(),
                    remote: source.is_remote(),
                })
                .collect();
            let on_tab = {
                let entity = entity.clone();
                Rc::new(
                    move |action: TabAction, _: &mut Window, cx: &mut gpui::App| {
                        let _ = entity.update(cx, |this, cx| this.on_tab(id, action, cx));
                    },
                )
            };
            let theme = cx.theme();
            let pane = div()
                .size_full()
                .flex()
                .flex_col()
                .bg(theme.background)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        window.focus(&this.focus, cx);
                        this.app.set_key_owner(KeyOwner::FileList);
                        this.app.view_mut().set_active(id);
                        cx.notify();
                    }),
                )
                .child(crate::ui::view::tabs::tab_strip(
                    id.0, tabs, active_tab, on_tab, cx,
                ))
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .when(remote_active, |body| {
                            body.child(crate::i18n::remote_tab_unavailable())
                        }),
                )
                .into_any_element();
            panes.push((id, pane));
        }
        let splitters = computed.splitters.clone();
        let on_down = Rc::new(move |index: usize, _: &mut Window, cx: &mut gpui::App| {
            let splitter = splitters.get(index).copied();
            let _ = entity.update(cx, |this, _| this.drag = splitter);
        });
        crate::ui::view::splitter::layout(&computed, active, panes, on_down, cx)
    }

    fn apply(&self, request: WindowRequest, cx: &mut Context<MoaWindow>) {
        match request {
            WindowRequest::Hide => {
                if let Some(shell) = self.app.shell() {
                    shell.set_visible(false);
                }
            }
            WindowRequest::Show => {}
            WindowRequest::Quit => cx.quit(),
        }
    }
}

impl Render for MoaWindow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<MoaWindow>) -> impl IntoElement {
        let now = self.started.elapsed().as_secs_f64();
        self.app.logic(now, &self.repaint);
        for request in self.app.window_chores(now) {
            self.apply(request, cx);
        }
        self.app.finish_frame();
        let collapsed = self.app.sidebar_collapsed();
        let entity = cx.entity().downgrade();
        let sidebar = (!collapsed).then(|| {
            let on_action = {
                let entity = entity.clone();
                Rc::new(
                    move |action: SidebarAction, window: &mut Window, cx: &mut gpui::App| {
                        let _ = entity.update(cx, |this, cx| this.on_sidebar(action, window, cx));
                    },
                )
            };
            let on_rename = {
                let entity = entity.clone();
                Rc::new(
                    move |index: usize, window: &mut Window, cx: &mut gpui::App| {
                        let _ = entity.update(cx, |this, cx| {
                            this.app.set_key_owner(KeyOwner::Sidebar);
                            this.begin_rename(index, window, cx);
                        });
                    },
                )
            };
            crate::ui::view::sidebar::sidebar(
                self.app.workspace_list(),
                self.app.sidebar_width(),
                self.rename
                    .as_ref()
                    .map(|(index, input, _)| (*index, input.clone())),
                on_action,
                on_rename,
                cx,
            )
        });
        let panes = self.panes(cx);
        let store = self.body.clone();
        let body = div().flex_1().flex().flex_row().children(sidebar).child(
            div()
                .flex_1()
                .h_full()
                .relative()
                .child(
                    canvas(move |bounds, _, _| store.set(bounds), |_, _, _, _| {})
                        .absolute()
                        .size_full(),
                )
                .child(panes),
        );
        let theme = cx.theme();
        div()
            .size_full()
            .flex()
            .flex_col()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| this.on_key(event, cx)))
            .on_mouse_move(
                cx.listener(|this, event: &MouseMoveEvent, _, cx| this.on_drag(event, cx)),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.drag = None),
            )
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(crate::ui::view::titlebar::titlebar(
                self.app.active_workspace_name().to_owned().into(),
                collapsed,
                cx.listener(|this, _, _, cx| {
                    this.app.toggle_sidebar();
                    cx.notify();
                }),
            ))
            .child(body)
    }
}

fn observed(window: &Window) -> (Option<StartRect>, bool) {
    let bounds = match window.window_bounds() {
        WindowBounds::Windowed(bounds) => Some(bounds),
        WindowBounds::Maximized(_) | WindowBounds::Fullscreen(_) => None,
    };
    let rect = bounds.map(|bounds| StartRect {
        x: f32::from(bounds.origin.x).round() as i32,
        y: f32::from(bounds.origin.y).round() as i32,
        w: f32::from(bounds.size.width).round() as i32,
        h: f32::from(bounds.size.height).round() as i32,
    });
    (rect, window.is_maximized())
}

fn geom_key(key: &str) -> Option<Key> {
    Some(match key {
        "down" => Key::ArrowDown,
        "left" => Key::ArrowLeft,
        "right" => Key::ArrowRight,
        "up" => Key::ArrowUp,
        "b" => Key::B,
        "\\" => Key::Backslash,
        "c" => Key::C,
        "delete" => Key::Delete,
        "f2" => Key::F2,
        "f5" => Key::F5,
        "n" => Key::N,
        "p" => Key::P,
        "space" => Key::Space,
        "t" => Key::T,
        "v" => Key::V,
        "w" => Key::W,
        "x" => Key::X,
        "z" => Key::Z,
        _ => return None,
    })
}

async fn pump_wake(this: WeakEntity<MoaWindow>, wake: WakeReceiver, cx: &mut gpui::AsyncApp) {
    let pending: Rc<Cell<Option<Instant>>> = Rc::default();
    while let Ok(delay) = wake.recv().await {
        let Some(delay) = delay else {
            if this.update(cx, |_, cx| cx.notify()).is_err() {
                return;
            }
            continue;
        };
        let at = Instant::now() + delay;
        if pending.get().is_some_and(|earlier| earlier <= at) {
            continue;
        }
        pending.set(Some(at));
        let pending = pending.clone();
        let this = this.clone();
        let timer = cx.background_executor().timer(delay);
        cx.spawn(async move |cx| {
            timer.await;
            if pending.get() == Some(at) {
                pending.set(None);
                let _ = this.update(cx, |_, cx| cx.notify());
            }
        })
        .detach();
    }
}

/// 저장된 창 상태로 띄울 자리 — 화면 밖이면 안으로 끌어오고, 최대화면 그 상태로 연다 (FR-11)
pub fn start_bounds(app: &ExplorerApp) -> WindowBounds {
    let saved = app.window_state();
    let fixed = crate::ui::window_start::rescue_offscreen(saved);
    let mut state = saved.clone();
    if let Some(rect) = fixed {
        state.x = rect.x;
        state.y = rect.y;
        state.w = rect.w;
        state.h = rect.h;
    }
    let rect =
        crate::ui::window_start::start_rect(&state, crate::ui::window_start::work_area_for(&state));
    let bounds = gpui::Bounds::new(
        gpui::point(gpui::px(rect.x as f32), gpui::px(rect.y as f32)),
        gpui::size(gpui::px(rect.w as f32), gpui::px(rect.h as f32)),
    );
    if state.maximized {
        WindowBounds::Maximized(bounds)
    } else {
        WindowBounds::Windowed(bounds)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::layout::TreeShape;
    use crate::ui::app::ComStatus;
    use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext, point};

    fn open(cx: &mut TestAppContext) -> (Entity<MoaWindow>, &mut VisualTestContext) {
        cx.update(gpui_component::init);
        let (repaint, wake) = wake_channel();
        let app = ExplorerApp::new(ComStatus::Failed, None, false, &repaint);
        let (view, cx) =
            cx.add_window_view(|window, cx| MoaWindow::new(app, repaint, wake, window, cx));
        cx.run_until_parked();
        (view, cx)
    }

    fn click(cx: &mut VisualTestContext, selector: &'static str) {
        let bounds = cx
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("{selector} 가 그려지지 않았다"));
        cx.simulate_click(bounds.center(), Modifiers::none());
        cx.run_until_parked();
    }

    fn panel_count(view: &Entity<MoaWindow>, cx: &mut VisualTestContext) -> usize {
        view.update(cx, |this, _| this.app.view_mut().layout().panel_count())
    }

    #[gpui::test]
    fn 워크스페이스를_더하고_고르면_활성_워크스페이스가_바뀐다(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = open(cx);
        click(cx, "sidebar-add");
        assert_eq!(
            view.read_with(cx, |this, _| this.app.workspace_list().len()),
            2
        );
        assert_eq!(
            view.read_with(cx, |this, _| this.app.workspace_list().active_index()),
            1
        );
        click(cx, "workspace-0");
        assert_eq!(
            view.read_with(cx, |this, _| this.app.workspace_list().active_index()),
            0
        );
    }

    #[gpui::test]
    fn 분할_단축키가_패널을_둘로_만든다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        assert_eq!(panel_count(&view, cx), 1);
        cx.simulate_keystrokes("ctrl-alt-right");
        cx.run_until_parked();
        assert_eq!(panel_count(&view, cx), 2);
    }

    #[gpui::test]
    fn 스플리터를_끌면_비율이_바뀐다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        cx.simulate_keystrokes("ctrl-alt-right");
        cx.run_until_parked();
        let ratio = |view: &Entity<MoaWindow>, cx: &mut VisualTestContext| {
            view.update(cx, |this, _| match this.app.view_mut().layout().shape() {
                TreeShape::Split { ratio, .. } => ratio,
                TreeShape::Leaf => f32::NAN,
            })
        };
        let before = ratio(&view, cx);
        let bounds = cx
            .debug_bounds("splitter-0")
            .expect("스플리터가 그려지지 않았다");
        let start = bounds.center();
        let end = point(start.x + gpui::px(120.0), start.y);
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        let after = ratio(&view, cx);
        assert!(after > before + 0.01, "비율 {before} → {after}");
    }

    #[gpui::test]
    fn 탭_닫기를_누르면_그_탭이_사라진다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        cx.simulate_keystrokes("ctrl-t");
        cx.run_until_parked();
        let tabs = |view: &Entity<MoaWindow>, cx: &mut VisualTestContext| {
            view.update(cx, |this, _| {
                let view = this.app.view_mut();
                let active = view.active();
                view.panel(active).map(|panel| panel.tabs().len())
            })
        };
        assert_eq!(tabs(&view, cx), Some(2));
        click(cx, "tab-close-1");
        assert_eq!(tabs(&view, cx), Some(1));
    }
}
