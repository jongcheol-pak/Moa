use crate::ui::app::{ExplorerApp, WindowRequest};
use crate::ui::repaint::Repaint;
use crate::ui::shell_host::ShellHost;
use crate::ui::window_start::StartRect;
use gpui::{
    AppContext, Context, IntoElement, ParentElement, Render, Styled, Subscription, Task,
    WeakEntity, Window, WindowBounds, div, prelude::FluentBuilder, px,
};
use gpui_component::ActiveTheme;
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
        MoaWindow {
            app,
            repaint,
            started: Instant::now(),
            _wake: wake,
            _subscriptions: vec![bounds, quit, closed],
        }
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
        let theme = cx.theme();
        let body = div()
            .flex_1()
            .flex()
            .flex_row()
            .when(!collapsed, |body| {
                body.child(
                    div()
                        .w(px(self.app.sidebar_width()))
                        .h_full()
                        .bg(theme.sidebar)
                        .border_r_1()
                        .border_color(theme.sidebar_border),
                )
            })
            .child(div().flex_1().h_full());
        div()
            .size_full()
            .flex()
            .flex_col()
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
