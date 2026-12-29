use crate::app::layout::{
    DropZone, PanelId, Rect as LayoutRect, SplitDir, SplitterRect, resolve_drop_zone,
};
use crate::ui::address_bar::NavAction;
use crate::ui::app::{ExplorerApp, TabTarget, WindowRequest};
use crate::ui::geom::{Key, Modifiers};
use crate::ui::icon_tex::IconImages;
use crate::ui::menu::KeyOwner;
use crate::ui::panel::ListArea;
use crate::ui::repaint::Repaint;
use crate::ui::shell_context_menu::ShellMenuPick;
use crate::ui::shell_host::ShellHost;
use crate::ui::sidebar::SidebarAction;
use crate::ui::tabs::TabAction;
use crate::ui::view::address_bar::{AddressEvent, OnAddress};
use crate::ui::view::file_list::{HeaderEvent, ItemView, ListEvent, OnHeader, OnList, RowDrag};
use crate::ui::view::status_bar::{OnStatus, StatusEvent, StatusLine};
use crate::ui::view::tabs::{TabDrag, TabInsert, TabRow};
use crate::ui::view::tree::{
    OnTree, TREE_PAD_TOP, TREE_ROW_HEIGHT, TREE_TITLE_HEIGHT, TREE_WIDTH, TreeEvent, TreeMenu,
    TreeRow, TreeRowKind, TreeSlice,
};
use crate::ui::view_mode::{self, Flow, GRID_SPACING, ViewMode, span};
use crate::ui::window_start::StartRect;
use gpui::{
    AnyElement, AppContext, Bounds, Context, Entity, FocusHandle, InteractiveElement, IntoElement,
    KeyDownEvent, MouseButton, MouseMoveEvent, ParentElement, Pixels, Render, Styled, Subscription,
    Task, WeakEntity, Window, WindowBounds, canvas, div,
};
use gpui::{
    ElementId, Focusable, SharedString, StatefulInteractiveElement, prelude::FluentBuilder, px,
};
use gpui_component::ActiveTheme;
use gpui_component::input::{InputEvent, InputState};
use gpui_component::scroll::Scrollbar;
use std::cell::Cell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

mod app_dialogs;
mod dock;
mod remote;
mod site_manager;
#[cfg(test)]
#[path = "window/tab_drag/tests.rs"]
mod tab_drag;

pub type WakeReceiver = async_channel::Receiver<Option<Duration>>;

const REMOVE_DIALOG_WIDTH: f32 = 380.0;

const PANE_CHROME_HEIGHT: f32 = crate::ui::view::tabs::STRIP_HEIGHT + 32.0 + 28.0;

struct HeaderDrag {
    panel: PanelId,
    kind: crate::ui::list_details::ColumnKind,
    resize: bool,
    start_x: f32,
    last_x: f32,
}

struct RowRename {
    key: (u32, u32),
    panel: PanelId,
    index: usize,
    input: Entity<InputState>,
    _subscription: Subscription,
}

#[derive(Default)]
struct ListScroll {
    rows: gpui::UniformListScrollHandle,
    columns: gpui::ScrollHandle,
    seen: String,
    mode: ViewMode,
    tree_top: Rc<Cell<Option<f32>>>,
}

type TreeLine = (PathBuf, Option<String>, usize, Option<i32>, TreeRowKind);

fn tree_visible_range(
    content_top: Option<f32>,
    total: usize,
    has_favorites: bool,
    viewport_bottom: f32,
) -> std::ops::Range<usize> {
    const OVERDRAW: usize = 10;
    let Some(top) = content_top else {
        return 0..total;
    };
    let title = if has_favorites {
        TREE_TITLE_HEIGHT
    } else {
        0.0
    };
    let first_row = top + TREE_PAD_TOP + title;
    let above = (-first_row / TREE_ROW_HEIGHT).floor().max(0.0) as usize;
    let through = ((viewport_bottom - first_row) / TREE_ROW_HEIGHT)
        .ceil()
        .max(0.0) as usize;
    let start = above.saturating_sub(OVERDRAW).min(total);
    let end = through.saturating_add(OVERDRAW).clamp(start, total);
    start..end
}

fn tab_target(panel: PanelId, zone: DropZone) -> TabTarget {
    use crate::ui::menu::SplitTo;
    match zone {
        DropZone::Center => TabTarget::Into(panel),
        DropZone::Left => TabTarget::Split(panel, SplitTo::Left),
        DropZone::Right => TabTarget::Split(panel, SplitTo::Right),
        DropZone::Up => TabTarget::Split(panel, SplitTo::Up),
        DropZone::Down => TabTarget::Split(panel, SplitTo::Down),
    }
}

fn scrollbar_layer(bar: Scrollbar, top: f32) -> gpui::Div {
    div()
        .absolute()
        .top(px(top))
        .left_0()
        .right_0()
        .bottom_0()
        .child(bar.viewport_from_layout())
}

/// 다시 그리기 손잡이와 그 요청을 받는 쪽 — 손잡이는 아무 스레드에서나 부를 수 있다
pub fn wake_channel() -> (Repaint, WakeReceiver) {
    let (tx, rx) = async_channel::unbounded();
    let repaint = Repaint::new(move |delay| {
        let _ = tx.try_send(delay);
    });
    (repaint, rx)
}

#[cfg(test)]
type ModalRunner = Rc<
    dyn Fn(
        crate::ui::app::shell_menu::ModalJob,
        &mut gpui::AsyncApp,
    ) -> crate::ui::app::shell_menu::ModalDone,
>;

pub struct MoaWindow {
    app: ExplorerApp,
    repaint: Repaint,
    started: Instant,
    last_render: Option<Instant>,
    wheel_steps: view_mode::WheelSteps,
    focus: FocusHandle,
    body: Rc<Cell<Bounds<Pixels>>>,
    drag: Option<SplitterRect>,
    header: Option<HeaderDrag>,
    rename: Option<(usize, Entity<InputState>, Subscription)>,
    row_rename: Option<RowRename>,
    address_inputs: HashMap<(u32, u32), (Entity<InputState>, Subscription)>,
    filter_inputs: HashMap<(u32, u32), (Entity<InputState>, Subscription)>,
    address_editing: Option<(u32, u32)>,
    list_scrolls: HashMap<(u32, u32), ListScroll>,
    icon_images: IconImages,
    menu_bounds: Vec<Bounds<Pixels>>,
    drop_hover: Option<PanelId>,
    tab_drop: Option<(PanelId, DropZone, LayoutRect)>,
    tab_insert: Option<(PanelId, usize)>,
    fav_insert: Option<usize>,
    ws_insert: Option<usize>,
    bulk_inputs: Vec<(
        crate::ui::bulk_rename_dialog::BulkField,
        Entity<InputState>,
        Subscription,
    )>,
    palette_input: Option<(Entity<InputState>, Subscription)>,
    preview_drag: Option<(f32, f32)>,
    remote: remote::RemoteUi,
    site_ui: site_manager::SiteManagerUi,
    dock_ui: dock::DockUi,
    #[cfg(test)]
    app_ui: app_dialogs::AppDialogsUi,
    #[cfg(test)]
    modal_runner: Option<ModalRunner>,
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
                .update(cx, |this, _| {
                    let close = this.app.close_requested();
                    if close {
                        this.app.shutdown();
                    }
                    close
                })
                .unwrap_or(true)
        });
        let closed = cx.on_window_closed(|cx, _| cx.quit());
        let focus = cx.focus_handle();
        let icon_wake = repaint.wake();
        window.focus(&focus, cx);
        MoaWindow {
            app,
            repaint,
            started: Instant::now(),
            last_render: None,
            wheel_steps: view_mode::WheelSteps::default(),
            focus,
            body: Rc::default(),
            drag: None,
            header: None,
            rename: None,
            row_rename: None,
            address_inputs: HashMap::new(),
            filter_inputs: HashMap::new(),
            address_editing: None,
            list_scrolls: HashMap::new(),
            icon_images: IconImages::new(icon_wake),
            menu_bounds: Vec::new(),
            drop_hover: None,
            tab_drop: None,
            tab_insert: None,
            fav_insert: None,
            ws_insert: None,
            bulk_inputs: Vec::new(),
            palette_input: None,
            remote: remote::RemoteUi::default(),
            site_ui: site_manager::SiteManagerUi::default(),
            dock_ui: dock::DockUi::default(),
            #[cfg(test)]
            app_ui: app_dialogs::AppDialogsUi::default(),
            #[cfg(test)]
            modal_runner: None,
            preview_drag: None,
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
        let area = self.area();
        self.app.handle_sidebar(action, area);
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
        input.update(cx, |state, cx| {
            state.set_cursor_position(
                gpui_component::input::Position::new(0, u32::MAX),
                window,
                cx,
            )
        });
        self.rename = Some((index, input, subscription));
        cx.notify();
    }

    fn commit_rename(&mut self, cx: &mut Context<Self>) {
        let Some((index, input, _)) = self.rename.take() else {
            return;
        };
        let name = input.read(cx).value().to_string();
        let area = self.area();
        self.app
            .handle_sidebar(SidebarAction::Rename(index, name), area);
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
            TabAction::OpenSite(site) => {
                self.app.open_site_in_tab(site, panel);
                None
            }
        };
        if let Some(command) = command {
            self.app
                .apply_command(command, Some(panel), area, &self.repaint);
        }
        cx.notify();
    }

    fn on_panel_command(
        &mut self,
        panel: PanelId,
        command: crate::ui::menu::Command,
        cx: &mut Context<Self>,
    ) {
        self.app.view_mut().set_active(panel);
        let area = self.area();
        self.app
            .apply_command(command, Some(panel), area, &self.repaint);
        cx.notify();
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.rename.is_some() || !self.focus.is_focused(window) {
            return;
        }
        let keystroke = &event.keystroke;
        if keystroke.key == "escape" && self.dismiss_dialog(window, cx) {
            cx.stop_propagation();
            return;
        }
        if keystroke.key == "escape" && self.app.shell_menu().is_some() {
            cx.stop_propagation();
            self.app
                .shell_menu_frame(None, false, true, false, &self.repaint);
            cx.notify();
            return;
        }
        let Some(key) = geom_key(&keystroke.key) else {
            return;
        };
        let mut modifiers = Modifiers::NONE;
        modifiers.ctrl = keystroke.modifiers.control;
        modifiers.shift = keystroke.modifiers.shift;
        modifiers.alt = keystroke.modifiers.alt;
        if key == Key::F2
            && modifiers == Modifiers::NONE
            && self.app.key_owner() == KeyOwner::Sidebar
        {
            cx.stop_propagation();
            let index = self.app.workspace_list().active_index();
            self.begin_rename(index, window, cx);
            return;
        }
        let Some(command) = crate::ui::menu::shortcut_command(modifiers, key, self.app.key_owner())
        else {
            return;
        };
        cx.stop_propagation();
        let area = self.area();
        self.app.apply_command(command, None, area, &self.repaint);
        cx.notify();
    }

    fn cancel_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dismiss_dialog(window, cx) {
            return;
        }
        if self.rename.take().is_some() {
            window.focus(&self.focus, cx);
            cx.notify();
        }
        if let Some(edit) = self.row_rename.take() {
            self.app.cancel_row_rename(edit.panel);
            window.focus(&self.focus, cx);
            cx.notify();
        }
    }

    fn end_row_rename(
        &mut self,
        input: &Entity<InputState>,
        commit: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(edit) = self
            .row_rename
            .take_if(|edit| edit.input.entity_id() == input.entity_id())
        else {
            return;
        };
        if commit {
            let name = input.read(cx).value().to_string();
            self.app.commit_row_rename(edit.panel, name);
            window.focus(&self.focus, cx);
        } else {
            self.app.cancel_row_rename(edit.panel);
        }
        cx.notify();
    }

    fn row_editor(
        &mut self,
        id: PanelId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<(usize, Entity<InputState>)> {
        let key = (self.app.workspace_list().active().id.0, id.0);
        let edit = self
            .app
            .view_mut()
            .panel(id)
            .and_then(|panel| panel.list().rename_edit())
            .map(|edit| (edit.index, edit.text.clone(), edit.is_dir));
        let Some((index, text, is_dir)) = edit else {
            if self.row_rename.as_ref().is_some_and(|edit| edit.key == key) {
                self.row_rename = None;
            }
            return None;
        };
        if let Some(edit) = self.row_rename.as_mut().filter(|edit| edit.key == key) {
            edit.index = index;
            return Some((index, edit.input.clone()));
        }
        let chars = crate::ui::list_common::name_edit_range(&text, is_dir);
        let byte = |at: usize| {
            text.char_indices()
                .nth(at)
                .map(|(byte, _)| byte)
                .unwrap_or(text.len())
        };
        let selected = byte(chars.start)..byte(chars.end);
        let input = cx.new(|cx| InputState::new(window, cx).default_value(text.clone()));
        input.update(cx, |state, cx| {
            state.set_selections(vec![(selected, false)], cx);
            state.focus(window, cx);
        });
        let subscription =
            cx.subscribe_in(
                &input,
                window,
                |this, input, event, window, cx| match event {
                    InputEvent::PressEnter { .. } => this.end_row_rename(input, true, window, cx),
                    InputEvent::Blur => this.end_row_rename(input, false, window, cx),
                    _ => {}
                },
            );
        self.row_rename = Some(RowRename {
            key,
            panel: id,
            index,
            input: input.clone(),
            _subscription: subscription,
        });
        Some((index, input))
    }

    fn on_nav(&mut self, back: bool, cx: &mut Context<Self>) {
        if self.rename.is_some() {
            return;
        }
        let command = if back {
            crate::ui::menu::Command::Back
        } else {
            crate::ui::menu::Command::Forward
        };
        let area = self.area();
        self.app.apply_command(command, None, area, &self.repaint);
        cx.notify();
    }

    fn on_header(&mut self, id: PanelId, event: HeaderEvent, cx: &mut Context<Self>) {
        use crate::ui::list_details::{HeaderGesture, header_gesture};
        match event {
            HeaderEvent::Press { kind, resize, x } => {
                self.header = Some(HeaderDrag {
                    panel: id,
                    kind,
                    resize,
                    start_x: x,
                    last_x: x,
                });
            }
            HeaderEvent::Release { kind, x } => {
                let Some(drag) = self.header.take().filter(|drag| drag.panel == id) else {
                    return;
                };
                match header_gesture(drag.kind, drag.resize, x - drag.start_x, kind) {
                    HeaderGesture::Sort(kind) => {
                        return self.on_list(id, ListEvent::Sort(kind), cx);
                    }
                    HeaderGesture::Reorder(moved, target) => {
                        if let Some(panel) = self.app.view_mut().panel_mut(id) {
                            panel.list_mut().move_column(moved, target);
                        }
                    }
                    HeaderGesture::Nothing => {}
                }
            }
        }
        cx.notify();
    }

    fn on_drag(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if self.dock_drag(event, cx) {
            return;
        }
        if let Some((start_x, start_width)) = self.preview_drag {
            if event.pressed_button != Some(MouseButton::Left) {
                self.preview_drag = None;
                return;
            }
            let x = f32::from(event.position.x);
            self.app.preview_mut().set_width(start_width + start_x - x);
            cx.notify();
            return;
        }
        if let Some(header) = self.header.as_mut() {
            if event.pressed_button != Some(MouseButton::Left) {
                self.header = None;
                return;
            }
            let x = f32::from(event.position.x);
            if header.resize
                && let Some(panel) = self.app.view_mut().panel_mut(header.panel)
            {
                panel.list_mut().drag_column(header.kind, x - header.last_x);
            }
            header.last_x = x;
            cx.notify();
            return;
        }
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

    fn address_input(
        &mut self,
        id: PanelId,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        let key = (self.app.workspace_list().active().id.0, id.0);
        if let Some((input, _)) = self.address_inputs.get(&key) {
            let input = input.clone();
            if !input.read(cx).focus_handle(cx).is_focused(window) && input.read(cx).value() != text
            {
                let text = text.to_owned();
                input.update(cx, |state, cx| state.set_value(text, window, cx));
            }
            return input;
        }
        let input = cx.new(|cx| InputState::new(window, cx).default_value(text.to_owned()));
        let subscription =
            cx.subscribe_in(&input, window, move |this, input, event, window, cx| {
                match event {
                    InputEvent::Focus => this.address_editing = Some(key),
                    InputEvent::Blur => this.address_editing = None,
                    InputEvent::PressEnter { .. } => {
                        this.address_editing = None;
                        let value = input.read(cx).value().to_string();
                        let repaint = this.repaint.clone();
                        this.app.view_mut().set_active(id);
                        if let Some(panel) = this.app.view_mut().panel_mut(id) {
                            panel.submit_address(&value, &repaint);
                        }
                        window.focus(&this.focus, cx);
                    }
                    _ => {}
                }
                cx.notify();
            });
        self.address_inputs
            .insert(key, (input.clone(), subscription));
        input
    }

    fn filter_input(
        &mut self,
        id: PanelId,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        let key = (self.app.workspace_list().active().id.0, id.0);
        if let Some((input, _)) = self.filter_inputs.get(&key) {
            let input = input.clone();
            if !input.read(cx).focus_handle(cx).is_focused(window) && input.read(cx).value() != text
            {
                let text = text.to_owned();
                input.update(cx, |state, cx| state.set_value(text, window, cx));
            }
            return input;
        }
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(crate::i18n::address_filter_hint())
                .default_value(text.to_owned())
        });
        let subscription =
            cx.subscribe_in(&input, window, move |this, input, event, window, cx| {
                let repaint = this.repaint.clone();
                match event {
                    InputEvent::Change => {
                        let value = input.read(cx).value().to_string();
                        if let Some(panel) = this.app.view_mut().panel_mut(id)
                            && panel.list().filter() != value
                        {
                            panel.change_filter(&value, &repaint);
                        }
                    }
                    InputEvent::PressEnter { .. } => {
                        this.app.view_mut().set_active(id);
                        if let Some(panel) = this.app.view_mut().panel_mut(id) {
                            panel.start_search(&repaint);
                        }
                        window.focus(&this.focus, cx);
                    }
                    _ => {}
                }
                cx.notify();
            });
        self.filter_inputs
            .insert(key, (input.clone(), subscription));
        input
    }

    fn on_address(&mut self, id: PanelId, event: AddressEvent, cx: &mut Context<Self>) {
        let repaint = self.repaint.clone();
        self.app.view_mut().set_active(id);
        if let Some(panel) = self.app.view_mut().panel_mut(id) {
            panel.nav(
                match event {
                    AddressEvent::Back => NavAction::Back,
                    AddressEvent::Forward => NavAction::Forward,
                    AddressEvent::Up => NavAction::Up,
                },
                &repaint,
            );
        }
        cx.notify();
    }

    fn on_status(&mut self, id: PanelId, event: StatusEvent, cx: &mut Context<Self>) {
        if let Some(panel) = self.app.view_mut().panel_mut(id) {
            match event {
                StatusEvent::ToggleTree => panel.toggle_tree(),
                StatusEvent::PickView(mode) => panel.set_view_mode(mode),
            }
        }
        cx.notify();
    }

    fn on_ctrl_wheel(&mut self, id: PanelId, delta: gpui::ScrollDelta, cx: &mut Context<Self>) {
        let step = match delta {
            gpui::ScrollDelta::Lines(lines) => self.wheel_steps.feed_lines(lines.y),
            gpui::ScrollDelta::Pixels(pixels) => self.wheel_steps.feed_pixels(f32::from(pixels.y)),
        };
        if step == 0 {
            return;
        }
        if let Some(panel) = self.app.view_mut().panel_mut(id) {
            panel.set_view_mode(panel.view_mode().step(step > 0));
        }
        cx.notify();
    }

    fn on_tree(&mut self, id: PanelId, event: TreeEvent, cx: &mut Context<Self>) {
        let wake = self.repaint.wake();
        let repaint = self.repaint.clone();
        self.app.view_mut().set_active(id);
        if self.on_remote_tree(id, &event) {
            cx.notify();
            return;
        }
        if let Some(panel) = self.app.view_mut().panel_mut(id) {
            match event {
                TreeEvent::Favorite(action) => {
                    self.app.apply_favorite(action);
                    cx.notify();
                    return;
                }
                TreeEvent::InsertHover(slot) => {
                    if self.fav_insert != Some(slot) {
                        self.fav_insert = Some(slot);
                        cx.notify();
                    }
                    return;
                }
                TreeEvent::Reorder(from) => {
                    if let Some(to) = self
                        .fav_insert
                        .take()
                        .and_then(|slot| crate::ui::widgets::reorder_target(from, slot))
                    {
                        self.app
                            .apply_favorite(crate::app::favorites::FavoriteAction::Reorder {
                                from,
                                to,
                            });
                    }
                    cx.notify();
                    return;
                }
                TreeEvent::Toggle(path) => panel.tree_mut().toggle_local(&path, wake),
                TreeEvent::Choose(path) => {
                    panel.tree_mut().choose_local(&path);
                    panel.navigate_to(path, &repaint);
                }
            }
        }
        cx.notify();
    }

    fn on_list(&mut self, id: PanelId, event: ListEvent, cx: &mut Context<Self>) {
        let repaint = self.repaint.clone();
        self.app.set_key_owner(KeyOwner::FileList);
        self.app.view_mut().set_active(id);
        let mut menu = None;
        if let Some(panel) = self.app.view_mut().panel_mut(id) {
            match event {
                ListEvent::Sort(kind) => panel.list_mut().sort_by_column(kind),
                ListEvent::Click(index, modifiers) => panel.list_mut().click_row(index, modifiers),
                ListEvent::Open(index) => panel.open_row(index, &repaint),
                ListEvent::ClearSelection => panel.list_mut().clear_selection(),
                ListEvent::Context(index, at) => {
                    menu = panel.context_menu(index, at, &repaint);
                    if panel.is_remote() {
                        self.remote.pending_menu = Some((id, at));
                    }
                }
            }
        }
        if let Some(request) = menu {
            self.app.open_shell_menu(request);
        }
        cx.notify();
    }

    fn on_workspace_reorder(
        &mut self,
        event: crate::ui::view::sidebar::ReorderEvent,
        cx: &mut Context<Self>,
    ) {
        use crate::ui::view::sidebar::ReorderEvent;
        match event {
            ReorderEvent::Hover(slot) if self.ws_insert != Some(slot) => {
                self.ws_insert = Some(slot);
            }
            ReorderEvent::Hover(_) => return,
            ReorderEvent::Drop(from) => {
                if let Some(to) = self
                    .ws_insert
                    .take()
                    .and_then(|slot| crate::ui::widgets::reorder_target(from, slot))
                {
                    let area = self.area();
                    self.app
                        .handle_sidebar(SidebarAction::Reorder(from, to), area);
                }
            }
        }
        cx.notify();
    }

    fn sync_bulk_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use crate::ui::bulk_rename_dialog::BulkField;
        if !self.app.bulk_rename().is_open() {
            self.bulk_inputs.clear();
            return;
        }
        if !self.bulk_inputs.is_empty() {
            return;
        }
        for field in [
            BulkField::Find,
            BulkField::With,
            BulkField::Prefix,
            BulkField::Suffix,
            BulkField::Start,
            BulkField::Digits,
            BulkField::Pattern,
            BulkField::RegexWith,
        ] {
            let value = self.app.bulk_rename().field_value(field);
            let input = cx.new(|cx| InputState::new(window, cx).default_value(value));
            let subscription = cx.subscribe_in(&input, window, move |this, input, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    let value = input.read(cx).value().to_string();
                    this.app.bulk_rename_mut().set_field(field, value);
                    cx.notify();
                }
            });
            self.bulk_inputs.push((field, input, subscription));
        }
    }

    fn on_bulk(
        &mut self,
        event: crate::ui::bulk_rename_dialog::BulkEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.app.bulk_event(event);
        if !self.app.bulk_rename().is_open() {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    fn sync_palette_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.app.quick_open().is_open() {
            if self.palette_input.take().is_some() {
                window.focus(&self.focus, cx);
            }
            return;
        }
        if self.palette_input.is_some() {
            return;
        }
        let input = cx
            .new(|cx| InputState::new(window, cx).placeholder(crate::i18n::palette_placeholder()));
        let subscription = cx.subscribe_in(&input, window, |this, input, event, _, cx| {
            if matches!(event, InputEvent::Change) {
                let query = input.read(cx).value().to_string();
                this.app.palette_query(query);
                cx.notify();
            }
        });
        input.update(cx, |state, cx| state.focus(window, cx));
        self.palette_input = Some((input, subscription));
    }

    fn on_palette(
        &mut self,
        event: crate::ui::palette::PaletteEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.app.palette_event(event, &self.repaint.clone());
        self.sync_palette_input(window, cx);
        cx.notify();
    }

    fn dismiss_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        use crate::ui::dialog::DialogEvent;
        if self.app.quick_open().is_open() {
            self.on_palette(crate::ui::palette::PaletteEvent::Dismiss, window, cx);
            return true;
        }
        if self.app.bulk_rename().is_open() {
            self.on_bulk(
                crate::ui::bulk_rename_dialog::BulkEvent::Dialog(DialogEvent::Dismiss),
                window,
                cx,
            );
            return true;
        }
        if self.app.pending_remove_name().is_some() {
            self.app.answer_remove(false);
            cx.notify();
            return true;
        }
        if self.dismiss_app_dialog(window, cx) {
            return true;
        }
        self.dismiss_site_manager(window, cx)
    }

    fn dialogs(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        use crate::ui::dialog::{ButtonSpec, Dialog, DialogEvent, modal};
        self.sync_bulk_inputs(window, cx);
        self.sync_palette_input(window, cx);
        let entity = cx.entity().downgrade();
        if let Some((input, _)) = &self.palette_input {
            let on: crate::ui::palette::OnPalette = Rc::new(move |event, window, cx| {
                let _ = entity.update(cx, |this, cx| this.on_palette(event, window, cx));
            });
            return crate::ui::palette::view(self.app.quick_open(), input, on, cx);
        }
        if self.app.bulk_rename().is_open() {
            let inputs: crate::ui::bulk_rename_dialog::BulkInputs = self
                .bulk_inputs
                .iter()
                .map(|(field, input, _)| (*field, input.clone()))
                .collect();
            let on: crate::ui::bulk_rename_dialog::OnBulk = Rc::new(move |event, window, cx| {
                let _ = entity.update(cx, |this, cx| this.on_bulk(event, window, cx));
            });
            return crate::ui::bulk_rename_dialog::view(self.app.bulk_rename(), &inputs, on, cx);
        }
        if let Some(dialog) = self.remote_dialogs(window, cx) {
            return Some(dialog);
        }
        if let Some(dialog) = self.site_manager_dialog(window, cx) {
            return Some(dialog);
        }
        if let Some(dialog) = self.app_dialog(window, cx) {
            return Some(dialog);
        }
        let name = self.app.pending_remove_name()?;
        let buttons = [
            ButtonSpec::strong(crate::i18n::delete()),
            ButtonSpec::plain(crate::i18n::cancel()),
        ];
        let body = div()
            .flex()
            .flex_col()
            .gap_1()
            .text_sm()
            .child(crate::i18n::dynamic::workspace_delete_confirm(&name))
            .child(crate::i18n::app_workspace_delete_detail())
            .into_any_element();
        Some(modal(
            Dialog {
                id: "workspace-delete",
                title: crate::i18n::app_workspace_delete_title().into(),
                width: REMOVE_DIALOG_WIDTH,
                buttons: &buttons,
            },
            body,
            Rc::new(move |event, _, cx| {
                let _ = entity.update(cx, |this, cx| {
                    this.app.answer_remove(event == DialogEvent::Button(0));
                    cx.notify();
                });
            }),
            cx,
        ))
    }

    fn export_drag(&mut self, drag: &RowDrag, window: &mut Window, cx: &mut Context<Self>) {
        let Some(files) = self
            .app
            .view_mut()
            .panel(PanelId(drag.panel))
            .map(|panel| panel.drag_from(drag.index))
        else {
            return;
        };
        if self.app.begin_export(files) {
            cx.stop_active_drag(window);
            self.drop_hover = None;
            cx.notify();
        }
    }

    fn hover_tab_drop(
        &mut self,
        id: PanelId,
        event: &gpui::DragMoveEvent<TabDrag>,
        cx: &mut Context<Self>,
    ) {
        let bounds = event.bounds;
        let next = if bounds.contains(&event.event.position) {
            let rect = LayoutRect {
                x: f32::from(bounds.origin.x).round() as i32,
                y: f32::from(bounds.origin.y).round() as i32,
                w: f32::from(bounds.size.width).round() as i32,
                h: f32::from(bounds.size.height).round() as i32,
            };
            let at = event.event.position;
            let zone = resolve_drop_zone(
                rect,
                f32::from(at.x).round() as i32,
                f32::from(at.y).round() as i32,
            );
            let from = PanelId(event.drag(cx).panel);
            let area = self.area();
            self.app
                .view_mut()
                .can_move_tab(from, tab_target(id, zone), area)
                .then_some((id, zone, rect))
        } else if self.tab_drop.is_some_and(|(panel, ..)| panel == id) {
            None
        } else {
            return;
        };
        if self.tab_drop != next {
            self.tab_drop = next;
            cx.notify();
        }
    }

    fn drop_tab(&mut self, id: PanelId, drag: &TabDrag, cx: &mut Context<Self>) {
        let hovered = self.tab_drop.take();
        if let Some((panel, zone, _)) = hovered
            && panel == id
        {
            let area = self.area();
            let repaint = self.repaint.clone();
            self.app.view_mut().move_tab(
                PanelId(drag.panel),
                drag.index,
                tab_target(id, zone),
                area,
                &repaint,
            );
        }
        cx.notify();
    }

    fn hover_tab_insert(&mut self, id: PanelId, signal: TabInsert, cx: &mut Context<Self>) {
        let mine = self.tab_insert.is_some_and(|(panel, _)| panel == id);
        let next = match signal {
            TabInsert::Slot(slot) => Some((id, slot)),
            TabInsert::InStrip(_) if mine => return,
            TabInsert::InStrip(count) => Some((id, count)),
            TabInsert::Left if mine => None,
            TabInsert::Left => return,
        };
        if self.tab_insert != next {
            self.tab_insert = next;
            cx.notify();
        }
    }

    fn drop_tab_in_strip(&mut self, id: PanelId, drag: &TabDrag, cx: &mut Context<Self>) {
        let hovered = self.tab_insert.take();
        if let Some((panel, slot)) = hovered
            && panel == id
        {
            let from = PanelId(drag.panel);
            let at = if from == id && slot > drag.index {
                slot - 1
            } else {
                slot
            };
            let area = self.area();
            let repaint = self.repaint.clone();
            self.app
                .view_mut()
                .move_tab(from, drag.index, TabTarget::At(id, at), area, &repaint);
        }
        cx.notify();
    }

    fn hover_drop(&mut self, id: PanelId, inside: bool, cx: &mut Context<Self>) {
        let inside = inside && !self.app.exporting();
        match (self.drop_hover == Some(id), inside) {
            (false, true) => self.drop_hover = Some(id),
            (true, false) => self.drop_hover = None,
            _ => return,
        }
        cx.notify();
    }

    fn on_row_drop(
        &mut self,
        target: PanelId,
        tab: Option<usize>,
        drag: &RowDrag,
        shift: bool,
        cx: &mut Context<Self>,
    ) {
        self.drop_hover = None;
        let view = self.app.view_mut();
        let files = view
            .panel(PanelId(drag.panel))
            .map(|panel| panel.drag_from(drag.index));
        let place = view.panel(target).and_then(|panel| panel.drop_target(tab));
        if let (Some(files), Some(place)) = (files, place) {
            self.app.drop_files(files, place, shift);
        }
        cx.notify();
    }

    fn on_menu(&mut self, pick: ShellMenuPick, top: Option<f32>, cx: &mut Context<Self>) {
        self.app
            .shell_menu_frame(Some((pick, top)), false, false, false, &self.repaint);
        cx.notify();
    }

    fn menu_press(&mut self, at: gpui::Point<Pixels>, cx: &mut Context<Self>) {
        if self.app.shell_menu().is_none() || self.menu_bounds.iter().any(|b| b.contains(&at)) {
            return;
        }
        self.app
            .shell_menu_frame(None, true, false, false, &self.repaint);
        cx.notify();
    }

    fn tree_rows(&mut self, id: PanelId) -> TreeSlice {
        if self
            .app
            .view_mut()
            .panel(id)
            .is_some_and(|panel| panel.is_remote())
        {
            return TreeSlice::whole(self.remote_tree_rows(id));
        }
        let favorites = self.app.favorite_entries();
        let drives = self.app.drive_rows();
        let himl = self.app.icons_mut().himl();
        let key = (self.app.workspace_list().active().id.0, id.0);
        let content_top = self
            .list_scrolls
            .get(&key)
            .and_then(|scroll| scroll.tree_top.get());
        let body = self.body.get();
        let viewport_bottom = f32::from(body.origin.y + body.size.height);
        let mut paths: Vec<TreeLine> = Vec::new();
        for favorite in &favorites {
            let label = favorite
                .label
                .clone()
                .unwrap_or_else(|| crate::ui::tree::display_name(&favorite.path));
            paths.push((
                favorite.path.clone(),
                Some(label),
                0,
                None,
                TreeRowKind::Favorite {
                    missing: favorite.missing,
                },
            ));
        }
        let Some(panel) = self.app.view_mut().panel_mut(id) else {
            return TreeSlice::default();
        };
        panel.tree_mut().poll_loads();
        let tree = panel.tree();
        fn walk(
            tree: &crate::ui::tree::FolderTreeView,
            path: &std::path::Path,
            depth: usize,
            out: &mut Vec<TreeLine>,
        ) {
            if !tree.is_expanded(path) {
                return;
            }
            let Some(children) = tree.loaded_children(path) else {
                return;
            };
            for child in children.iter() {
                out.push((child.clone(), None, depth, None, TreeRowKind::Folder));
                walk(tree, child, depth + 1, out);
            }
        }
        for drive in &drives {
            paths.push((
                drive.path.clone(),
                Some(drive.label.clone()),
                0,
                Some(drive.icon),
                TreeRowKind::Drive {
                    offline: drive.offline,
                },
            ));
            walk(tree, &drive.path, 1, &mut paths);
        }
        let total = paths.len();
        let has_favorites = !favorites.is_empty();
        let first_drive = paths
            .iter()
            .position(|(_, _, _, _, kind)| matches!(kind, TreeRowKind::Drive { .. }));
        let visible = tree_visible_range(content_top, total, has_favorites, viewport_bottom);
        let start = visible.start;
        let looks: Vec<(bool, bool, bool)> = paths[visible.clone()]
            .iter()
            .map(|(path, _, _, _, _)| {
                let expanded = tree.is_expanded(path);
                let expandable = tree
                    .loaded_children(path)
                    .is_none_or(|children| !children.is_empty());
                (expandable, expanded, tree.is_chosen(path))
            })
            .collect();
        let removable: Vec<bool> = favorites.iter().map(|entry| entry.removable).collect();
        let last_user = (0..favorites.len())
            .filter_map(|row| crate::ui::tree::user_index(&favorites, row))
            .max();
        let mut out = Vec::with_capacity(visible.len());
        for (offset, ((path, label, depth, icon, kind), (expandable, expanded, chosen))) in paths
            .into_iter()
            .skip(start)
            .take(visible.len())
            .zip(looks)
            .enumerate()
        {
            let row = start + offset;
            let label = label.unwrap_or_else(|| crate::ui::tree::display_name(&path));
            let menu = match kind {
                TreeRowKind::Favorite { .. } if removable.get(row) == Some(&true) => {
                    TreeMenu::Remove
                }
                TreeRowKind::Favorite { .. } | TreeRowKind::Remote => TreeMenu::None,
                TreeRowKind::Drive { .. } | TreeRowKind::Folder => TreeMenu::Add {
                    enabled: !self.app.is_favorite(&path),
                },
            };
            let reorder = match kind {
                TreeRowKind::Favorite { .. } => crate::ui::tree::user_index(&favorites, row),
                TreeRowKind::Drive { .. } | TreeRowKind::Folder | TreeRowKind::Remote => None,
            };
            let index = icon.unwrap_or_else(|| {
                self.app
                    .icons_mut()
                    .folder_icon_index(&path.to_string_lossy())
            });
            out.push(TreeRow {
                icon: self.icon_images.get(himl, index),
                path,
                label: label.into(),
                depth,
                expandable,
                expanded,
                chosen,
                kind,
                menu,
                reorder,
            });
        }
        TreeSlice {
            rows: out,
            start,
            total,
            first_drive,
            has_favorites,
            last_user,
        }
    }

    fn list_items(
        &mut self,
        id: PanelId,
        range: std::ops::Range<usize>,
        per_row: usize,
        scale: f32,
        list_width: f32,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let entity = cx.entity().downgrade();
        let on: OnList = Rc::new(move |event, _, cx| {
            let _ = entity.update(cx, |this, cx| this.on_list(id, event, cx));
        });
        let Some((mode, columns)) = self
            .app
            .view_mut()
            .panel(id)
            .map(|panel| (panel.view_mode(), panel.list().display_columns(list_width)))
        else {
            return Vec::new();
        };
        let kinds: Vec<_> = if matches!(mode, ViewMode::Tiles | ViewMode::Content) {
            use crate::ui::list_details::ColumnKind;
            vec![
                ColumnKind::Name,
                ColumnKind::Type,
                ColumnKind::Size,
                ColumnKind::Modified,
            ]
        } else {
            columns.iter().map(|(kind, _)| *kind).collect()
        };
        let widths: Vec<f32> = columns.iter().map(|(_, width)| *width).collect();
        let icon_px = mode.icon_px();
        let himl = self
            .app
            .icons_mut()
            .himl_for(crate::fs::icons::IconSize::for_px(icon_px));
        let details = mode.is_details();
        let key = (self.app.workspace_list().active().id.0, id.0);
        let editing = self
            .row_rename
            .as_ref()
            .filter(|edit| edit.key == key)
            .map(|edit| (edit.index, edit.input.clone()));
        let mut wanted = Vec::new();
        let mut thumbs = Vec::new();
        let selected_count = self
            .app
            .view_mut()
            .panel(id)
            .map_or(0, |panel| panel.list().selection_len());
        let mut item = |this: &mut MoaWindow, index: usize| -> Option<ItemView> {
            let icon = this.app.resolve_row_icon(id, index);
            let panel = this.app.view_mut().panel_mut(id)?;
            let thumb = panel.thumbnail(index, &mut thumbs).map(|image| {
                let size = image.size(0);
                let fit = crate::ui::list_grid::fit_art(
                    icon_px,
                    (size.width.0.max(0) as usize, size.height.0.max(0) as usize),
                    false,
                    scale,
                );
                (image, fit)
            });
            let mark = panel.list().compare_mark(index);
            let row = if details {
                panel.details_row(index, &kinds, &mut wanted)
            } else {
                panel.list().row_view(index, &kinds)
            }?;
            let editor = editing
                .as_ref()
                .filter(|(at, _)| *at == index)
                .map(|(_, input)| {
                    div()
                        .debug_selector(move || format!("row-rename-{index}"))
                        .child(gpui_component::Sizable::xsmall(
                            gpui_component::input::Input::new(input),
                        ))
                        .into_any_element()
                });
            let icon = icon.and_then(|icon| this.icon_images.get(himl, icon));
            let name = row.cells.first().cloned().unwrap_or_default();
            let is_parent = name == "..";
            let drag = (!is_parent).then(|| RowDrag {
                panel: id.0,
                index,
                image: thumb
                    .as_ref()
                    .map(|(image, _)| image.clone())
                    .or_else(|| icon.clone()),
                label: name.into(),
                count: if row.selected {
                    selected_count.max(1)
                } else {
                    1
                },
            });
            Some(ItemView {
                thumb,
                icon,
                editor,
                cells: row.cells.into_iter().map(SharedString::from).collect(),
                is_dir: row.is_dir,
                is_parent,
                selected: row.selected,
                dimmed: row.hidden,
                drag,
                mark,
            })
        };
        let mut out = Vec::new();
        if mode.uses_rows() {
            for index in range {
                let Some(view) = item(self, index) else {
                    continue;
                };
                out.push(if details {
                    crate::ui::view::file_list::details_row(index, view, &widths, on.clone(), cx)
                } else {
                    crate::ui::view::file_list::content_row(
                        index,
                        view,
                        mode.cell_size().y,
                        icon_px,
                        on.clone(),
                        cx,
                    )
                });
            }
            self.send_requests(id, wanted, thumbs);
            return out;
        }
        let len = self
            .app
            .view_mut()
            .panel(id)
            .map(|panel| panel.list().len())
            .unwrap_or(0);
        use crate::ui::view::file_list::CellLayout;
        let shape = crate::ui::view::file_list::GridShape {
            layout: if crate::ui::list_grid::is_single_row(mode) {
                CellLayout::Inline
            } else if mode == ViewMode::Tiles {
                CellLayout::Tile
            } else {
                CellLayout::Stacked
            },
            vertical: mode.flow() == Flow::Vertical,
        };
        for line in range {
            let items = view_mode::line_items(line, per_row, len)
                .filter_map(|index| item(self, index).map(|view| (index, view)))
                .collect();
            out.push(crate::ui::view::file_list::grid_row(
                items,
                mode.cell_size(),
                icon_px,
                shape,
                on.clone(),
                cx,
            ));
        }
        self.send_requests(id, wanted, thumbs);
        out
    }

    fn send_requests(
        &mut self,
        id: PanelId,
        sizes: Vec<PathBuf>,
        thumbs: Vec<(PathBuf, crate::fs::enumerate::FileStamp)>,
    ) {
        let repaint = self.repaint.clone();
        let Some(panel) = self.app.view_mut().panel_mut(id) else {
            return;
        };
        if !sizes.is_empty() {
            panel.request_folder_sizes(sizes, &repaint);
        }
        if !thumbs.is_empty() {
            panel.request_thumbnails(thumbs, &repaint);
        }
    }

    fn pane_body(
        &mut self,
        id: PanelId,
        rect: LayoutRect,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let entity = cx.entity().downgrade();
        let Some((address, tree_on, tree_tip, mode, sort, len, message, summary, area, compare)) =
            self.app.view_mut().panel(id).map(|panel| {
                (
                    panel.address_view(),
                    panel.tree_visible(),
                    panel.tree_tooltip(),
                    panel.view_mode(),
                    panel.list().sort(),
                    panel.list().len(),
                    panel.status_message(),
                    panel.status_summary(),
                    panel.list_area(),
                    panel.compare_counts().map(|(only, differs)| {
                        crate::i18n::dynamic::compare_summary(only, differs)
                    }),
                )
            })
        else {
            return div().into_any_element();
        };
        let drop_hover = self.drop_hover == Some(id);
        let input = self.address_input(id, &address.text, window, cx);
        let filter_text = self
            .app
            .view_mut()
            .panel(id)
            .map(|panel| panel.list().filter().to_owned())
            .unwrap_or_default();
        let filter = self.filter_input(id, &filter_text, window, cx);
        let on_address: OnAddress = {
            let entity = entity.clone();
            Rc::new(move |event, _, cx| {
                let _ = entity.update(cx, |this, cx| this.on_address(id, event, cx));
            })
        };
        let on_status: OnStatus = {
            let entity = entity.clone();
            Rc::new(move |event, _, cx| {
                let _ = entity.update(cx, |this, cx| this.on_status(id, event, cx));
            })
        };
        let on_tree: OnTree = {
            let entity = entity.clone();
            Rc::new(move |event, _, cx| {
                let _ = entity.update(cx, |this, cx| this.on_tree(id, event, cx));
            })
        };
        let on_header: OnHeader = {
            let entity = entity.clone();
            Rc::new(move |event, _, cx| {
                let _ = entity.update(cx, |this, cx| this.on_header(id, event, cx));
            })
        };
        let tree = tree_on.then(|| {
            let slice = self.tree_rows(id);
            let key = (self.app.workspace_list().active().id.0, id.0);
            let content_top = self.list_scrolls.entry(key).or_default().tree_top.clone();
            crate::ui::view::tree::tree(id.0, slice, content_top, self.fav_insert, on_tree, cx)
        });
        let list_width = rect.w as f32 - if tree_on { TREE_WIDTH } else { 0.0 };
        let cell = mode.cell_size();
        let list_h = rect.h as f32 - PANE_CHROME_HEIGHT;
        let per_line = view_mode::per_line(mode, list_width, list_h);
        let lines = view_mode::line_count(len, per_line);
        let columns = self
            .app
            .view_mut()
            .panel(id)
            .map(|panel| panel.list().display_columns(list_width))
            .unwrap_or_default();
        let content_width: f32 = columns.iter().map(|(_, width)| width).sum();
        let mut header = mode.is_details().then(|| {
            crate::ui::view::file_list::details_header(
                &columns,
                sort,
                on_header,
                self.remote_column_menu(id, cx),
                cx,
            )
        });
        self.row_editor(id, window, cx);
        let reveal = self
            .app
            .view_mut()
            .panel_mut(id)
            .and_then(|panel| panel.list_mut().take_scroll_to());
        let key = (self.app.workspace_list().active().id.0, id.0);
        let scroll = self.list_scrolls.entry(key).or_default();
        if scroll.seen != address.text {
            scroll.rows.scroll_to_item(0, gpui::ScrollStrategy::Top);
            scroll.columns.set_offset(gpui::Point::default());
            scroll.seen = address.text.clone();
        }
        if scroll.mode != mode {
            scroll.columns.set_offset(gpui::Point::default());
            scroll.mode = mode;
        }
        if let Some(index) = reveal {
            let line = index / per_line.max(1);
            if mode.flow() == Flow::Vertical {
                let left = span(line, cell.x) + if line > 0 { GRID_SPACING } else { 0.0 };
                let right = left + cell.x;
                let shown = -f32::from(scroll.columns.offset().x);
                let to = if left < shown {
                    Some(left)
                } else if right > shown + list_width {
                    Some(right - list_width)
                } else {
                    None
                };
                if let Some(to) = to {
                    scroll.columns.set_offset(gpui::point(px(-to), px(0.0)));
                }
            } else {
                scroll
                    .rows
                    .scroll_to_item(line, gpui::ScrollStrategy::Nearest);
            }
        }
        let (rows, columns_scroll) = (scroll.rows.clone(), scroll.columns.clone());
        let scale = window.scale_factor();
        let list = if mode.flow() == Flow::Vertical {
            let shown = view_mode::visible_lines(
                -f32::from(columns_scroll.offset().x),
                list_width,
                cell.x + GRID_SPACING,
                lines,
            );
            let (first, rest) = (shown.start, lines - shown.end);
            let items = self.list_items(id, shown, per_line, scale, list_width, cx);
            let grid = div()
                .id(ElementId::Name(format!("list-{}", id.0).into()))
                .flex_1()
                .flex()
                .gap(px(GRID_SPACING))
                .overflow_x_scroll()
                .track_scroll(&columns_scroll)
                .when(first > 0, |list| {
                    list.child(div().flex_none().w(px(span(first, cell.x))))
                })
                .children(
                    items
                        .into_iter()
                        .map(|column| div().flex_none().child(column)),
                )
                .when(rest > 0, |list| {
                    list.child(div().flex_none().w(px(span(rest, cell.x))))
                });
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .flex()
                .child(grid)
                .child(scrollbar_layer(Scrollbar::horizontal(&columns_scroll), 0.0))
                .into_any_element()
        } else {
            let rows_list = gpui::uniform_list(
                ElementId::Name(format!("list-{}", id.0).into()),
                lines,
                cx.processor(move |this, range, window: &mut Window, cx| {
                    this.list_items(id, range, per_line, window.scale_factor(), list_width, cx)
                }),
            )
            .track_scroll(&rows)
            .flex_1();
            if header.is_some() {
                rows_list.into_any_element()
            } else {
                crate::ui::view::with_vertical_scrollbar(rows_list, &rows).into_any_element()
            }
        };
        let (list, hint) = match area {
            ListArea::Loading => (crate::ui::view::file_list::skeleton(cx), None),
            ListArea::Hint(text) => (
                list,
                Some(crate::ui::view::file_list::list_hint(
                    text,
                    crate::ui::view::file_list::hint_top(mode),
                    cx,
                )),
            ),
            ListArea::Items => (list, None),
        };
        let list = match header.take() {
            Some(header) => div()
                .relative()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .id(ElementId::Name(format!("details-scroll-{}", id.0).into()))
                        .flex_1()
                        .min_h_0()
                        .overflow_x_scroll()
                        .restrict_scroll_to_axis()
                        .track_scroll(&columns_scroll)
                        .child(
                            div()
                                .h_full()
                                .w(px(content_width.max(list_width)))
                                .flex()
                                .flex_col()
                                .child(header)
                                .child(list),
                        ),
                )
                .child(scrollbar_layer(Scrollbar::horizontal(&columns_scroll), 0.0))
                .child(scrollbar_layer(
                    Scrollbar::vertical(&rows),
                    crate::ui::view::file_list::HEADER_HEIGHT,
                ))
                .into_any_element(),
            None => list,
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(crate::ui::view::address_bar::address_bar(
                id.0,
                &address,
                (&input, &filter),
                on_address,
                cx,
            ))
            .child(crate::ui::view::status_bar::status_bar(
                id.0,
                StatusLine {
                    tree_on,
                    tree_tip,
                    view: mode,
                    message: message.into(),
                    compare: compare.map(SharedString::from),
                    summary: summary.into(),
                },
                on_status,
                cx,
            ))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_row()
                    .min_h_0()
                    .children(tree)
                    .child(
                        div()
                            .id(ElementId::Name(format!("list-area-{}", id.0).into()))
                            .debug_selector(move || format!("list-area-{}", id.0))
                            .flex_1()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .relative()
                            .child(ctrl_wheel_catcher(id, cx.entity().downgrade()))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.on_list(id, ListEvent::ClearSelection, cx)
                            }))
                            .on_aux_click(cx.listener(
                                move |this, event: &gpui::ClickEvent, _, cx| {
                                    if let Some(at) =
                                        crate::ui::view::file_list::secondary_point(event)
                                    {
                                        this.on_list(id, ListEvent::Context(None, at), cx)
                                    }
                                },
                            ))
                            .on_drag_move(cx.listener(
                                move |this, event: &gpui::DragMoveEvent<RowDrag>, _, cx| {
                                    let from = event.drag(cx).panel;
                                    let inside = from != id.0
                                        && event.bounds.contains(&event.event.position);
                                    this.hover_drop(id, inside, cx);
                                },
                            ))
                            .on_drop(cx.listener(move |this, drag: &RowDrag, window, cx| {
                                this.on_row_drop(id, None, drag, window.modifiers().shift, cx)
                            }))
                            .on_drag_move(cx.listener(
                                move |this,
                                      event: &gpui::DragMoveEvent<gpui::ExternalPaths>,
                                      window,
                                      cx| {
                                    leave_keyboard_mode(&event.event, window, cx);
                                    let inside = event.bounds.contains(&event.event.position);
                                    this.hover_drop(id, inside, cx);
                                },
                            ))
                            .on_drop(cx.listener(
                                move |this, paths: &gpui::ExternalPaths, _, cx| {
                                    this.drop_hover = None;
                                    this.app.os_drop(id, paths.paths().to_vec());
                                    cx.notify();
                                },
                            ))
                            .when(drop_hover, |area| {
                                area.child(
                                    div()
                                        .debug_selector(move || format!("drop-target-{}", id.0))
                                        .absolute()
                                        .inset_0()
                                        .border_2()
                                        .border_color(cx.theme().ring),
                                )
                            })
                            .children(header)
                            .child(list)
                            .children(hint),
                    ),
            )
            .into_any_element()
    }

    fn panes(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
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
        let pair = view.compare_pair();
        let locals: Vec<(PanelId, String)> = rows
            .iter()
            .filter_map(|(id, sources, active_tab)| {
                let path = sources.get(*active_tab)?.local_path()?;
                let name = path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.display().to_string());
                Some((*id, name))
            })
            .collect();
        let entity = cx.entity().downgrade();
        let mut panes = Vec::new();
        let rects: Vec<(PanelId, LayoutRect)> = computed.panes.clone();
        for (id, sources, active_tab) in rows {
            let rect = rects
                .iter()
                .find(|(pane, _)| *pane == id)
                .map(|(_, rect)| *rect)
                .unwrap_or_default();
            let remote_active = sources.get(active_tab).is_some_and(|s| s.is_remote());
            let marks = self.app.tab_marks(id);
            let tabs = sources
                .iter()
                .enumerate()
                .map(|(index, source)| TabRow {
                    mark: marks
                        .get(index)
                        .copied()
                        .unwrap_or(crate::ui::tabs::TabMark::Plain),
                    dim: crate::ui::tabs::mark_dimmed(match source {
                        crate::panel::tabs::TabSource::Remote { phase, .. } => Some(phase),
                        _ => None,
                    }),
                    title: source
                        .title(source.site().and_then(|site| self.app.site_name(site)))
                        .into(),
                    remote: source.is_remote(),
                    badge: self.tab_badge(source),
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
            let screen = if remote_active {
                self.app.remote_screen(id)
            } else {
                None
            };
            let body = match screen {
                Some(screen) if screen != crate::ui::remote_states::RemoteScreen::List => {
                    self.remote_body(id, &screen, cx)
                }
                _ => self.pane_body(id, rect, window, cx),
            };
            let on_command = {
                let entity = entity.clone();
                Rc::new(
                    move |command: crate::ui::menu::Command, _: &mut Window, cx: &mut gpui::App| {
                        let _ =
                            entity.update(cx, |this, cx| this.on_panel_command(id, command, cx));
                    },
                )
            };
            let menu_state = crate::ui::menu::PanelMenuState {
                compare: crate::ui::splitter::compare_menu(id, &locals, pair),
                ..crate::ui::menu::PanelMenuState::for_tab(rects.len(), sources.get(active_tab))
            };
            let on_drop: crate::ui::view::tabs::OnTabDrop = {
                let entity = entity.clone();
                Rc::new(move |tab, drag, window, cx| {
                    let shift = window.modifiers().shift;
                    let _ = entity.update(cx, |this, cx| {
                        this.on_row_drop(id, Some(tab), drag, shift, cx)
                    });
                })
            };
            let strip = crate::ui::view::tabs::tab_strip(
                id.0,
                tabs,
                active_tab,
                menu_state,
                crate::ui::view::tabs::TabHandlers {
                    on_tab,
                    on_command,
                    on_drop,
                    on_insert: {
                        let entity = entity.clone();
                        Rc::new(move |signal, _, cx| {
                            let _ =
                                entity.update(cx, |this, cx| this.hover_tab_insert(id, signal, cx));
                        })
                    },
                    on_move: {
                        let entity = entity.clone();
                        Rc::new(move |drag, _, cx| {
                            let _ =
                                entity.update(cx, |this, cx| this.drop_tab_in_strip(id, drag, cx));
                        })
                    },
                    insert_at: self
                        .tab_insert
                        .filter(|(panel, _)| *panel == id)
                        .map(|(_, slot)| slot),
                },
                self.new_tab_sites(),
                cx,
            );
            let tab_overlay =
                self.tab_drop
                    .filter(|(panel, ..)| *panel == id)
                    .map(|(_, zone, rect)| {
                        let theme = cx.theme();
                        let lit = zone.highlight(rect);
                        let name = format!("tab-drop-{}-{zone:?}", id.0).to_lowercase();
                        div()
                            .debug_selector(move || name)
                            .absolute()
                            .left(px((lit.x - rect.x) as f32))
                            .top(px((lit.y - rect.y) as f32))
                            .w(px(lit.w as f32))
                            .h(px(lit.h as f32))
                            .rounded(theme.radius)
                            .border_1()
                            .border_color(theme.ring)
                            .bg(theme.primary.opacity(0.25))
                    });
            let background = cx.theme().background;
            let pane = div()
                .debug_selector(move || format!("pane-{}", id.0))
                .size_full()
                .flex()
                .flex_col()
                .bg(background)
                .capture_any_mouse_down(cx.listener(move |this, _, window, cx| {
                    window.focus(&this.focus, cx);
                    this.app.set_key_owner(KeyOwner::FileList);
                    this.app.view_mut().set_active(id);
                    this.app.note_pressed(id);
                    cx.notify();
                }))
                .child(strip)
                .child(
                    div()
                        .id(ElementId::Name(format!("pane-body-{}", id.0).into()))
                        .relative()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .on_drag_move(cx.listener(
                            move |this, event: &gpui::DragMoveEvent<TabDrag>, _, cx| {
                                this.hover_tab_drop(id, event, cx)
                            },
                        ))
                        .on_drop(cx.listener(move |this, drag: &TabDrag, _, cx| {
                            this.drop_tab(id, drag, cx)
                        }))
                        .child(body)
                        .children(tab_overlay),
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
            WindowRequest::Quit => {
                #[cfg(test)]
                self.app_ui.quits.set(self.app_ui.quits.get() + 1);
                cx.quit()
            }
        }
    }
}

fn ctrl_wheel_catcher(id: PanelId, entity: gpui::WeakEntity<MoaWindow>) -> impl IntoElement {
    gpui::canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let entity = entity.clone();
            window.on_mouse_event(move |event: &gpui::ScrollEvent, phase, _, cx| {
                if phase != gpui::DispatchPhase::Capture
                    || !event.modifiers.control
                    || !bounds.contains(&event.position)
                {
                    return;
                }
                cx.stop_propagation();
                let delta = event.delta;
                let _ = entity.update(cx, |this, cx| this.on_ctrl_wheel(id, delta, cx));
            });
        },
    )
    .absolute()
    .size_full()
}

impl Render for MoaWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<MoaWindow>) -> impl IntoElement {
        let _render_span = crate::perf::Span::start("render");
        if crate::perf::is_on() {
            let at = Instant::now();
            if let Some(last) = self.last_render.replace(at) {
                crate::perf::record("frame_gap", (at - last).as_secs_f64() * 1000.0, "");
            }
        }
        let now = self.started.elapsed().as_secs_f64();
        self.app.logic(now, &self.repaint);
        let area = self.area();
        self.app.pump_panel_requests(area);
        if !cx.has_active_drag() {
            self.drop_hover = None;
            self.tab_drop = None;
            self.tab_insert = None;
            self.fav_insert = None;
            self.ws_insert = None;
        }
        let (modal, waiting) = self.app.take_frame_modal(window.scale_factor());
        if let Some(job) = modal {
            #[cfg(test)]
            let runner = self.modal_runner.clone();
            cx.spawn(async move |this, cx| {
                #[cfg(test)]
                let done = match runner {
                    Some(run) => run(job, cx),
                    None => job.run(),
                };
                #[cfg(not(test))]
                let done = job.run();
                let _ = this.update(cx, |this, cx| {
                    let now = this.started.elapsed().as_secs_f64();
                    this.app.finish_modal(done, now);
                    cx.notify();
                });
            })
            .detach();
        }
        if waiting {
            window.request_animation_frame();
        }
        for request in self.app.window_chores(now) {
            self.apply(request, cx);
        }
        self.icon_images.pump();
        if self.icon_images.retry_deferred() {
            self.repaint.request();
        }
        self.icon_images.begin_frame();
        if let Some(nav) = crate::ui::shell_host::take_app_nav() {
            self.on_nav(nav == crate::ui::shell_host::AppNav::Back, cx);
        }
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
            let on_reorder: crate::ui::view::sidebar::OnReorder = {
                let entity = entity.clone();
                Rc::new(move |event, _, cx| {
                    let _ = entity.update(cx, |this, cx| this.on_workspace_reorder(event, cx));
                })
            };
            let on_focus_tab: crate::ui::view::sidebar::OnFocusTab = {
                let entity = entity.clone();
                Rc::new(move |workspace, panel, tab, window, cx| {
                    let _ = entity.update(cx, |this, cx| {
                        this.commit_rename(cx);
                        window.focus(&this.focus, cx);
                        let repaint = this.repaint.clone();
                        this.app
                            .focus_workspace_tab(workspace, panel, tab, &repaint);
                        cx.notify();
                    });
                })
            };
            crate::ui::view::sidebar::sidebar(
                self.app.workspace_list(),
                self.app.sidebar_width(),
                self.rename
                    .as_ref()
                    .map(|(index, input, _)| (*index, input.clone())),
                self.ws_insert,
                crate::ui::view::sidebar::SidebarHandlers {
                    on_action: on_action.clone(),
                    on_rename,
                    on_reorder,
                    on_focus_tab,
                },
                self.connections(on_action, cx),
                cx,
            )
        });
        let shell_notice = (!self.app.shell_available()).then(|| {
            div()
                .debug_selector(|| "shell-unavailable".into())
                .px_3()
                .py_1()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(crate::i18n::app_shell_menu_unavailable())
        });
        let panes = self.panes(window, cx);
        let store = self.body.clone();
        let on_resize: crate::ui::preview::OnResize = {
            let entity = entity.clone();
            Rc::new(move |x, _, cx| {
                let _ = entity.update(cx, |this, _| {
                    this.preview_drag = Some((x, this.app.preview().width()));
                });
            })
        };
        let preview = crate::ui::preview::view(self.app.preview(), on_resize, cx);
        let body = div()
            .flex_1()
            .flex()
            .flex_row()
            .children(sidebar)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .relative()
                    .child(
                        canvas(
                            move |bounds, window, _| {
                                if store.get() != bounds {
                                    store.set(bounds);
                                    window.request_animation_frame();
                                }
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .size_full(),
                    )
                    .child(panes),
            )
            .children(preview);
        if let Some((_, left)) = self.app.notice(now) {
            self.repaint
                .request_after(Duration::from_secs_f64(left.max(0.0)));
        }
        if let Some(text) = self.app.take_clipboard() {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
        }
        let status = crate::ui::view::status_bar::app_status_bar(
            self.app.app_status(now),
            self.dock_handler(cx),
            cx,
        );
        let dock = self.dock_section(window, cx);
        let on_menu: crate::ui::view::shell_menu::OnMenu = {
            let entity = entity.clone();
            Rc::new(move |pick, top, _, cx| {
                let _ = entity.update(cx, |this, cx| this.on_menu(pick, top, cx));
            })
        };
        let viewport = window.viewport_size();
        let screen = (f32::from(viewport.width), f32::from(viewport.height));
        let menu = self.app.shell_menu().map(|view| {
            crate::ui::view::shell_menu::shell_menu(&view, screen, on_menu, window, cx)
        });
        self.app.settle_shell_menu_open();
        let dialogs = self.dialogs(window, cx);
        let toast = self.app.toast(now).map(|(text, left)| {
            self.repaint.request_after(Duration::from_secs_f64(left));
            crate::ui::toast::view(text, cx)
        });
        self.menu_bounds.clear();
        let menu = menu.map(|(layer, placed)| {
            self.menu_bounds.push(placed.main);
            self.menu_bounds.extend(placed.sub);
            layer
        });
        let theme = cx.theme();
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .track_focus(&self.focus)
            .capture_any_mouse_down(cx.listener(|this, event: &gpui::MouseDownEvent, _, cx| {
                this.menu_press(event.position, cx)
            }))
            .on_drag_move(
                cx.listener(|this, event: &gpui::DragMoveEvent<RowDrag>, window, cx| {
                    let viewport = Bounds::new(gpui::Point::default(), window.viewport_size());
                    if !viewport.contains(&event.event.position) {
                        let drag = event.drag(cx).clone();
                        this.export_drag(&drag, window, cx);
                    }
                }),
            )
            .on_key_down(
                cx.listener(|this, event: &KeyDownEvent, window, cx| {
                    this.on_key(event, window, cx)
                }),
            )
            .on_mouse_move(
                cx.listener(|this, event: &MouseMoveEvent, _, cx| this.on_drag(event, cx)),
            )
            .on_action(
                cx.listener(|this, _: &gpui_component::input::Escape, window, cx| {
                    this.cancel_rename(window, cx)
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| {
                    this.drag = None;
                    this.header = None;
                    this.preview_drag = None;
                }),
            )
            .on_mouse_down(
                MouseButton::Navigate(gpui::NavigationDirection::Back),
                cx.listener(|this, _, _, cx| this.on_nav(true, cx)),
            )
            .on_mouse_down(
                MouseButton::Navigate(gpui::NavigationDirection::Forward),
                cx.listener(|this, _, _, cx| this.on_nav(false, cx)),
            )
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(crate::ui::view::titlebar::titlebar(
                self.app.active_workspace_name().to_owned().into(),
                collapsed,
                self.app.update_badge(),
                cx.listener(|this, _, _, cx| {
                    this.app.toggle_sidebar();
                    cx.notify();
                }),
                {
                    let entity = cx.entity().downgrade();
                    Rc::new(move |command, _, cx| {
                        let _ = entity.update(cx, |this, cx| this.on_title_command(command, cx));
                    })
                },
            ))
            .children(shell_notice)
            .child(body)
            .children(dock)
            .child(status)
            .children(menu)
            .children(self.remote_menu_overlay(window, cx))
            .children(dialogs)
            .children(toast)
            .children(crate::perf::is_on().then(|| {
                let started = Instant::now();
                gpui::canvas(
                    |_, _, _| {},
                    move |_, _, _, _| {
                        crate::perf::record(
                            "frame_cpu",
                            started.elapsed().as_secs_f64() * 1000.0,
                            "",
                        );
                    },
                )
                .absolute()
                .size_0()
            }))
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

fn leave_keyboard_mode(event: &MouseMoveEvent, window: &Window, cx: &mut gpui::App) {
    if !window.last_input_was_keyboard() {
        return;
    }
    let event = event.clone();
    window.defer(cx, move |window, cx| {
        if window.last_input_was_keyboard() {
            window.dispatch_event(gpui::PlatformInput::MouseMove(event), cx);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::layout::TreeShape;
    use crate::app::palette::Target;
    use crate::ui::app::ComStatus;
    use crate::ui::app::shell_menu::{ModalDone, ModalJob};
    use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext, point};

    pub(super) fn open(cx: &mut TestAppContext) -> (Entity<MoaWindow>, &mut VisualTestContext) {
        open_with(cx, None)
    }

    pub(super) fn open_with(
        cx: &mut TestAppContext,
        session: Option<crate::app::settings::Session>,
    ) -> (Entity<MoaWindow>, &mut VisualTestContext) {
        cx.update(gpui_component::init);
        let (repaint, _) = wake_channel();
        let (_, wake) = wake_channel();
        let app = ExplorerApp::new(ComStatus::Failed, session, false, &repaint);
        let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
        let (_root, cx) = cx.add_window_view({
            let slot = slot.clone();
            move |window, cx| {
                let view = cx.new(|cx| MoaWindow::new(app, repaint, wake, window, cx));
                *slot.borrow_mut() = Some(view.clone());
                gpui_component::Root::new(view, window, cx)
            }
        });
        cx.run_until_parked();
        let view = slot.borrow_mut().take().expect("창 뷰");
        (view, cx)
    }

    pub(super) fn click(cx: &mut VisualTestContext, selector: &'static str) {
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

    fn workspace_name(
        view: &Entity<MoaWindow>,
        cx: &mut VisualTestContext,
        index: usize,
    ) -> String {
        view.read_with(cx, |this, _| {
            this.app.workspace_list().items()[index].name.clone()
        })
    }

    fn renaming(view: &Entity<MoaWindow>, cx: &mut VisualTestContext) -> bool {
        view.read_with(cx, |this, _| this.rename.is_some())
    }

    #[gpui::test]
    fn 키를_가지면_f2로_이름_편집이_열린다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        click(cx, "workspace-0");
        assert!(!renaming(&view, cx));
        cx.simulate_keystrokes("f2");
        cx.run_until_parked();
        assert!(
            renaming(&view, cx),
            "사이드바가 키를 쥐었는데 F2 가 이름 편집을 열지 않았다"
        );
    }

    #[gpui::test]
    fn 키를_갖지_않으면_f2로_이름_편집이_열리지_않는다(cx: &mut TestAppContext) {
        let tree = TempTree::new("f2-list", &["a.txt"]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        click(cx, "row-1");
        cx.simulate_keystrokes("f2");
        cx.run_until_parked();
        assert!(
            !renaming(&view, cx),
            "파일 목록이 키를 쥐었는데 워크스페이스 이름 편집이 열렸다"
        );
    }

    #[gpui::test]
    fn 아래_화살표가_다음_줄을_고른다(cx: &mut TestAppContext) {
        let tree = TempTree::new("arrow-down", &["a.txt", "b.txt", "c.txt"]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        let a = index_of(&view, cx, "a.txt");
        click(cx, leak(format!("row-{a}")));
        cx.simulate_keystrokes("down");
        cx.run_until_parked();
        assert_eq!(selected_names(&view, cx), vec!["b.txt".to_owned()]);
    }

    #[gpui::test]
    fn shift_아래_화살표가_범위를_넓힌다(cx: &mut TestAppContext) {
        let tree = TempTree::new("arrow-shift", &["a.txt", "b.txt", "c.txt"]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        let a = index_of(&view, cx, "a.txt");
        click(cx, leak(format!("row-{a}")));
        cx.simulate_keystrokes("shift-down shift-down");
        cx.run_until_parked();
        let mut names = selected_names(&view, cx);
        names.sort();
        assert_eq!(names, vec!["a.txt", "b.txt", "c.txt"]);
    }

    #[gpui::test]
    fn 사이드바가_키를_쥐면_화살표가_목록을_건드리지_않는다(
        cx: &mut TestAppContext,
    ) {
        let tree = TempTree::new("arrow-sidebar", &["a.txt", "b.txt"]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        let a = index_of(&view, cx, "a.txt");
        click(cx, leak(format!("row-{a}")));
        click(cx, "workspace-0");
        cx.simulate_keystrokes("down");
        cx.run_until_parked();
        assert_eq!(selected_names(&view, cx), vec!["a.txt".to_owned()]);
    }

    #[gpui::test]
    fn f2_로_그_줄에서_이름을_고쳐_확정한다(cx: &mut TestAppContext) {
        let tree = TempTree::new("rename-f2", &["a.txt", "b.txt"]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        let a = index_of(&view, cx, "a.txt");
        click(cx, leak(format!("row-{a}")));
        cx.simulate_keystrokes("f2");
        cx.run_until_parked();
        assert!(
            cx.debug_bounds(leak(format!("row-rename-{a}"))).is_some(),
            "F2 가 그 줄에 이름 입력칸을 열지 않았다"
        );
        cx.simulate_input("바뀐");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(
            wait_until(&view, cx, |_| tree.0.join("바뀐.txt").exists()),
            "확정한 이름으로 바뀌지 않았다 — 확장자 앞까지만 골라 두어야 한다"
        );
        assert!(!tree.0.join("a.txt").exists(), "원래 이름이 남았다");
        assert!(
            cx.debug_bounds(leak(format!("row-rename-{a}"))).is_none(),
            "확정 뒤에도 입력칸이 남았다"
        );
    }

    fn rename_row(view: &Entity<MoaWindow>, cx: &mut VisualTestContext, name: &str, typed: &str) {
        let index = index_of(view, cx, name);
        click(cx, leak(format!("row-{index}")));
        cx.simulate_keystrokes("f2");
        cx.run_until_parked();
        cx.simulate_input(typed);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
    }

    fn settle_until(
        view: &Entity<MoaWindow>,
        cx: &mut VisualTestContext,
        done: impl Fn() -> bool,
    ) -> bool {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !done() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
            view.update(cx, |_, cx| cx.notify());
            cx.run_until_parked();
        }
        done()
    }

    #[gpui::test]
    fn ctrl_z_는_방금_바꾼_이름을_되돌린다(cx: &mut TestAppContext) {
        let tree = TempTree::new("undo-rename", &["a.txt"]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        rename_row(&view, cx, "a.txt", "바뀐");
        let renamed = tree.0.join("바뀐.txt");
        assert!(
            settle_until(&view, cx, || renamed.exists()),
            "이름이 먼저 바뀌어야 한다"
        );
        let original = tree.0.join("a.txt");
        assert!(
            wait_until(&view, cx, |this| {
                let depth = this.app.undo_depth();
                let view = this.app.view_mut();
                let active = view.active();
                depth == 1
                    && view
                        .panel(active)
                        .is_some_and(|panel| panel.list().len() == 2)
            }),
            "이름 바꾸기 결과가 되돌리기 기록에 담기지 않았다"
        );
        click(cx, "row-1");
        cx.simulate_keystrokes("ctrl-z");
        cx.run_until_parked();
        assert!(
            settle_until(&view, cx, || original.exists() && !renamed.exists()),
            "Ctrl+Z 가 이름 바꾸기를 되돌리지 않았다"
        );
    }

    #[gpui::test]
    #[ignore = "MOA_TEST_RECYCLE=1 일 때만 — 사용자 휴지통에 쌓인다"]
    fn delete_는_고른_파일을_휴지통으로_보낸다(cx: &mut TestAppContext) {
        if std::env::var("MOA_TEST_RECYCLE").as_deref() != Ok("1") {
            panic!("MOA_TEST_RECYCLE=1 로 돌린다");
        }
        let tree = TempTree::new("recycle", &["a.txt", "b.txt"]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        let a = index_of(&view, cx, "a.txt");
        click(cx, leak(format!("row-{a}")));
        cx.simulate_keystrokes("delete");
        cx.run_until_parked();
        let gone = tree.0.join("a.txt");
        assert!(
            settle_until(&view, cx, || !gone.exists()),
            "Delete 가 지우지 않았다"
        );
        assert!(tree.0.join("b.txt").exists(), "고르지 않은 것까지 지웠다");
    }

    #[gpui::test]
    #[ignore = "MOA_TEST_CLIPBOARD=1 일 때만 — 이 PC 의 클립보드를 덮는다"]
    fn ctrl_c_와_ctrl_v_가_다른_폴더로_복사한다(cx: &mut TestAppContext) {
        if std::env::var("MOA_TEST_CLIPBOARD").as_deref() != Ok("1") {
            panic!("MOA_TEST_CLIPBOARD=1 로 돌린다");
        }
        // SAFETY: 이 시험 스레드에서 OLE 를 연다 — 실제 앱은 GPUI 플랫폼이 UI 스레드에서 연다
        let ole = unsafe { windows::Win32::System::Ole::OleInitialize(None) };
        assert!(ole.is_ok(), "시험 스레드에서 OLE 를 열지 못했다: {ole:?}");
        let tree = TempTree::new("clip-copy", &["a.txt"]);
        std::fs::create_dir_all(tree.0.join("안")).expect("시험 폴더");
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        let a = index_of(&view, cx, "a.txt");
        click(cx, leak(format!("row-{a}")));
        cx.simulate_keystrokes("ctrl-c");
        cx.run_until_parked();
        let repaint = view.read_with(cx, |this, _| this.repaint.clone());
        view.update(cx, |this, _| {
            let active = this.app.view_mut().active();
            if let Some(panel) = this.app.view_mut().panel_mut(active) {
                panel.navigate_to(tree.0.join("안"), &repaint);
            }
        });
        let inner = tree.0.join("안").to_string_lossy().into_owned();
        assert!(wait_until(&view, cx, |this| active_list_dir(this) == inner));
        click(cx, "list-area-0");
        cx.simulate_keystrokes("ctrl-v");
        cx.run_until_parked();
        let pasted = tree.0.join("안").join("a.txt");
        assert!(
            settle_until(&view, cx, || pasted.exists()),
            "Ctrl+V 가 붙여넣지 않았다"
        );
        assert!(tree.0.join("a.txt").exists(), "복사인데 원본이 사라졌다");
    }

    const PANEL_MENU: [&str; 8] = [
        "split-right",
        "split-left",
        "split-up",
        "split-down",
        "refresh",
        "new-file",
        "new-folder",
        "close",
    ];

    #[gpui::test]
    fn 좁은_패널에서도_머리글과_행의_열이_맞는다(cx: &mut TestAppContext) {
        let tree = TempTree::new("narrow-columns", &["a.txt"]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        for _ in 0..3 {
            cx.simulate_keystrokes("ctrl-\\");
            cx.run_until_parked();
        }
        assert_eq!(panel_count(&view, cx), 4);
        let repaint = view.read_with(cx, |this, _| this.repaint.clone());
        let first = view.update(cx, |this, _| {
            let area = this.area();
            let layout = this.app.view_mut().layout().compute_rects(area);
            layout.panes.first().map(|(id, _)| *id)
        });
        let first = first.expect("패널이 있다");
        view.update(cx, |this, _| {
            this.app.view_mut().set_active(first);
            if let Some(panel) = this.app.view_mut().panel_mut(first) {
                panel.navigate_to(tree.0.clone(), &repaint);
            }
        });
        cx.run_until_parked();
        let header = cx.debug_bounds("column-size").expect("크기 머리글이 있다");
        let cell = cx
            .debug_bounds("row-1-col-1")
            .expect("첫 항목 줄의 크기 칸이 있다");
        let area = cx
            .debug_bounds("list-area-3")
            .expect("넷째 패널의 목록 자리가 있다");
        assert!(
            header.left() > area.right(),
            "크기 머리글이 좁은 패널 안에 들어와 있다 — 시험 전제가 맞지 않는다"
        );
        assert_eq!(
            header.left(),
            cell.left(),
            "좁은 패널에서 크기 머리글과 크기 칸이 어긋난다"
        );
        cx.simulate_event(gpui::ScrollEvent {
            position: area.center(),
            delta: gpui::ScrollDelta::Pixels(point(px(-120.0), px(0.0))),
            modifiers: Modifiers::none(),
            touch_phase: gpui::TouchPhase::Moved,
            source: gpui::ScrollSource::Pointer,
        });
        cx.run_until_parked();
        let header_after = cx.debug_bounds("column-size").expect("크기 머리글");
        let cell_after = cx.debug_bounds("row-1-col-1").expect("크기 칸");
        assert!(
            header_after.left() < header.left(),
            "가로로 굴려도 머리글이 움직이지 않았다: {:?} → {:?}",
            header.left(),
            header_after.left()
        );
        assert_eq!(
            header_after.left(),
            cell_after.left(),
            "가로로 굴린 뒤 머리글과 칸이 어긋난다"
        );
    }

    #[gpui::test]
    fn 패널_메뉴는_요청한_순서와_문구를_그린다(cx: &mut TestAppContext) {
        let (_, cx) = open(cx);
        click(cx, "panel-menu-0");
        let tops: Vec<Pixels> = PANEL_MENU
            .iter()
            .map(|key| {
                cx.debug_bounds(leak(format!("panel-menu-item-{key}")))
                    .unwrap_or_else(|| panic!("패널 메뉴에 {key} 줄이 없다"))
                    .top()
            })
            .collect();
        assert!(
            tops.windows(2).all(|pair| pair[0] < pair[1]),
            "패널 메뉴 줄 차례가 다르다: {tops:?}"
        );
        assert!(
            cx.debug_bounds("panel-menu-item-close-disabled").is_some(),
            "패널이 하나인데 닫기가 흐리지 않다"
        );
    }

    #[gpui::test]
    fn 보기_팝업은_여덟_모드를_순서대로_그린다(cx: &mut TestAppContext) {
        let (_, cx) = open(cx);
        click(cx, "view-mode-0");
        let tops: Vec<Pixels> = ViewMode::ALL
            .iter()
            .map(|mode| {
                cx.debug_bounds(leak(format!("view-mode-item-{}", mode.as_key())))
                    .unwrap_or_else(|| panic!("보기 팝업에 {} 줄이 없다", mode.as_key()))
                    .top()
            })
            .collect();
        assert_eq!(tops.len(), 8);
        assert!(
            tops.windows(2).all(|pair| pair[0] < pair[1]),
            "보기 팝업 줄 차례가 다르다: {tops:?}"
        );
    }

    #[gpui::test]
    fn 보기_팝업의_모든_줄에_모드_아이콘이_선다(cx: &mut TestAppContext) {
        let (_, cx) = open(cx);
        click(cx, "view-mode-0");
        for mode in ViewMode::ALL {
            assert!(
                cx.debug_bounds(leak(format!("view-mode-item-{}-icon", mode.as_key())))
                    .is_some(),
                "{} 줄에 아이콘이 없다",
                mode.as_key()
            );
        }
        assert!(
            cx.debug_bounds("view-mode-item-details-checked").is_some(),
            "현재 모드 표시가 없다"
        );
    }

    #[gpui::test]
    fn 보기_버튼_아이콘은_현재_모드를_따른다(cx: &mut TestAppContext) {
        let (_, cx) = open(cx);
        assert!(cx.debug_bounds("view-mode-0-icon-details").is_some());
        click(cx, "view-mode-0");
        click(cx, "view-mode-item-large_icons");
        assert!(
            cx.debug_bounds("view-mode-0-icon-large_icons").is_some(),
            "큰 아이콘을 골랐는데 버튼 아이콘이 따라 바뀌지 않았다"
        );
        assert!(cx.debug_bounds("view-mode-0-icon-details").is_none());
    }

    fn wheel(cx: &mut VisualTestContext, lines: f32, control: bool) {
        let area = cx.debug_bounds("list-area-0").expect("목록 자리가 있다");
        cx.simulate_event(gpui::ScrollEvent {
            position: area.center(),
            delta: gpui::ScrollDelta::Lines(point(0.0, lines)),
            modifiers: if control {
                Modifiers::control()
            } else {
                Modifiers::none()
            },
            touch_phase: gpui::TouchPhase::Moved,
            source: gpui::ScrollSource::Pointer,
        });
        cx.run_until_parked();
    }

    #[gpui::test]
    fn ctrl_휠은_보기_모드를_한_칸씩_넘기고_끝에서_멈춘다(
        cx: &mut TestAppContext,
    ) {
        let tree = TempTree::new("ctrl-wheel", &["a.txt", "b.txt"]);
        let (_, cx) = open_at(cx, &tree.0, ViewMode::Details);
        wheel(cx, 3.0, true);
        assert!(
            cx.debug_bounds("view-mode-0-icon-list").is_some(),
            "Ctrl+휠 위로 한 칸 뒤 목록 보기가 아니다"
        );
        for _ in 0..4 {
            wheel(cx, -3.0, true);
        }
        assert!(
            cx.debug_bounds("view-mode-0-icon-content").is_some(),
            "아래로 넘겨 끝(내용)에서 멈추지 않았다"
        );
    }

    #[gpui::test]
    fn ctrl_휠로_목록_보기가_되면_첫_열부터_보인다(cx: &mut TestAppContext) {
        let names: Vec<String> = (0..400).map(|n| format!("f{n:03}.txt")).collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let tree = TempTree::new("ctrl-wheel-list", &refs);
        let (_, cx) = open_at(cx, &tree.0, ViewMode::Details);
        wheel(cx, 3.0, true);
        let area = cx.debug_bounds("list-area-0").expect("목록 자리");
        let first = cx
            .debug_bounds("cell-0")
            .expect("첫 항목이 그려지지 않았다");
        assert!(
            first.left() >= area.left() && first.left() < area.left() + px(40.0),
            "목록 보기로 바뀐 뒤 첫 열이 가려졌다: 항목 {:?} 목록 {:?}",
            first.left(),
            area.left()
        );
    }

    #[gpui::test]
    fn ctrl_없는_휠은_보기_모드를_바꾸지_않는다(cx: &mut TestAppContext) {
        let tree = TempTree::new("plain-wheel", &["a.txt", "b.txt"]);
        let (_, cx) = open_at(cx, &tree.0, ViewMode::Details);
        wheel(cx, 3.0, false);
        assert!(cx.debug_bounds("view-mode-0-icon-details").is_some());
    }

    #[gpui::test]
    fn 패널_메뉴에는_보기가_없다(cx: &mut TestAppContext) {
        let (_, cx) = open(cx);
        click(cx, "panel-menu-0");
        assert!(cx.debug_bounds("panel-menu-item-refresh").is_some());
        for mode in ViewMode::ALL {
            assert!(
                cx.debug_bounds(leak(format!("view-mode-item-{}", mode.as_key())))
                    .is_none(),
                "패널 메뉴에 보기 줄이 섰다"
            );
        }
    }

    #[gpui::test]
    fn 보기를_바꾸면_가로_스크롤_위치가_처음으로_돌아간다(
        cx: &mut TestAppContext,
    ) {
        let names: Vec<String> = (0..300).map(|i| format!("file_{i:03}.txt")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let tree = TempTree::new("view-mode-scroll", &names);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::List);
        let columns = |view: &Entity<MoaWindow>, cx: &mut VisualTestContext| {
            view.read_with(cx, |this, _| {
                this.list_scrolls
                    .values()
                    .next()
                    .map(|scroll| f32::from(scroll.columns.offset().x))
            })
        };
        cx.simulate_resize(gpui::size(px(560.0), px(600.0)));
        cx.run_until_parked();
        view.update(cx, |this, cx| {
            for scroll in this.list_scrolls.values() {
                scroll.columns.set_offset(point(px(-200.0), px(0.0)));
            }
            cx.notify();
        });
        cx.run_until_parked();
        assert_eq!(
            columns(&view, cx),
            Some(-200.0),
            "목록 보기가 넘치지 않는다"
        );
        click(cx, "view-mode-0");
        click(cx, "view-mode-item-details");
        assert_eq!(
            columns(&view, cx),
            Some(0.0),
            "앞 보기의 가로 위치가 남았다"
        );
    }

    #[gpui::test]
    fn 자세히_보기에서_세로_휠은_가로로_움직이지_않는다(
        cx: &mut TestAppContext,
    ) {
        let names: Vec<String> = (0..300).map(|i| format!("file_{i:03}.txt")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let tree = TempTree::new("details-wheel-axis", &names);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        cx.simulate_resize(gpui::size(px(560.0), px(600.0)));
        cx.run_until_parked();
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        let offsets = |view: &Entity<MoaWindow>, cx: &mut VisualTestContext| {
            view.read_with(cx, |this, _| {
                this.list_scrolls.values().next().map(|scroll| {
                    (
                        f32::from(scroll.columns.offset().x),
                        f32::from(scroll.rows.0.borrow().base_handle.offset().y),
                    )
                })
            })
        };
        wheel(cx, -3.0, false);
        let (x, y) = offsets(&view, cx).expect("목록 스크롤 손잡이");
        assert!(
            y < 0.0,
            "세로 휠에 목록이 내려가지 않았다 — 시험 전제가 맞지 않는다"
        );
        assert_eq!(x, 0.0, "세로 휠에 가로 스크롤이 함께 움직였다");
    }

    #[gpui::test]
    fn 패널_메뉴의_새_폴더가_폴더를_만든다(cx: &mut TestAppContext) {
        let tree = TempTree::new("panel-menu-folder", &["a.txt"]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        click(cx, "panel-menu-0");
        click(cx, "panel-menu-item-new-folder");
        let made = tree.0.join(crate::i18n::create_folder_base());
        assert!(
            settle_until(&view, cx, || made.is_dir()),
            "패널 메뉴의 새 폴더가 폴더를 만들지 않았다"
        );
    }

    #[gpui::test]
    fn 패널_메뉴의_분할이_패널을_나눈다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        click(cx, "panel-menu-0");
        click(cx, "panel-menu-item-split-right");
        assert_eq!(panel_count(&view, cx), 2);
    }

    #[gpui::test]
    fn esc_는_이름을_바꾸지_않는다(cx: &mut TestAppContext) {
        let tree = TempTree::new("rename-esc", &["a.txt"]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        let a = index_of(&view, cx, "a.txt");
        click(cx, leak(format!("row-{a}")));
        cx.simulate_keystrokes("f2");
        cx.run_until_parked();
        cx.simulate_input("바뀐");
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(300));
        assert!(tree.0.join("a.txt").exists(), "Esc 인데 이름이 바뀌었다");
        assert!(!tree.0.join("바뀐.txt").exists());
        assert!(cx.debug_bounds(leak(format!("row-rename-{a}"))).is_none());
    }

    #[gpui::test]
    fn 알림이_있으면_맨_아래_줄에_보이고_지나면_사라진다(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = open(cx);
        assert!(
            cx.debug_bounds("notice-line").is_none(),
            "알림 없이 줄이 섰다"
        );
        view.update(cx, |this, cx| {
            let now = this.started.elapsed().as_secs_f64();
            this.app.notify("되돌릴 작업이 없다".to_owned(), now);
            cx.notify();
        });
        cx.run_until_parked();
        let line = cx
            .debug_bounds("notice-line")
            .expect("알림이 있는데 맨 아래 줄이 서지 않았다");
        let window = view.update(cx, |this, _| this.body.get());
        assert!(
            line.top() >= window.bottom() - px(1.0),
            "알림 줄이 본문 아래에 서지 않았다: {line:?} / {window:?}"
        );
        view.update(cx, |this, cx| {
            this.started -= Duration::from_secs(60);
            cx.notify();
        });
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("notice-line").is_none(),
            "만료된 알림이 남았다"
        );
    }

    #[gpui::test]
    fn 이름_편집은_esc로_취소된다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let before = workspace_name(&view, cx, 0);
        let at = cx
            .debug_bounds("workspace-0")
            .expect("워크스페이스 줄")
            .center();
        cx.simulate_event(gpui::MouseDownEvent {
            button: MouseButton::Left,
            position: at,
            modifiers: Modifiers::none(),
            click_count: 2,
            first_mouse: false,
        });
        cx.simulate_event(gpui::MouseUpEvent {
            button: MouseButton::Left,
            position: at,
            modifiers: Modifiers::none(),
            click_count: 2,
        });
        cx.run_until_parked();
        assert!(
            renaming(&view, cx),
            "두 번 눌러도 이름 편집이 열리지 않았다"
        );
        cx.simulate_input("바뀐이름");
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(!renaming(&view, cx), "Esc 뒤에도 이름 편집이 열려 있다");
        assert_eq!(
            workspace_name(&view, cx, 0),
            before,
            "Esc 가 이름을 확정했다"
        );
    }

    #[gpui::test]
    fn 이름_편집은_커서를_이름_끝에_두고_연다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let before = workspace_name(&view, cx, 0);
        click(cx, "workspace-0");
        cx.simulate_keystrokes("f2");
        cx.run_until_parked();
        cx.simulate_input("XYZ");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(
            workspace_name(&view, cx, 0),
            format!("{before}XYZ"),
            "입력이 이름 끝이 아닌 자리에 들어갔다"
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

    pub(super) fn wait_until(
        view: &Entity<MoaWindow>,
        cx: &mut VisualTestContext,
        done: impl Fn(&mut MoaWindow) -> bool,
    ) -> bool {
        for _ in 0..200 {
            cx.run_until_parked();
            if view.update(cx, |this, cx| {
                this.app.logic(0.0, &this.repaint.clone());
                cx.notify();
                done(this)
            }) {
                cx.run_until_parked();
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        false
    }

    fn active_list_dir(this: &mut MoaWindow) -> String {
        let view = this.app.view_mut();
        let active = view.active();
        view.panel(active)
            .map(|panel| panel.address_view().text)
            .unwrap_or_default()
    }

    #[gpui::test]
    fn 크기_머리를_누르면_크기순으로_바뀐다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let sort = |view: &Entity<MoaWindow>, cx: &mut VisualTestContext| {
            view.update(cx, |this, _| {
                let view = this.app.view_mut();
                let active = view.active();
                view.panel(active).map(|panel| panel.list().sort())
            })
        };
        assert_eq!(
            sort(&view, cx),
            Some((crate::panel::file_list::SortKey::Name, true))
        );
        click(cx, "column-size");
        assert_eq!(
            sort(&view, cx),
            Some((crate::panel::file_list::SortKey::Size, true))
        );
    }

    #[gpui::test]
    fn 폴더_줄을_두_번_누르면_읽은_뒤_그_폴더로_들어간다(
        cx: &mut TestAppContext,
    ) {
        let tree = TempTree::new("t9", &[]);
        let root = tree.0.clone();
        let inner = root.join("안쪽");
        std::fs::create_dir_all(&inner).expect("시험 폴더");
        let (view, cx) = open(cx);
        let repaint = view.read_with(cx, |this, _| this.repaint.clone());
        view.update(cx, |this, _| {
            let view = this.app.view_mut();
            let active = view.active();
            if let Some(panel) = view.panel_mut(active) {
                panel.navigate_to(root.clone(), &repaint);
            }
        });
        let root_text = root.to_string_lossy().into_owned();
        assert!(
            wait_until(&view, cx, |this| {
                let listed = {
                    let view = this.app.view_mut();
                    let active = view.active();
                    view.panel(active).is_some_and(|p| !p.list().is_empty())
                };
                listed && active_list_dir(this) == root_text
            }),
            "시험 폴더를 읽지 못했다"
        );
        let index = view
            .update(cx, |this, _| {
                let view = this.app.view_mut();
                let active = view.active();
                let list = view.panel(active)?.list();
                (0..list.len()).find(|&index| {
                    list.row_view(index, &[crate::ui::list_details::ColumnKind::Name])
                        .is_some_and(|row| row.cells.first().is_some_and(|name| name == "안쪽"))
                })
            })
            .expect("안쪽 줄이 목록에 없다");
        let selector: &'static str = Box::leak(format!("row-{index}").into_boxed_str());
        let bounds = cx.debug_bounds(selector).expect("그 줄이 그려지지 않았다");
        cx.simulate_event(gpui::MouseDownEvent {
            button: MouseButton::Left,
            position: bounds.center(),
            modifiers: Modifiers::none(),
            click_count: 2,
            first_mouse: false,
        });
        cx.simulate_event(gpui::MouseUpEvent {
            button: MouseButton::Left,
            position: bounds.center(),
            modifiers: Modifiers::none(),
            click_count: 2,
        });
        let inner_text = inner.to_string_lossy().into_owned();
        assert!(
            wait_until(&view, cx, |this| active_list_dir(this) == inner_text),
            "두 번 누른 폴더로 들어가지 않았다"
        );
    }

    struct TempTree(PathBuf);

    impl TempTree {
        fn new(tag: &str, files: &[&str]) -> Self {
            let root = std::env::temp_dir().join(format!("moa-{tag}-{}", std::process::id()));
            std::fs::create_dir_all(&root).expect("시험 폴더");
            for name in files {
                std::fs::write(root.join(name), b"x").expect("시험 파일");
            }
            Self(root)
        }
    }

    impl Drop for TempTree {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn open_at<'a>(
        cx: &'a mut TestAppContext,
        root: &std::path::Path,
        mode: ViewMode,
    ) -> (Entity<MoaWindow>, &'a mut VisualTestContext) {
        let (view, cx) = open(cx);
        let repaint = view.read_with(cx, |this, _| this.repaint.clone());
        view.update(cx, |this, _| {
            let view = this.app.view_mut();
            let active = view.active();
            if let Some(panel) = view.panel_mut(active) {
                panel.set_view_mode(mode);
                panel.navigate_to(root.to_path_buf(), &repaint);
            }
        });
        let text = root.to_string_lossy().into_owned();
        assert!(
            wait_until(&view, cx, |this| {
                let view = this.app.view_mut();
                let active = view.active();
                let listed = view.panel(active).is_some_and(|p| !p.list().is_empty());
                listed && active_list_dir(this) == text
            }),
            "시험 폴더를 읽지 못했다"
        );
        (view, cx)
    }

    static SAVED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

    fn record_save(json: &str) -> std::io::Result<()> {
        if let Ok(mut saved) = SAVED.lock() {
            saved.push(json.to_owned());
        }
        Ok(())
    }

    fn saved_view_mode(path: &std::path::Path) -> Option<String> {
        let want = path.to_string_lossy().into_owned();
        let saved = SAVED.lock().ok()?.clone();
        saved.iter().rev().find_map(|json| {
            let value: serde_json::Value = serde_json::from_str(json).ok()?;
            value["workspaces"]
                .as_array()?
                .iter()
                .flat_map(|ws| ws["panels"].as_array().cloned().unwrap_or_default())
                .find(|panel| {
                    panel["tabs"]
                        .as_array()
                        .is_some_and(|tabs| tabs.iter().any(|tab| tab["path"] == want.as_str()))
                })
                .and_then(|panel| panel["view_mode"].as_str().map(str::to_owned))
        })
    }

    #[gpui::test]
    fn 창을_닫으면_마지막_상태를_저장한다(cx: &mut TestAppContext) {
        let tree = TempTree::new("close-save", &["a.txt"]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        view.update(cx, |this, _| {
            this.app
                .use_saver(crate::app::session_saver::SessionSaver::spawn(record_save));
            let view = this.app.view_mut();
            let active = view.active();
            if let Some(panel) = view.panel_mut(active) {
                panel.set_view_mode(ViewMode::List);
            }
        });
        assert!(
            cx.simulate_close(),
            "트레이를 끈 채 닫기는 창을 닫아야 한다"
        );
        assert_eq!(saved_view_mode(&tree.0).as_deref(), Some("list"));
    }

    #[gpui::test]
    fn 빈_폴더에서는_목록_자리에_비어_있다는_안내가_첫_줄_아래에_선다(
        cx: &mut TestAppContext,
    ) {
        let tree = TempTree::new("empty-hint", &[]);
        let (_view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        let hint = cx
            .debug_bounds("list-hint")
            .expect("안내가 그려지지 않았다");
        let first = cx.debug_bounds("row-0").expect("`..` 줄이 그려지지 않았다");
        assert!(
            hint.origin.y >= first.origin.y + first.size.height,
            "안내가 `..` 줄과 겹친다 (안내 {:?}, 첫 줄 {:?})",
            hint.origin,
            first.origin
        );
    }

    #[gpui::test]
    fn 항목이_있으면_목록_자리에_안내가_서지_않는다(cx: &mut TestAppContext) {
        let tree = TempTree::new("no-hint", &["a.txt"]);
        let (_view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        assert!(cx.debug_bounds("row-1").is_some(), "항목 줄이 없다");
        assert!(
            cx.debug_bounds("list-hint").is_none(),
            "항목이 있는데 안내가 섰다"
        );
    }

    fn drive(path: &str, network: bool, offline: bool) -> crate::fs::drives::DriveRow {
        crate::fs::drives::DriveRow {
            path: PathBuf::from(path),
            label: format!("드라이브 ({path})"),
            icon: 0,
            network,
            offline,
        }
    }

    fn tree_setup(
        view: &Entity<MoaWindow>,
        cx: &mut VisualTestContext,
        favorites: &[PathBuf],
        drives: Vec<crate::fs::drives::DriveRow>,
    ) {
        view.update(cx, |this, cx| {
            *this.app.favorites_mut_for_test() =
                crate::app::favorites::FavoriteStore::with_defaults(Vec::new(), favorites.to_vec());
            this.app.replace_drives_for_test(drives);
            let view = this.app.view_mut();
            let active = view.active();
            if let Some(panel) = view.panel_mut(active)
                && !panel.tree_visible()
            {
                panel.toggle_tree();
            }
            cx.notify();
        });
        cx.run_until_parked();
    }

    fn tree_index(
        view: &Entity<MoaWindow>,
        cx: &mut VisualTestContext,
        path: &std::path::Path,
    ) -> usize {
        view.update(cx, |this, _| {
            let active = this.app.view_mut().active();
            let slice = this.tree_rows(active);
            slice
                .rows
                .iter()
                .position(|row| row.path == path)
                .map(|offset| slice.start + offset)
        })
        .expect("트리에 그 줄이 없다")
    }

    pub(super) fn leak(text: String) -> &'static str {
        Box::leak(text.into_boxed_str())
    }

    #[gpui::test]
    fn 즐겨찾기_목록_위에_제목이_서고_드라이브_앞에_구분선이_선다(
        cx: &mut TestAppContext,
    ) {
        let tree = TempTree::new("fav-title", &[]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        tree_setup(
            &view,
            cx,
            std::slice::from_ref(&tree.0),
            vec![drive(r"C:\", false, false)],
        );
        let title = cx
            .debug_bounds("tree-favorites-title")
            .expect("제목이 없다");
        let favorite = cx.debug_bounds("tree-row-0").expect("즐겨찾기 줄이 없다");
        let separator = cx.debug_bounds("tree-separator").expect("구분선이 없다");
        let first_drive = cx.debug_bounds("tree-row-1").expect("드라이브 줄이 없다");
        assert!(
            title.origin.y < favorite.origin.y,
            "제목이 즐겨찾기 위에 있지 않다"
        );
        assert!(separator.origin.y > favorite.origin.y);
        assert!(
            separator.origin.y < first_drive.origin.y,
            "구분선이 드라이브 앞에 있지 않다"
        );
    }

    #[gpui::test]
    fn 즐겨찾기가_없으면_제목과_구분선도_그리지_않는다(
        cx: &mut TestAppContext,
    ) {
        let tree = TempTree::new("fav-none", &[]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        tree_setup(&view, cx, &[], vec![drive(r"C:\", false, false)]);
        assert!(
            cx.debug_bounds("tree-row-0").is_some(),
            "드라이브 줄이 없다"
        );
        assert!(cx.debug_bounds("tree-favorites-title").is_none());
        assert!(cx.debug_bounds("tree-separator").is_none());
    }

    #[gpui::test]
    fn 즐겨찾기를_누르면_그_폴더로_옮겨가고_사라진_즐겨찾기는_옮겨가지_않는다(
        cx: &mut TestAppContext,
    ) {
        let start = TempTree::new("fav-start", &["a.txt"]);
        let target = TempTree::new("fav-target", &["b.txt"]);
        let gone = start.0.join("없어진곳");
        let (view, cx) = open_at(cx, &start.0, ViewMode::Details);
        tree_setup(
            &view,
            cx,
            &[gone.clone(), target.0.clone()],
            vec![drive(r"C:\", false, false)],
        );
        view.update(cx, |this, cx| {
            this.app
                .favorites_mut_for_test()
                .set_missing(std::slice::from_ref(&gone));
            cx.notify();
        });
        cx.run_until_parked();
        let gone_index = tree_index(&view, cx, &gone);
        assert!(
            cx.debug_bounds(leak(format!("tree-missing-{gone_index}")))
                .is_some(),
            "사라진 즐겨찾기가 흐려지지 않았다"
        );
        click(cx, leak(format!("tree-row-{gone_index}")));
        cx.run_until_parked();
        let chose_gone = view.update(cx, |this, _| {
            let view = this.app.view_mut();
            let active = view.active();
            view.panel_mut(active)
                .is_some_and(|panel| panel.tree().is_chosen(&gone))
        });
        assert!(!chose_gone, "사라진 즐겨찾기를 눌렀는데 그쪽으로 옮겨갔다");
        let target_index = tree_index(&view, cx, &target.0);
        click(cx, leak(format!("tree-row-{target_index}")));
        let target_text = target.0.to_string_lossy().into_owned();
        assert!(
            wait_until(&view, cx, |this| active_list_dir(this) == target_text),
            "즐겨찾기를 눌렀는데 그 폴더로 옮겨가지 않았다"
        );
    }

    #[gpui::test]
    fn 끊긴_네트워크_드라이브_줄에만_배지가_붙는다(cx: &mut TestAppContext) {
        let tree = TempTree::new("badge", &[]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        tree_setup(
            &view,
            cx,
            std::slice::from_ref(&tree.0),
            vec![
                drive(r"C:\", false, false),
                drive(r"Q:\", true, true),
                drive(r"R:\", true, false),
            ],
        );
        let q = tree_index(&view, cx, std::path::Path::new(r"Q:\"));
        let r = tree_index(&view, cx, std::path::Path::new(r"R:\"));
        let c = tree_index(&view, cx, std::path::Path::new(r"C:\"));
        let favorite = tree_index(&view, cx, &tree.0);
        assert!(
            cx.debug_bounds(leak(format!("tree-badge-{q}"))).is_some(),
            "끊긴 드라이브에 배지가 없다"
        );
        for index in [r, c, favorite] {
            assert!(
                cx.debug_bounds(leak(format!("tree-badge-{index}")))
                    .is_none(),
                "{index} 번 줄에 배지가 붙었다"
            );
        }
    }

    #[gpui::test]
    fn 열어_본_드라이브의_닿음이_트리_배지로_반영된다(cx: &mut TestAppContext) {
        let tree = TempTree::new("observe", &[]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        tree_setup(&view, cx, &[], vec![drive(r"Q:\", true, false)]);
        let q = tree_index(&view, cx, std::path::Path::new(r"Q:\"));
        assert!(cx.debug_bounds(leak(format!("tree-badge-{q}"))).is_none());
        let repaint = view.read_with(cx, |this, _| this.repaint.clone());
        view.update(cx, |this, _| {
            let view = this.app.view_mut();
            let active = view.active();
            if let Some(panel) = view.panel_mut(active) {
                panel.navigate_to(PathBuf::from(r"Q:\없는폴더"), &repaint);
            }
        });
        assert!(
            wait_until(&view, cx, |this| this
                .app
                .drive_rows()
                .iter()
                .any(|row| row.offline)),
            "열지 못한 드라이브가 끊김으로 반영되지 않았다"
        );
        assert!(cx.debug_bounds(leak(format!("tree-badge-{q}"))).is_some());
    }

    fn active_columns(
        view: &Entity<MoaWindow>,
        cx: &mut VisualTestContext,
    ) -> Vec<(crate::ui::list_details::ColumnKind, f32)> {
        view.update(cx, |this, _| {
            let view = this.app.view_mut();
            let active = view.active();
            view.panel(active)
                .map(|panel| panel.list().display_columns(0.0))
                .unwrap_or_default()
        })
    }

    fn drag_header(cx: &mut VisualTestContext, from: gpui::Point<Pixels>, to: gpui::Point<Pixels>) {
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
    }

    #[gpui::test]
    fn 머리글_열_경계마다_구분선이_선다(cx: &mut TestAppContext) {
        let tree = TempTree::new("header-sep", &["a.txt"]);
        let (_view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        for (index, key) in ["name", "size", "type"].into_iter().enumerate() {
            let cell = cx
                .debug_bounds(leak(format!("column-{key}")))
                .expect("머리글 칸이 없다");
            let line = cx
                .debug_bounds(leak(format!("column-sep-{index}")))
                .unwrap_or_else(|| panic!("{index} 번 경계에 구분선이 없다"));
            let edge = f32::from(cell.origin.x + cell.size.width);
            let at = f32::from(line.center().x);
            assert!(
                (edge - at).abs() <= 1.0,
                "구분선 {at} 이 경계 {edge} 에 있지 않다"
            );
        }
        assert!(
            cx.debug_bounds("column-sep-3").is_none(),
            "마지막 열 오른쪽 끝에 구분선을 그었다"
        );
    }

    #[gpui::test]
    fn 머리글_가운데를_끌면_차례가_바뀐다(cx: &mut TestAppContext) {
        use crate::ui::list_details::ColumnKind;
        let tree = TempTree::new("header-move", &["a.txt"]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        let before = active_columns(&view, cx);
        let from = cx
            .debug_bounds("column-modified")
            .expect("수정일 머리글")
            .center();
        let to = cx
            .debug_bounds("column-size")
            .expect("크기 머리글")
            .center();
        drag_header(cx, from, to);
        let after = active_columns(&view, cx);
        assert_eq!(
            after.iter().map(|(kind, _)| *kind).collect::<Vec<_>>(),
            vec![
                ColumnKind::Name,
                ColumnKind::Modified,
                ColumnKind::Size,
                ColumnKind::Type
            ],
            "가운데를 끌었는데 차례가 그대로다"
        );
        for (kind, width) in &before {
            assert_eq!(
                after
                    .iter()
                    .find(|(other, _)| other == kind)
                    .map(|(_, w)| *w),
                Some(*width),
                "차례를 바꾸는 끌기가 {kind:?} 폭까지 건드렸다"
            );
        }
    }

    #[gpui::test]
    fn 머리글_경계를_끌면_폭만_바뀐다(cx: &mut TestAppContext) {
        let tree = TempTree::new("header-resize", &["a.txt"]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        let before = active_columns(&view, cx);
        let sort = |view: &Entity<MoaWindow>, cx: &mut VisualTestContext| {
            view.update(cx, |this, _| {
                let view = this.app.view_mut();
                let active = view.active();
                view.panel(active).map(|panel| panel.list().sort())
            })
        };
        let sort_before = sort(&view, cx);
        let from = cx
            .debug_bounds("column-handle-0")
            .expect("경계 손잡이")
            .center();
        let to = point(from.x + gpui::px(50.0), from.y);
        drag_header(cx, from, to);
        let after = active_columns(&view, cx);
        assert_eq!(
            after.iter().map(|(kind, _)| *kind).collect::<Vec<_>>(),
            before.iter().map(|(kind, _)| *kind).collect::<Vec<_>>(),
            "경계를 끌었는데 차례가 바뀌었다"
        );
        assert!(
            (after[0].1 - before[0].1 - 50.0).abs() <= 1.0,
            "경계를 끌었는데 폭이 {} → {}",
            before[0].1,
            after[0].1
        );
        assert_eq!(
            sort(&view, cx),
            sort_before,
            "경계를 끌었는데 정렬이 바뀌었다"
        );
    }

    #[gpui::test]
    fn 자세히_보기는_보이는_폴더의_크기를_재어_크기_칸에_채운다(
        cx: &mut TestAppContext,
    ) {
        use crate::ui::list_details::ColumnKind;
        let tree = TempTree::new("folder-size", &[]);
        let inner = tree.0.join("안쪽");
        std::fs::create_dir_all(&inner).expect("시험 폴더");
        std::fs::write(inner.join("b.bin"), vec![0u8; 2048]).expect("시험 파일");
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        let size_of_inner = |this: &mut MoaWindow| {
            let view = this.app.view_mut();
            let active = view.active();
            let panel = view.panel(active)?;
            let mut ignored = Vec::new();
            (0..panel.list().len()).find_map(|index| {
                let row = panel.details_row(
                    index,
                    &[ColumnKind::Name, ColumnKind::Size],
                    &mut ignored,
                )?;
                (row.cells[0] == "안쪽").then(|| row.cells[1].clone())
            })
        };
        assert!(
            wait_until(&view, cx, |this| size_of_inner(this).as_deref()
                == Some("2.00 KB")),
            "폴더 크기가 채워지지 않았다: {:?}",
            view.update(cx, |this, _| size_of_inner(this))
        );
    }

    fn index_of(view: &Entity<MoaWindow>, cx: &mut VisualTestContext, name: &str) -> usize {
        view.update(cx, |this, _| {
            let view = this.app.view_mut();
            let active = view.active();
            let list = view.panel(active)?.list();
            (0..list.len()).find(|&index| {
                list.row_view(index, &[crate::ui::list_details::ColumnKind::Name])
                    .is_some_and(|row| row.cells.first().is_some_and(|cell| cell == name))
            })
        })
        .unwrap_or_else(|| panic!("{name} 줄이 목록에 없다"))
    }

    fn selected_names(view: &Entity<MoaWindow>, cx: &mut VisualTestContext) -> Vec<String> {
        view.update(cx, |this, _| {
            let view = this.app.view_mut();
            let active = view.active();
            view.panel(active)
                .map(|panel| {
                    panel
                        .list()
                        .selected_paths()
                        .iter()
                        .filter_map(|path| path.file_name())
                        .map(|name| name.to_string_lossy().into_owned())
                        .collect()
                })
                .unwrap_or_default()
        })
    }

    fn press(cx: &mut VisualTestContext, at: gpui::Point<Pixels>, count: usize) {
        cx.simulate_event(gpui::MouseDownEvent {
            button: MouseButton::Left,
            position: at,
            modifiers: Modifiers::none(),
            click_count: count,
            first_mouse: false,
        });
        cx.simulate_event(gpui::MouseUpEvent {
            button: MouseButton::Left,
            position: at,
            modifiers: Modifiers::none(),
            click_count: count,
        });
        cx.run_until_parked();
    }

    fn grid_tree(tag: &str) -> TempTree {
        let tree = TempTree::new(tag, &["a.txt", "b.txt"]);
        std::fs::create_dir_all(tree.0.join("안쪽")).expect("시험 폴더");
        tree
    }

    #[gpui::test]
    fn 격자_보기에서_한_번_클릭이_항목을_고른다(cx: &mut TestAppContext) {
        let tree = grid_tree("grid-click");
        let (view, cx) = open_at(cx, &tree.0, ViewMode::MediumIcons);
        let a = index_of(&view, cx, "a.txt");
        click(cx, leak(format!("cell-{a}")));
        assert_eq!(selected_names(&view, cx), vec!["a.txt".to_owned()]);
    }

    #[gpui::test]
    fn 격자_보기에서도_더블클릭이_폴더를_연다(cx: &mut TestAppContext) {
        let tree = grid_tree("grid-open");
        let (view, cx) = open_at(cx, &tree.0, ViewMode::MediumIcons);
        let inner = index_of(&view, cx, "안쪽");
        let at = cx
            .debug_bounds(leak(format!("cell-{inner}")))
            .expect("폴더 칸")
            .center();
        press(cx, at, 2);
        let inner_text = tree.0.join("안쪽").to_string_lossy().into_owned();
        assert!(
            wait_until(&view, cx, |this| active_list_dir(this) == inner_text),
            "앞선 클릭 없이 두 번 누른 폴더로 들어가지 않았다"
        );
    }

    #[gpui::test]
    fn 다른_곳을_누른_직후에도_더블클릭이_폴더를_연다(cx: &mut TestAppContext) {
        let tree = grid_tree("grid-open-after");
        let (view, cx) = open_at(cx, &tree.0, ViewMode::MediumIcons);
        let a = index_of(&view, cx, "a.txt");
        let inner = index_of(&view, cx, "안쪽");
        let elsewhere = cx
            .debug_bounds(leak(format!("cell-{a}")))
            .expect("파일 칸")
            .center();
        press(cx, elsewhere, 1);
        let at = cx
            .debug_bounds(leak(format!("cell-{inner}")))
            .expect("폴더 칸")
            .center();
        press(cx, at, 1);
        press(cx, at, 2);
        let inner_text = tree.0.join("안쪽").to_string_lossy().into_owned();
        assert!(
            wait_until(&view, cx, |this| active_list_dir(this) == inner_text),
            "다른 칸을 누른 뒤 두 번 누른 폴더로 들어가지 않았다"
        );
    }

    #[gpui::test]
    fn 격자_보기의_빈_영역_클릭은_선택을_푼다(cx: &mut TestAppContext) {
        let tree = grid_tree("grid-clear");
        let (view, cx) = open_at(cx, &tree.0, ViewMode::MediumIcons);
        let a = index_of(&view, cx, "a.txt");
        click(cx, leak(format!("cell-{a}")));
        assert_eq!(selected_names(&view, cx), vec!["a.txt".to_owned()]);
        let cell = cx.debug_bounds(leak(format!("cell-{a}"))).expect("파일 칸");
        let empty = point(
            cell.origin.x + gpui::px(20.0),
            cell.origin.y + cell.size.height * 3.0,
        );
        press(cx, empty, 1);
        assert!(
            selected_names(&view, cx).is_empty(),
            "빈 곳을 눌렀는데 선택이 남았다: {:?}",
            selected_names(&view, cx)
        );
    }

    #[gpui::test]
    fn 머리글을_끌어_열을_옮겨도_선택이_풀리지_않는다(cx: &mut TestAppContext) {
        let tree = grid_tree("header-keep");
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        let a = index_of(&view, cx, "a.txt");
        click(cx, leak(format!("row-{a}")));
        let from = cx
            .debug_bounds("column-modified")
            .expect("수정일 머리글")
            .center();
        let to = cx
            .debug_bounds("column-size")
            .expect("크기 머리글")
            .center();
        drag_header(cx, from, to);
        assert_eq!(
            selected_names(&view, cx),
            vec!["a.txt".to_owned()],
            "머리글을 끌었는데 선택이 풀렸다"
        );
    }

    #[gpui::test]
    fn 격자_칸의_썸네일은_비율을_지켜_자리_안에_선다(cx: &mut TestAppContext) {
        let tree = TempTree::new("grid-thumb", &["사진.jpg"]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::LargeIcons);
        let photo = tree.0.join("사진.jpg");
        view.update(cx, |this, cx| {
            let view = this.app.view_mut();
            let active = view.active();
            if let Some(panel) = view.panel_mut(active) {
                panel.thumbs_mut_for_test().accept_for_test(
                    photo.clone(),
                    Some(crate::fs::thumbnail::ThumbnailImage {
                        width: 256,
                        height: 144,
                        rgba: vec![255; 256 * 144 * 4],
                    }),
                );
            }
            cx.notify();
        });
        cx.run_until_parked();
        let index = index_of(&view, cx, "사진.jpg");
        let drawn = cx
            .debug_bounds(leak(format!("thumb-{index}")))
            .expect("썸네일이 그려지지 않았다");
        let (w, h) = (f32::from(drawn.size.width), f32::from(drawn.size.height));
        let slot = ViewMode::LargeIcons.icon_px();
        assert!(w <= slot + 0.5 && h <= slot + 0.5, "자리를 넘었다: {w}×{h}");
        assert!(
            (w / h - 256.0 / 144.0).abs() < 0.05,
            "비율이 깨졌다: {w}×{h}"
        );
    }

    struct SkeletonProbe;

    impl Render for SkeletonProbe {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .child(crate::ui::view::file_list::skeleton(cx))
        }
    }

    #[gpui::test]
    fn 목록_자리표시는_막대_여덟이다(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        let (_view, cx) = cx.add_window_view(|_, _| SkeletonProbe);
        cx.run_until_parked();
        for index in 0..crate::ui::remote_states::SKELETON_BARS {
            let selector: &'static str = Box::leak(format!("skeleton-{index}").into_boxed_str());
            assert!(cx.debug_bounds(selector).is_some(), "{selector} 가 없다");
        }
        assert!(
            cx.debug_bounds("skeleton-8").is_none(),
            "막대가 여덟을 넘었다"
        );
    }

    #[gpui::test]
    fn 마우스_옆_버튼으로_뒤로_앞으로_간다(cx: &mut TestAppContext) {
        let tree = TempTree::new("mouse-nav", &["a.txt"]);
        let inner = tree.0.join("안쪽");
        std::fs::create_dir_all(&inner).expect("시험 하위 폴더");
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        let repaint = view.read_with(cx, |this, _| this.repaint.clone());
        view.update(cx, |this, _| {
            let view = this.app.view_mut();
            let active = view.active();
            if let Some(panel) = view.panel_mut(active) {
                panel.navigate_to(inner.clone(), &repaint);
            }
        });
        let inner_text = inner.to_string_lossy().into_owned();
        assert!(wait_until(&view, cx, |this| active_list_dir(this) == inner_text));
        let press = |cx: &mut VisualTestContext, direction| {
            let at = cx.debug_bounds("row-0").expect("첫 줄").center();
            cx.simulate_event(gpui::MouseDownEvent {
                button: MouseButton::Navigate(direction),
                position: at,
                modifiers: Modifiers::none(),
                click_count: 1,
                first_mouse: false,
            });
            cx.simulate_event(gpui::MouseUpEvent {
                button: MouseButton::Navigate(direction),
                position: at,
                modifiers: Modifiers::none(),
                click_count: 1,
            });
        };
        press(cx, gpui::NavigationDirection::Back);
        let root_text = tree.0.to_string_lossy().into_owned();
        assert!(
            wait_until(&view, cx, |this| active_list_dir(this) == root_text),
            "뒤로 버튼이 이전 폴더로 돌아가지 않았다"
        );
        press(cx, gpui::NavigationDirection::Forward);
        assert!(
            wait_until(&view, cx, |this| active_list_dir(this) == inner_text),
            "앞으로 버튼이 다음 폴더로 가지 않았다"
        );
    }

    #[gpui::test]
    fn 목록_보기는_위에서_아래로_채운다(cx: &mut TestAppContext) {
        let tree = TempTree::new("list-flow", &["a.txt", "b.txt", "c.txt"]);
        let (_view, cx) = open_at(cx, &tree.0, ViewMode::List);
        let first = cx.debug_bounds("cell-0").expect("첫 칸이 그려지지 않았다");
        let second = cx
            .debug_bounds("cell-1")
            .expect("둘째 칸이 그려지지 않았다");
        assert_eq!(
            first.origin.x, second.origin.x,
            "둘째 칸이 같은 열에 있지 않다"
        );
        assert!(
            second.origin.y > first.origin.y,
            "둘째 칸이 아래에 있지 않다"
        );
    }

    #[gpui::test]
    fn 다른_폴더로_가면_목록이_맨_위부터_보인다(cx: &mut TestAppContext) {
        let names: Vec<String> = (0..200).map(|n| format!("f{n:03}.txt")).collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let tree = TempTree::new("scroll-reset", &refs);
        let other = TempTree::new("scroll-other", &refs);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        let list = cx.debug_bounds("row-0").expect("첫 줄이 그려지지 않았다");
        cx.simulate_event(gpui::ScrollEvent {
            position: list.center(),
            delta: gpui::ScrollDelta::Pixels(point(gpui::px(0.0), gpui::px(-2000.0))),
            ..Default::default()
        });
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("row-0").is_none(),
            "굴린 뒤에도 첫 줄이 보인다"
        );
        let repaint = view.read_with(cx, |this, _| this.repaint.clone());
        view.update(cx, |this, _| {
            let view = this.app.view_mut();
            let active = view.active();
            if let Some(panel) = view.panel_mut(active) {
                panel.navigate_to(other.0.clone(), &repaint);
            }
        });
        let text = other.0.to_string_lossy().into_owned();
        assert!(wait_until(&view, cx, |this| active_list_dir(this) == text));
        assert!(
            cx.debug_bounds("row-0").is_some(),
            "새 폴더의 첫 줄이 보이지 않는다"
        );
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

    #[gpui::test]
    fn 두_패널이_열어_본_드라이브가_모두_모인다(cx: &mut TestAppContext) {
        let tree = TempTree::new("two-observe", &[]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        tree_setup(
            &view,
            cx,
            &[],
            vec![drive(r"Q:\", true, false), drive(r"R:\", true, false)],
        );
        cx.simulate_keystrokes("ctrl-alt-right");
        cx.run_until_parked();
        let repaint = view.read_with(cx, |this, _| this.repaint.clone());
        view.update(cx, |this, _| {
            let view = this.app.view_mut();
            for (id, target) in view
                .layout()
                .panel_ids()
                .into_iter()
                .zip([r"Q:\없음", r"R:\없음"])
            {
                if let Some(panel) = view.panel_mut(id) {
                    panel.navigate_to(PathBuf::from(target), &repaint);
                }
            }
        });
        assert!(
            wait_until(&view, cx, |this| this
                .app
                .drive_rows()
                .iter()
                .all(|row| row.offline)),
            "두 패널 가운데 한쪽의 관측만 반영됐다"
        );
    }

    #[gpui::test]
    fn 기본_항목만_있어도_제목과_목록이_그려진다(cx: &mut TestAppContext) {
        let tree = TempTree::new("fav-default", &[]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        tree_setup(&view, cx, &[], vec![drive(r"C:\", false, false)]);
        view.update(cx, |this, cx| {
            *this.app.favorites_mut_for_test() =
                crate::app::favorites::FavoriteStore::with_defaults(
                    [(tree.0.clone(), "바탕 화면".to_owned())],
                    Vec::new(),
                );
            cx.notify();
        });
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("tree-favorites-title").is_some(),
            "기본 항목만 있는데 제목이 없다"
        );
        assert_eq!(
            tree_index(&view, cx, &tree.0),
            0,
            "기본 항목 줄이 맨 위에 없다"
        );
        assert!(cx.debug_bounds("tree-separator").is_some());
    }

    fn 하위_폴더_500개를_펼친_트리<'a>(
        cx: &'a mut TestAppContext,
        tag: &str,
    ) -> (TempTree, Entity<MoaWindow>, &'a mut VisualTestContext) {
        let tree = TempTree::new(tag, &[]);
        for n in 0..500 {
            std::fs::create_dir_all(tree.0.join(format!("d{n:03}"))).expect("하위 폴더");
        }
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        tree_setup(
            &view,
            cx,
            &[],
            vec![drive(&tree.0.to_string_lossy(), false, false)],
        );
        let wake = view.update(cx, |this, _| this.repaint.wake());
        view.update(cx, |this, cx| {
            let active = this.app.view_mut().active();
            if let Some(panel) = this.app.view_mut().panel_mut(active) {
                panel.tree_mut().toggle_local(&tree.0, wake);
            }
            cx.notify();
        });
        assert!(
            wait_until(&view, cx, |this| {
                let active = this.app.view_mut().active();
                this.app
                    .view_mut()
                    .panel(active)
                    .and_then(|panel| panel.tree().loaded_children(&tree.0).map(|c| c.len()))
                    == Some(500)
            }),
            "하위 폴더 500개를 읽지 못했다"
        );
        (tree, view, cx)
    }

    fn 트리_다시_그리기(view: &Entity<MoaWindow>, cx: &mut VisualTestContext) {
        for _ in 0..3 {
            view.update(cx, |_, cx| cx.notify());
            cx.run_until_parked();
        }
    }

    fn 선_트리_줄(cx: &mut VisualTestContext) -> Vec<usize> {
        (0..=500)
            .filter(|n| cx.debug_bounds(leak(format!("tree-row-{n}"))).is_some())
            .collect()
    }

    #[gpui::test]
    fn 트리_가상화_하위_폴더가_많아도_보이는_줄만_만든다(
        cx: &mut TestAppContext,
    ) {
        let (_tree, view, cx) = 하위_폴더_500개를_펼친_트리(cx, "tree-virtual");
        let before = view.update(cx, |this, _| this.app.icons_mut().path_requests());
        트리_다시_그리기(&view, cx);
        let built = 선_트리_줄(cx).len();
        let asked = view.update(cx, |this, _| this.app.icons_mut().path_requests()) - before;
        assert!(built > 0, "트리 줄이 하나도 서지 않았다");
        assert!(built < 150, "하위 폴더 500개 중 {built}줄을 만들었다");
        assert!(asked < 150, "아이콘을 {asked}줄에 물었다");
    }

    #[gpui::test]
    fn 트리를_끝까지_내리면_마지막_줄이_창_안에_선다(cx: &mut TestAppContext) {
        let (_tree, view, cx) = 하위_폴더_500개를_펼친_트리(cx, "tree-scroll");
        트리_다시_그리기(&view, cx);
        let viewport = cx.update(|window, _| window.viewport_size());
        let first = cx.debug_bounds("tree-row-0").expect("첫 줄");
        cx.simulate_event(gpui::ScrollEvent {
            position: first.center(),
            delta: gpui::ScrollDelta::Pixels(point(px(0.0), px(-20000.0))),
            ..Default::default()
        });
        cx.run_until_parked();
        트리_다시_그리기(&view, cx);
        let last = cx
            .debug_bounds("tree-row-500")
            .expect("끝까지 내렸는데 마지막 줄이 서지 않았다");
        assert!(
            f32::from(last.bottom()) <= f32::from(viewport.height),
            "마지막 줄이 창 밖에 있다 — 트리가 스크롤되지 않는다: {last:?}"
        );
        assert!(선_트리_줄(cx).len() < 150, "끝에서 줄을 너무 많이 만들었다");
    }

    #[gpui::test]
    fn 트리_가상화_건너뛴_줄도_높이를_그대로_차지한다(cx: &mut TestAppContext) {
        let (_tree, view, cx) = 하위_폴더_500개를_펼친_트리(cx, "tree-virtual-height");
        트리_다시_그리기(&view, cx);
        let built = 선_트리_줄(cx);
        assert!(
            !built.contains(&500),
            "가상화가 걸리지 않아 이 시험이 재지 못했다"
        );
        let content = cx.debug_bounds("tree").expect("트리 자리");
        let expected = TREE_PAD_TOP * 2.0 + 501.0 * TREE_ROW_HEIGHT;
        assert!(
            (f32::from(content.size.height) - expected).abs() < 0.5,
            "건너뛴 줄 몫의 높이가 어긋났다: {content:?} (기대 {expected})"
        );
        let row0 = cx.debug_bounds("tree-row-0").expect("첫 줄").origin.y;
        let last_built = *built.last().expect("선 줄");
        let row_n = cx
            .debug_bounds(leak(format!("tree-row-{last_built}")))
            .expect("선 마지막 줄")
            .origin
            .y;
        assert!(
            (f32::from(row_n - row0) - last_built as f32 * TREE_ROW_HEIGHT).abs() < 0.5,
            "줄 간격이 어긋났다"
        );
    }

    #[test]
    fn 트리_가상화_보이는_범위는_스크롤_위치를_따라간다() {
        assert_eq!(tree_visible_range(None, 501, false, 800.0), 0..501);
        let near_top = tree_visible_range(Some(160.0), 501, false, 800.0);
        assert_eq!(near_top.start, 0);
        assert!((30..60).contains(&near_top.end), "{near_top:?}");
        let bottom = -(501.0 * TREE_ROW_HEIGHT) + 700.0;
        let near_end = tree_visible_range(Some(bottom), 501, false, 800.0);
        assert_eq!(
            near_end.end, 501,
            "끝까지 내렸는데 마지막 줄이 범위 밖이다: {near_end:?}"
        );
        assert!(near_end.start > 400, "위쪽 줄까지 만든다: {near_end:?}");
        let middle = tree_visible_range(Some(-6000.0), 501, true, 800.0);
        assert!(middle.contains(&250) && middle.len() < 80, "{middle:?}");
        assert_eq!(
            tree_visible_range(Some(-1.0e9), 501, false, 800.0),
            501..501
        );
    }

    #[gpui::test]
    fn 트리_줄에는_셸_아이콘이_붙는다(cx: &mut TestAppContext) {
        let tree = TempTree::new("tree-icon", &[]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        tree_setup(&view, cx, std::slice::from_ref(&tree.0), Vec::new());
        assert!(
            wait_until(&view, cx, |this| {
                let active = this.app.view_mut().active();
                this.tree_rows(active)
                    .rows
                    .iter()
                    .any(|row| row.icon.is_some())
            }),
            "트리 줄에 셸 아이콘이 붙지 않았다"
        );
    }

    #[gpui::test]
    fn 내용_보기_행은_목록_폭을_채우고_세로로만_쌓인다(
        cx: &mut TestAppContext,
    ) {
        let tree = TempTree::new("content-rows", &["a.txt", "b.txt"]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Content);
        let active = view.update(cx, |this, _| this.app.view_mut().active());
        let area = cx
            .debug_bounds(leak(format!("list-area-{}", active.0)))
            .expect("목록 자리");
        let first = cx.debug_bounds("row-0").expect("첫 행");
        let second = cx.debug_bounds("row-1").expect("둘째 행");
        assert!(
            (f32::from(first.size.width) - f32::from(area.size.width)).abs() <= 1.0,
            "행 {first:?} 이 목록 폭 {area:?} 을 채우지 않는다"
        );
        assert_eq!(first.origin.x, second.origin.x, "행이 옆으로 놓였다");
        assert!(
            second.origin.y > first.origin.y,
            "둘째 행이 아래에 있지 않다"
        );
    }

    #[gpui::test]
    fn 로컬_상위_이동을_더블클릭하면_위_폴더로_간다(cx: &mut TestAppContext) {
        let tree = TempTree::new("parent-row", &[]);
        let inner = tree.0.join("안쪽");
        std::fs::create_dir_all(&inner).expect("시험 폴더");
        std::fs::write(inner.join("a.txt"), b"x").expect("시험 파일");
        let (view, cx) = open_at(cx, &inner, ViewMode::Details);
        let parent = index_of(&view, cx, "..");
        let at = cx
            .debug_bounds(leak(format!("row-{parent}")))
            .expect("`..` 줄")
            .center();
        press(cx, at, 2);
        let root = tree.0.to_string_lossy().into_owned();
        assert!(
            wait_until(&view, cx, |this| active_list_dir(this) == root),
            "`..` 을 두 번 눌렀는데 위 폴더로 가지 않았다"
        );
    }

    fn show_tree(view: &Entity<MoaWindow>, cx: &mut VisualTestContext) {
        view.update(cx, |this, cx| {
            let view = this.app.view_mut();
            let active = view.active();
            if let Some(panel) = view.panel_mut(active)
                && !panel.tree_visible()
            {
                panel.toggle_tree();
            }
            cx.notify();
        });
        cx.run_until_parked();
    }

    #[gpui::test]
    fn 보기_버튼은_트리_토글_바로_오른쪽에_선다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let active = view.update(cx, |this, _| this.app.view_mut().active());
        let toggle = cx.debug_bounds("tree-toggle").expect("트리 토글");
        let modes = cx
            .debug_bounds(leak(format!("view-mode-{}", active.0)))
            .expect("상태 줄에 보기 버튼이 없다");
        assert!(
            modes.origin.x > toggle.origin.x,
            "보기 버튼이 트리 토글 왼쪽에 섰다"
        );
        assert!(
            (f32::from(modes.center().y) - f32::from(toggle.center().y)).abs() < 4.0,
            "보기 버튼이 트리 토글과 다른 줄이다"
        );
    }

    #[gpui::test]
    fn 트리_토글은_문구가_아니라_아이콘으로_트리_위쪽_왼쪽_끝에_선다(
        cx: &mut TestAppContext,
    ) {
        let tree = TempTree::new("tree-toggle", &["a.txt"]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        show_tree(&view, cx);
        let toggle = cx.debug_bounds("tree-toggle").expect("트리 토글");
        let column = cx.debug_bounds("tree").expect("트리");
        assert!(
            toggle.origin.x >= column.origin.x
                && toggle.origin.x + toggle.size.width <= column.origin.x + column.size.width,
            "토글이 트리 폭 밖에 있다: 토글 {toggle:?} · 트리 {column:?}"
        );
        assert!(
            toggle.origin.y < column.origin.y,
            "토글이 트리 위에 있지 않다"
        );
        assert!(
            f32::from(toggle.size.width) <= 32.0,
            "토글이 아이콘 하나보다 넓다 — 문구가 붙었다: {toggle:?}"
        );
    }

    #[gpui::test]
    fn 트리는_파일_목록과_같은_높이에서_시작한다(cx: &mut TestAppContext) {
        let tree = TempTree::new("tree-top", &["a.txt"]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        show_tree(&view, cx);
        let column = cx.debug_bounds("tree").expect("트리");
        let header = cx.debug_bounds("details-header").expect("목록 머리글 줄");
        assert!(
            (f32::from(column.origin.y) - f32::from(header.origin.y)).abs() <= 1.0,
            "트리 {column:?} 와 목록 머리글 {header:?} 의 시작 높이가 다르다"
        );
    }

    #[gpui::test]
    fn 보기_버튼에서_고른_모드가_그_탭에_걸린다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        cx.simulate_keystrokes("ctrl-t");
        cx.run_until_parked();
        let mode = |view: &Entity<MoaWindow>, cx: &mut VisualTestContext| {
            view.update(cx, |this, _| {
                let view = this.app.view_mut();
                let active = view.active();
                view.panel(active).map(|panel| panel.view_mode())
            })
        };
        let active = view.update(cx, |this, _| this.app.view_mut().active());
        let before = mode(&view, cx);
        assert_ne!(before, Some(ViewMode::List), "시작 모드가 이미 목록이다");
        click(cx, leak(format!("view-mode-{}", active.0)));
        assert_eq!(mode(&view, cx), before, "버튼만 눌렀는데 모드가 바뀌었다");
        click(cx, "view-mode-item-list");
        assert_eq!(mode(&view, cx), Some(ViewMode::List));
        assert!(
            cx.debug_bounds("view-mode-item-list").is_none(),
            "고른 뒤에도 팝업이 남았다"
        );
        click(cx, "tab-title-0");
        assert_eq!(mode(&view, cx), before, "다른 탭의 모드까지 바뀌었다");
        click(cx, "tab-title-1");
        assert_eq!(
            mode(&view, cx),
            Some(ViewMode::List),
            "고른 탭의 모드가 남지 않았다"
        );
    }

    #[gpui::test]
    fn 보기_팝업은_지금_모드에만_표시를_단다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let (active, current) = view.update(cx, |this, _| {
            let view = this.app.view_mut();
            let active = view.active();
            (active, view.panel(active).map(|panel| panel.view_mode()))
        });
        assert!(current.is_some(), "활성 패널을 찾지 못했다");
        click(cx, leak(format!("view-mode-{}", active.0)));
        let mut checked_rows = 0;
        for mode in ViewMode::ALL {
            let row = leak(format!("view-mode-item-{}", mode.as_key()));
            assert!(cx.debug_bounds(row).is_some(), "팝업에 {row} 행이 없다");
            let checked = cx.debug_bounds(leak(format!("{row}-checked"))).is_some();
            assert_eq!(checked, Some(mode) == current, "{row} 의 표시가 틀렸다");
            checked_rows += usize::from(checked);
        }
        assert_eq!(checked_rows, 1, "체크된 행이 하나가 아니다");
    }

    #[gpui::test]
    fn 누르기만_해도_그_패널이_활성이_된다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        cx.simulate_keystrokes("ctrl-alt-right");
        cx.run_until_parked();
        let (panes, active) = view.update(cx, |this, _| {
            let view = this.app.view_mut();
            (view.layout().panel_ids(), view.active())
        });
        assert_eq!(panes.len(), 2);
        let other = panes
            .into_iter()
            .find(|id| *id != active)
            .expect("다른 패널");
        let at = cx
            .debug_bounds(leak(format!("pane-{}", other.0)))
            .expect("다른 패널이 그려지지 않았다")
            .center();
        cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(
            view.update(cx, |this, _| this.app.view_mut().active()),
            other,
            "누른 패널이 활성이 되지 않았다"
        );
        cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    }

    fn tab_count(view: &Entity<MoaWindow>, cx: &mut VisualTestContext) -> usize {
        view.update(cx, |this, _| {
            let view = this.app.view_mut();
            let active = view.active();
            view.panel(active).map_or(0, |panel| panel.tabs().len())
        })
    }

    fn tab_parts(cx: &mut VisualTestContext, index: usize) -> [gpui::Bounds<Pixels>; 4] {
        ["tab-0", "tab-icon", "tab-title", "tab-close"].map(|part| {
            cx.debug_bounds(leak(format!("{part}-{index}")))
                .unwrap_or_else(|| panic!("{part}-{index} 가 그려지지 않았다"))
        })
    }

    #[gpui::test]
    fn 탭이_줄을_넘치면_휠로_넘겨_새_탭_단추에_닿는다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        for _ in 0..59 {
            cx.simulate_keystrokes("ctrl-t");
        }
        cx.run_until_parked();
        assert_eq!(tab_count(&view, cx), 60);
        let strip = cx.debug_bounds("tab-strip").expect("탭 줄");
        let right = |b: gpui::Bounds<Pixels>| b.origin.x + b.size.width;
        let before = cx.debug_bounds("tab-new").expect("새 탭 단추");
        assert!(
            right(before) > right(strip),
            "탭 60개인데 새 탭 단추가 줄 안에 있다 — 시험 전제가 틀렸다"
        );
        let at = cx
            .debug_bounds("tab-icon-0")
            .expect("첫 탭 아이콘")
            .center();
        cx.simulate_mouse_move(at, None, Modifiers::none());
        for _ in 0..40 {
            cx.simulate_event(gpui::ScrollEvent {
                position: at,
                delta: gpui::ScrollDelta::Lines(point(0.0, -5.0)),
                ..Default::default()
            });
            cx.run_until_parked();
        }
        let after = cx.debug_bounds("tab-new").expect("새 탭 단추");
        assert!(
            right(after) <= right(strip) + gpui::px(1.0),
            "휠로 넘겨도 새 탭 단추가 탭 줄 밖에 있다: 줄 {strip:?} · 단추 {after:?}"
        );
    }

    #[gpui::test]
    fn 닫기_구역_안의_클릭만_닫기로_친다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        cx.simulate_keystrokes("ctrl-t");
        cx.run_until_parked();
        assert_eq!(tab_count(&view, cx), 2);
        click(cx, "tab-title-1");
        click(cx, "tab-icon-1");
        assert_eq!(
            tab_count(&view, cx),
            2,
            "제목·아이콘을 눌렀는데 탭이 닫혔다"
        );
        click(cx, "tab-close-1");
        assert_eq!(tab_count(&view, cx), 1);
    }

    #[gpui::test]
    fn 탭이_많아져도_아이콘과_닫기는_제_크기로_탭_안에_선다(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = open(cx);
        let [_, icon_one, _, close_one] = tab_parts(cx, 0);
        for _ in 0..24 {
            cx.simulate_keystrokes("ctrl-t");
        }
        cx.run_until_parked();
        assert_eq!(tab_count(&view, cx), 25);
        let strip = cx.debug_bounds("tab-strip").expect("탭 줄");
        let last = cx.debug_bounds("tab-0-24").expect("마지막 탭");
        assert!(
            last.origin.x + last.size.width <= strip.origin.x + strip.size.width,
            "탭이 줄어들지 않고 탭 줄 밖으로 넘쳤다: 탭 줄 {strip:?} · 마지막 탭 {last:?}"
        );
        for index in 0..25 {
            let [tab, icon, title, close] = tab_parts(cx, index);
            assert_eq!(
                icon.size, icon_one.size,
                "{index} 번 탭 아이콘이 찌그러졌다"
            );
            assert_eq!(
                close.size, close_one.size,
                "{index} 번 탭 닫기가 찌그러졌다"
            );
            let right = |b: gpui::Bounds<Pixels>| b.origin.x + b.size.width;
            assert!(
                close.origin.x >= tab.origin.x && right(close) <= right(tab),
                "{index} 번 탭 닫기가 탭 밖에 있다"
            );
            assert!(
                right(icon) <= title.origin.x,
                "{index} 번 탭 아이콘과 제목이 겹친다"
            );
            assert!(
                right(title) <= close.origin.x,
                "{index} 번 탭 제목과 닫기가 겹친다"
            );
        }
    }

    fn menu_tree(tag: &str) -> TempTree {
        let tree = TempTree::new(tag, &["가.txt", "나.txt"]);
        std::fs::create_dir_all(tree.0.join("폴더")).expect("시험 하위 폴더");
        tree
    }

    fn open_menu_at<'a>(
        cx: &'a mut TestAppContext,
        root: &std::path::Path,
    ) -> (Entity<MoaWindow>, &'a mut VisualTestContext) {
        let (view, cx) = open_at(cx, root, ViewMode::Details);
        view.update(cx, |this, _| {
            this.app
                .set_menu_worker(crate::fs::shell_menu_worker::ShellMenuWorker::spawn(0))
        });
        (view, cx)
    }

    fn right_click(cx: &mut VisualTestContext, at: gpui::Point<Pixels>) {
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

    fn row_center(
        view: &Entity<MoaWindow>,
        cx: &mut VisualTestContext,
        name: &str,
    ) -> gpui::Point<Pixels> {
        let index = index_of(view, cx, name);
        cx.debug_bounds(leak(format!("row-{index}")))
            .unwrap_or_else(|| panic!("{name} 줄이 그려지지 않았다"))
            .center()
    }

    fn menu_open(cx: &mut VisualTestContext) -> bool {
        cx.debug_bounds("shell-menu").is_some()
    }

    #[gpui::test]
    fn 파일_줄을_우클릭하면_뼈대_메뉴가_곧바로_선다(cx: &mut TestAppContext) {
        let tree = menu_tree("menu-skeleton");
        let (view, cx) = open_menu_at(cx, &tree.0);
        let at = row_center(&view, cx, "가.txt");
        right_click(cx, at);
        assert!(menu_open(cx), "메뉴가 서지 않았다");
        assert!(
            cx.debug_bounds("shell-menu-loading").is_some(),
            "셸 항목을 기다리는 줄이 없다"
        );
        assert!(
            cx.debug_bounds("shell-menu-action-0-disabled").is_none(),
            "고른 파일이 있는데 잘라내기가 흐리다"
        );
        assert!(
            cx.debug_bounds("shell-menu-app-AddFavorite-disabled")
                .is_some(),
            "파일에는 즐겨찾기 줄이 흐려야 한다"
        );
        assert!(cx.debug_bounds("shell-menu-default").is_some());
        assert_eq!(selected_names(&view, cx), ["가.txt"]);
    }

    #[gpui::test]
    fn 빈_자리를_우클릭하면_붙여넣기_줄이_서고_아이콘_줄은_흐리다(
        cx: &mut TestAppContext,
    ) {
        let tree = menu_tree("menu-background");
        let (view, cx) = open_menu_at(cx, &tree.0);
        let id = view.update(cx, |this, _| this.app.view_mut().active().0);
        let area = cx
            .debug_bounds(leak(format!("list-area-{id}")))
            .expect("목록 자리");
        right_click(
            cx,
            gpui::point(area.origin.x + px(40.0), area.bottom() - px(40.0)),
        );
        assert!(menu_open(cx));
        assert!(cx.debug_bounds("shell-menu-app-Paste").is_some());
        assert!(cx.debug_bounds("shell-menu-action-0-disabled").is_some());
        assert!(selected_names(&view, cx).is_empty());
    }

    #[gpui::test]
    fn 줄에_마우스를_얹으면_하위_메뉴가_펼쳐진다(cx: &mut TestAppContext) {
        let tree = menu_tree("menu-hover");
        let (view, cx) = open_menu_at(cx, &tree.0);
        let at = row_center(&view, cx, "가.txt");
        right_click(cx, at);
        assert!(cx.debug_bounds("shell-submenu").is_none());
        let row = cx
            .debug_bounds("shell-menu-virtual-Compress")
            .expect("압축 묶음 줄");
        cx.simulate_mouse_move(row.center(), None, Modifiers::none());
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("shell-submenu-zip").is_some(),
            "얹었는데 압축 하위 메뉴가 펼쳐지지 않았다"
        );
        let other = cx.debug_bounds("shell-menu-default").expect("기본 메뉴 줄");
        cx.simulate_mouse_move(other.center(), None, Modifiers::none());
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("shell-submenu").is_none(),
            "하위 메뉴 없는 줄로 옮겼는데 펼친 것이 남았다"
        );
    }

    #[gpui::test]
    fn 펼친_하위_메뉴는_그_줄_높이에_선다(cx: &mut TestAppContext) {
        let tree = menu_tree("menu-anchor");
        let (view, cx) = open_menu_at(cx, &tree.0);
        let at = row_center(&view, cx, "가.txt");
        right_click(cx, at);
        let row = cx
            .debug_bounds("shell-menu-virtual-Compress")
            .expect("압축 묶음 줄");
        cx.simulate_mouse_move(row.center(), None, Modifiers::none());
        cx.run_until_parked();
        let sub = cx.debug_bounds("shell-submenu").expect("하위 메뉴");
        let first = cx.debug_bounds("shell-submenu-zip").expect("하위 첫 줄");
        assert_eq!(
            sub.origin.y, row.origin.y,
            "하위 팝업이 펼친 줄 높이에 서지 않았다"
        );
        assert!(first.origin.y >= sub.origin.y);
        let main = cx.debug_bounds("shell-menu").expect("메뉴");
        assert!(
            sub.origin.x >= main.right() || sub.right() <= main.origin.x,
            "하위 팝업이 부모를 덮는다"
        );
    }

    #[gpui::test]
    fn 바깥을_누르거나_esc를_치면_메뉴가_닫힌다(cx: &mut TestAppContext) {
        let tree = menu_tree("menu-close");
        let (view, cx) = open_menu_at(cx, &tree.0);
        let at = row_center(&view, cx, "가.txt");
        right_click(cx, at);
        assert!(menu_open(cx));
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(!menu_open(cx), "Esc 로 닫히지 않았다");
        right_click(cx, at);
        assert!(menu_open(cx));
        let menu = cx.debug_bounds("shell-menu").expect("메뉴");
        press(cx, gpui::point(menu.origin.x - px(30.0), menu.origin.y), 1);
        assert!(!menu_open(cx), "바깥을 눌렀는데 닫히지 않았다");
        right_click(cx, at);
        let inside = cx.debug_bounds("shell-menu-action-0").expect("잘라내기 칸");
        cx.simulate_event(gpui::MouseDownEvent {
            button: MouseButton::Left,
            position: inside.center(),
            modifiers: Modifiers::none(),
            click_count: 1,
            first_mouse: false,
        });
        cx.run_until_parked();
        assert!(menu_open(cx), "메뉴 안을 눌렀는데 닫혔다");
    }

    #[gpui::test]
    fn 화면_가장자리에서_연_메뉴가_그_자리에서_닫히지_않는다(
        cx: &mut TestAppContext,
    ) {
        let tree = menu_tree("menu-edge");
        let (view, cx) = open_menu_at(cx, &tree.0);
        let id = view.update(cx, |this, _| this.app.view_mut().active().0);
        let area = cx
            .debug_bounds(leak(format!("list-area-{id}")))
            .expect("목록 자리");
        let corner = gpui::point(area.right() - px(4.0), area.bottom() - px(4.0));
        right_click(cx, corner);
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        assert!(menu_open(cx), "가장자리에서 연 메뉴가 곧바로 닫혔다");
        let menu = cx.debug_bounds("shell-menu").expect("메뉴");
        let size = cx.update(|window, _| window.viewport_size());
        assert!(menu.right() <= size.width && menu.bottom() <= size.height);
        assert!(menu.origin.x < corner.x, "안으로 당겨지지 않았다");
    }

    #[gpui::test]
    fn 아이콘_줄_이름이_칸_안에_들어간다(cx: &mut TestAppContext) {
        let tree = menu_tree("menu-labels");
        let (view, cx) = open_menu_at(cx, &tree.0);
        let at = row_center(&view, cx, "가.txt");
        right_click(cx, at);
        for index in 0..4 {
            let cell = cx
                .debug_bounds(leak(format!("shell-menu-action-{index}")))
                .expect("아이콘 칸");
            let label = cx
                .debug_bounds(leak(format!("shell-menu-action-label-{index}")))
                .expect("아이콘 칸 이름");
            assert!(
                label.size.width > px(0.0),
                "{index} 칸 이름 폭을 재지 못했다"
            );
            assert!(
                label.size.width <= cell.size.width,
                "{index} 칸 이름 {:?} 이 칸 {:?} 을 넘는다",
                label.size.width,
                cell.size.width
            );
        }
    }

    #[gpui::test]
    fn 메뉴의_새_탭에서_열기는_그_폴더를_새_탭으로_연다(
        cx: &mut TestAppContext,
    ) {
        let tree = menu_tree("menu-newtab");
        let (view, cx) = open_menu_at(cx, &tree.0);
        let before = tab_count(&view, cx);
        let at = row_center(&view, cx, "폴더");
        right_click(cx, at);
        click(cx, "shell-menu-app-OpenInNewTab");
        assert!(!menu_open(cx), "고른 뒤에도 메뉴가 남았다");
        assert_eq!(tab_count(&view, cx), before + 1);
    }

    fn tree_menu_on(view: &Entity<MoaWindow>, cx: &mut VisualTestContext, path: &std::path::Path) {
        let index = tree_index(view, cx, path);
        let row = cx
            .debug_bounds(leak(format!("tree-row-{index}")))
            .expect("트리 줄");
        right_click(cx, row.center());
    }

    fn favorites_now(view: &Entity<MoaWindow>, cx: &mut VisualTestContext) -> Vec<PathBuf> {
        view.update(cx, |this, _| {
            this.app
                .favorite_entries()
                .into_iter()
                .map(|entry| entry.path)
                .collect()
        })
    }

    #[gpui::test]
    fn 트리_노드를_우클릭하면_즐겨찾기_메뉴가_뜬다(cx: &mut TestAppContext) {
        let tree = TempTree::new("tree-menu-node", &[]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        tree_setup(&view, cx, &[], vec![drive(r"C:\", false, false)]);
        tree_menu_on(&view, cx, std::path::Path::new(r"C:\"));
        assert!(
            cx.debug_bounds("tree-menu-add").is_some(),
            "메뉴가 뜨지 않았다"
        );
        assert!(cx.debug_bounds("tree-menu-add-disabled").is_none());
        click(cx, "tree-menu-add");
        assert_eq!(favorites_now(&view, cx), [PathBuf::from(r"C:\")]);
    }

    #[gpui::test]
    fn 즐겨찾기_줄의_메뉴는_해제다(cx: &mut TestAppContext) {
        let tree = TempTree::new("tree-menu-remove", &[]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        tree_setup(
            &view,
            cx,
            std::slice::from_ref(&tree.0),
            vec![drive(r"C:\", false, false)],
        );
        tree_menu_on(&view, cx, &tree.0);
        assert!(cx.debug_bounds("tree-menu-add").is_none());
        click(cx, "tree-menu-remove");
        assert!(favorites_now(&view, cx).is_empty(), "해제했는데 남았다");
    }

    #[gpui::test]
    fn 이미_담긴_폴더는_즐겨찾기_줄이_비활성이다(cx: &mut TestAppContext) {
        let tree = TempTree::new("tree-menu-dup", &[]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        tree_setup(
            &view,
            cx,
            &[PathBuf::from(r"C:\")],
            vec![drive(r"C:\", false, false)],
        );
        let slice = view.update(cx, |this, _| {
            let active = this.app.view_mut().active();
            this.tree_rows(active)
        });
        let drive_row = slice
            .rows
            .iter()
            .position(|row| {
                row.path == std::path::Path::new(r"C:\")
                    && matches!(row.kind, TreeRowKind::Drive { .. })
            })
            .map(|offset| slice.start + offset)
            .expect("드라이브 줄");
        let at = cx
            .debug_bounds(leak(format!("tree-row-{drive_row}")))
            .expect("드라이브 줄")
            .center();
        right_click(cx, at);
        assert!(
            cx.debug_bounds("tree-menu-add-disabled").is_some(),
            "이미 담긴 폴더인데 즐겨찾기 줄이 눌린다"
        );
    }

    #[gpui::test]
    fn 기본_항목_줄은_우클릭해도_메뉴가_뜨지_않는다(cx: &mut TestAppContext) {
        let tree = TempTree::new("tree-menu-default", &[]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        tree_setup(&view, cx, &[], vec![drive(r"C:\", false, false)]);
        view.update(cx, |this, cx| {
            *this.app.favorites_mut_for_test() =
                crate::app::favorites::FavoriteStore::with_defaults(
                    vec![(tree.0.clone(), "바탕 화면".to_owned())],
                    Vec::new(),
                );
            cx.notify();
        });
        cx.run_until_parked();
        tree_menu_on(&view, cx, &tree.0);
        assert!(cx.debug_bounds("tree-menu-add").is_none());
        assert!(cx.debug_bounds("tree-menu-remove").is_none());
    }

    #[gpui::test]
    fn 트리를_감추면_열린_메뉴가_닫힌다(cx: &mut TestAppContext) {
        let tree = TempTree::new("tree-menu-hide", &[]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        tree_setup(&view, cx, &[], vec![drive(r"C:\", false, false)]);
        tree_menu_on(&view, cx, std::path::Path::new(r"C:\"));
        assert!(cx.debug_bounds("tree-menu-add").is_some());
        view.update(cx, |this, cx| {
            let view = this.app.view_mut();
            let active = view.active();
            if let Some(panel) = view.panel_mut(active) {
                panel.toggle_tree();
            }
            cx.notify();
        });
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("tree-menu-add").is_none(),
            "트리를 감췄는데 메뉴가 남았다"
        );
        show_tree(&view, cx);
        assert!(
            cx.debug_bounds("tree-menu-add").is_none(),
            "다시 펼치니 메뉴가 되살아났다"
        );
    }

    fn split_at(
        view: &Entity<MoaWindow>,
        cx: &mut VisualTestContext,
        right_dir: &std::path::Path,
    ) -> (u32, u32) {
        cx.simulate_keystrokes("ctrl-alt-right");
        cx.run_until_parked();
        let repaint = view.read_with(cx, |this, _| this.repaint.clone());
        let (left, right) = view.update(cx, |this, _| {
            let mut ids = this.app.view_mut().layout().panel_ids();
            ids.sort_by_key(|id| id.0);
            (ids[0], ids[1])
        });
        view.update(cx, |this, _| {
            if let Some(panel) = this.app.view_mut().panel_mut(right) {
                panel.navigate_to(right_dir.to_path_buf(), &repaint);
            }
        });
        let text = right_dir.to_string_lossy().into_owned();
        assert!(
            wait_until(view, cx, |this| {
                this.app
                    .view_mut()
                    .panel(right)
                    .is_some_and(|p| !p.list().is_empty() && p.address_view().text == text)
            }),
            "오른쪽 패널이 시험 폴더를 읽지 못했다"
        );
        (left.0, right.0)
    }

    fn row_in(
        view: &Entity<MoaWindow>,
        cx: &mut VisualTestContext,
        panel: u32,
        name: &str,
    ) -> gpui::Point<Pixels> {
        let index = view
            .update(cx, |this, _| {
                let list = this.app.view_mut().panel(PanelId(panel))?.list();
                (0..list.len()).find(|&index| {
                    list.row_view(index, &[crate::ui::list_details::ColumnKind::Name])
                        .is_some_and(|row| row.cells.first().is_some_and(|cell| cell == name))
                })
            })
            .unwrap_or_else(|| panic!("{name} 줄이 {panel} 패널에 없다"));
        let area = cx
            .debug_bounds(leak(format!("list-area-{panel}")))
            .expect("목록 자리");
        gpui::point(
            area.origin.x + px(60.0),
            area.origin.y
                + px(crate::ui::view::file_list::ROW_HEIGHT + 4.0)
                + px(crate::ui::view::file_list::ROW_HEIGHT * (index as f32 + 0.5)),
        )
    }

    pub(super) fn drag_to(
        cx: &mut VisualTestContext,
        from: gpui::Point<Pixels>,
        to: gpui::Point<Pixels>,
        shift: bool,
        mid: impl FnOnce(&mut VisualTestContext),
    ) {
        let modifiers = if shift {
            Modifiers::shift()
        } else {
            Modifiers::none()
        };
        cx.simulate_event(gpui::MouseDownEvent {
            button: MouseButton::Left,
            position: from,
            modifiers: Modifiers::none(),
            click_count: 1,
            first_mouse: false,
        });
        for step in 1..=8 {
            let t = step as f32 / 8.0;
            let at = gpui::point(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
            cx.simulate_mouse_move(at, MouseButton::Left, Modifiers::none());
        }
        cx.run_until_parked();
        mid(cx);
        cx.simulate_event(gpui::ModifiersChangedEvent {
            modifiers,
            capslock: Default::default(),
        });
        cx.simulate_event(gpui::MouseUpEvent {
            button: MouseButton::Left,
            position: to,
            modifiers,
            click_count: 1,
        });
        cx.run_until_parked();
    }

    #[gpui::test]
    fn 줄을_다른_패널에_끌어_놓으면_복사한다(cx: &mut TestAppContext) {
        let left = TempTree::new("drag-copy-left", &["가.txt"]);
        let right = TempTree::new("drag-copy-right", &[]);
        let (view, cx) = open_at(cx, &left.0, ViewMode::Details);
        let (l, r) = split_at(&view, cx, &right.0);
        let from = row_in(&view, cx, l, "가.txt");
        let to = row_in(&view, cx, r, "..");
        drag_to(cx, from, to, false, |_| {});
        assert!(
            wait_until(&view, cx, |_| right.0.join("가.txt").exists()),
            "오른쪽 폴더로 복사되지 않았다"
        );
        assert!(left.0.join("가.txt").exists(), "복사인데 원본이 사라졌다");
    }

    #[gpui::test]
    fn shift_를_들고_놓으면_옮긴다(cx: &mut TestAppContext) {
        let left = TempTree::new("drag-move-left", &["나.txt"]);
        let right = TempTree::new("drag-move-right", &[]);
        let (view, cx) = open_at(cx, &left.0, ViewMode::Details);
        let (l, r) = split_at(&view, cx, &right.0);
        let from = row_in(&view, cx, l, "나.txt");
        let to = row_in(&view, cx, r, "..");
        drag_to(cx, from, to, true, |_| {});
        assert!(
            wait_until(&view, cx, |_| right.0.join("나.txt").exists()),
            "옮겨지지 않았다"
        );
        assert!(
            wait_until(&view, cx, |_| !left.0.join("나.txt").exists()),
            "옮겼는데 원본이 남았다"
        );
    }

    #[gpui::test]
    fn 같은_폴더에_놓으면_아무것도_하지_않는다(cx: &mut TestAppContext) {
        let left = TempTree::new("drag-same-left", &["다.txt"]);
        let right = TempTree::new("drag-same-right", &[]);
        let (view, cx) = open_at(cx, &left.0, ViewMode::Details);
        let (l, _) = split_at(&view, cx, &right.0);
        let from = row_in(&view, cx, l, "다.txt");
        let to = row_in(&view, cx, l, "..");
        drag_to(cx, from, to, false, |_| {});
        std::thread::sleep(Duration::from_millis(500));
        let names: Vec<String> = std::fs::read_dir(&left.0)
            .expect("시험 폴더")
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["다.txt"], "같은 폴더에 놓았는데 무엇인가 생겼다");
        assert!(
            std::fs::read_dir(&right.0)
                .expect("시험 폴더")
                .next()
                .is_none()
        );
    }

    #[gpui::test]
    fn 문턱을_넘기_전에는_클릭으로_처리된다(cx: &mut TestAppContext) {
        let left = TempTree::new("drag-threshold-left", &["라.txt", "마.txt"]);
        let right = TempTree::new("drag-threshold-right", &[]);
        let (view, cx) = open_at(cx, &left.0, ViewMode::Details);
        let (l, r) = split_at(&view, cx, &right.0);
        let from = row_in(&view, cx, l, "마.txt");
        drag_to(
            cx,
            from,
            from + gpui::point(px(1.0), px(1.0)),
            false,
            |cx| {
                assert!(
                    cx.debug_bounds("drag-preview").is_none(),
                    "문턱 안에서 끌기가 시작됐다"
                );
                assert!(cx.debug_bounds(leak(format!("drop-target-{r}"))).is_none());
            },
        );
        assert_eq!(
            selected_names(&view, cx),
            ["마.txt"],
            "클릭으로 고르지 않았다"
        );
    }

    #[gpui::test]
    fn 끌고_있을_때만_그_패널을_강조한다(cx: &mut TestAppContext) {
        let left = TempTree::new("drag-hover-left", &["바.txt"]);
        let right = TempTree::new("drag-hover-right", &[]);
        let (view, cx) = open_at(cx, &left.0, ViewMode::Details);
        let (l, r) = split_at(&view, cx, &right.0);
        assert!(cx.debug_bounds(leak(format!("drop-target-{r}"))).is_none());
        let from = row_in(&view, cx, l, "바.txt");
        let to = row_in(&view, cx, r, "..");
        drag_to(cx, from, to, false, |cx| {
            assert!(
                cx.debug_bounds(leak(format!("drop-target-{r}"))).is_some(),
                "끄는 중인데 놓일 패널이 강조되지 않았다"
            );
            assert!(
                cx.debug_bounds(leak(format!("drop-target-{l}"))).is_none(),
                "끌어 온 패널까지 강조됐다"
            );
            assert!(
                cx.debug_bounds("drag-preview").is_some(),
                "끌기 미리보기가 없다"
            );
        });
        assert!(
            cx.debug_bounds(leak(format!("drop-target-{r}"))).is_none(),
            "놓은 뒤에도 강조가 남았다"
        );
    }

    fn select_two(view: &Entity<MoaWindow>, cx: &mut VisualTestContext, a: &str, b: &str) {
        let id = view.update(cx, |this, _| this.app.view_mut().active().0);
        let first = row_in(view, cx, id, a);
        let second = row_in(view, cx, id, b);
        cx.simulate_click(first, Modifiers::none());
        cx.simulate_click(second, Modifiers::control());
        cx.run_until_parked();
    }

    #[gpui::test]
    fn 둘을_고르고_f2_를_누르면_일괄_이름_대화가_열린다(
        cx: &mut TestAppContext,
    ) {
        let tree = TempTree::new("bulk-open", &["a.txt", "b.txt"]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        select_two(&view, cx, "a.txt", "b.txt");
        cx.simulate_keystrokes("f2");
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("bulk-rename").is_some(),
            "일괄 이름 대화가 열리지 않았다"
        );
        assert!(!renaming_row(&view, cx), "줄 편집까지 열렸다");
    }

    fn renaming_row(view: &Entity<MoaWindow>, cx: &mut VisualTestContext) -> bool {
        view.read_with(cx, |this, _| this.row_rename.is_some())
    }

    #[gpui::test]
    fn 하나를_고르면_일괄_대화가_아니라_줄_편집이다(cx: &mut TestAppContext) {
        let tree = TempTree::new("bulk-single", &["a.txt", "b.txt"]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        let id = view.update(cx, |this, _| this.app.view_mut().active().0);
        let first = row_in(&view, cx, id, "a.txt");
        cx.simulate_click(first, Modifiers::none());
        cx.simulate_keystrokes("f2");
        cx.run_until_parked();
        assert!(cx.debug_bounds("bulk-rename").is_none());
        assert!(renaming_row(&view, cx), "줄 편집이 열리지 않았다");
    }

    #[gpui::test]
    fn 일괄_이름_대화에서_적용하면_이름이_바뀐다(cx: &mut TestAppContext) {
        let tree = TempTree::new("bulk-apply", &["a1.txt", "a2.txt"]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        select_two(&view, cx, "a1.txt", "a2.txt");
        cx.simulate_keystrokes("f2");
        cx.run_until_parked();
        click(cx, "bulk-field-find");
        cx.simulate_input("a");
        click(cx, "bulk-field-with");
        cx.simulate_input("z");
        assert!(
            wait_until(&view, cx, |this| this.app.bulk_apply_enabled()),
            "적용이 열리지 않았다"
        );
        click(cx, "bulk-rename-button-0");
        assert!(
            wait_until(&view, cx, |_| tree.0.join("z1.txt").exists()),
            "이름이 바뀌지 않았다"
        );
        assert!(wait_until(&view, cx, |_| tree.0.join("z2.txt").exists()));
        assert!(
            cx.debug_bounds("bulk-rename").is_none(),
            "적용한 뒤에도 대화가 남았다"
        );
    }

    fn workspace_count(view: &Entity<MoaWindow>, cx: &mut VisualTestContext) -> usize {
        view.update(cx, |this, _| this.app.workspace_list().len())
    }

    fn ask_delete_second(view: &Entity<MoaWindow>, cx: &mut VisualTestContext) {
        click(cx, "sidebar-add");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(workspace_count(view, cx), 2);
        let card = cx.debug_bounds("workspace-1").expect("둘째 카드");
        right_click(cx, card.center());
        click(cx, "workspace-menu-delete");
        assert!(
            cx.debug_bounds("workspace-delete").is_some(),
            "확인 대화가 뜨지 않았다"
        );
        assert_eq!(workspace_count(view, cx), 2, "묻기 전에 지웠다");
    }

    #[gpui::test]
    fn 워크스페이스_삭제는_확인한_뒤에만_지운다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        ask_delete_second(&view, cx);
        click(cx, "workspace-delete-button-0");
        assert_eq!(workspace_count(&view, cx), 1);
        assert!(cx.debug_bounds("workspace-delete").is_none());
    }

    #[gpui::test]
    fn 확인_대화에서_esc_는_지우지_않는다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        ask_delete_second(&view, cx);
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("workspace-delete").is_none(),
            "Esc 로 닫히지 않았다"
        );
        assert_eq!(workspace_count(&view, cx), 2, "Esc 인데 지웠다");
    }

    fn palette_open(view: &Entity<MoaWindow>, cx: &mut VisualTestContext) -> Vec<Target> {
        cx.simulate_keystrokes("ctrl-p");
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("palette").is_some(),
            "팔레트가 열리지 않았다"
        );
        view.read_with(cx, |this, _| this.app.palette_shown())
    }

    fn palette_chosen(view: &Entity<MoaWindow>, cx: &mut VisualTestContext) -> Vec<Target> {
        view.read_with(cx, |this, _| this.app.palette_log.clone())
    }

    #[gpui::test]
    fn 열면_후보를_그린다(cx: &mut TestAppContext) {
        let tree = TempTree::new("palette-rows", &[]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        let shown = palette_open(&view, cx);
        assert!(shown.len() >= 2, "후보가 모이지 않았다: {shown:?}");
        for row in 0..shown.len() {
            assert!(
                cx.debug_bounds(leak(format!("palette-row-{row}")))
                    .is_some(),
                "{row} 번째 후보 줄이 그려지지 않았다"
            );
        }
        assert!(cx.debug_bounds("palette-input").is_some());
    }

    #[gpui::test]
    fn 질의를_치면_걸리는_줄만_남고_enter_가_그것을_고른다(
        cx: &mut TestAppContext,
    ) {
        let start = TempTree::new("palette-start", &[]);
        let goal = TempTree::new("palette-goal", &[]);
        let (view, cx) = open_at(cx, &start.0, ViewMode::Details);
        let goal_path = goal.0.clone();
        view.update(cx, |this, _| {
            this.app
                .apply_favorite(crate::app::favorites::FavoriteAction::Add(goal_path))
        });
        palette_open(&view, cx);
        cx.simulate_input("moa-palette-goal");
        cx.run_until_parked();
        let shown = view.read_with(cx, |this, _| this.app.palette_shown());
        assert_eq!(
            shown,
            vec![Target::Path(goal.0.clone())],
            "걸리는 줄만 남지 않았다"
        );
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(
            palette_chosen(&view, cx),
            vec![Target::Path(goal.0.clone())]
        );
        assert!(
            cx.debug_bounds("palette").is_none(),
            "고른 뒤에도 열려 있다"
        );
        let want = goal.0.display().to_string();
        assert!(
            wait_until(&view, cx, |this| active_list_dir(this) == want),
            "활성 패널이 고른 폴더로 가지 않았다"
        );
    }

    #[gpui::test]
    fn 아래_화살표와_enter_로_둘째_후보를_고른다(cx: &mut TestAppContext) {
        let tree = TempTree::new("palette-arrow", &[]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        let shown = palette_open(&view, cx);
        assert!(shown.len() >= 2);
        cx.simulate_keystrokes("down");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(palette_chosen(&view, cx), vec![shown[1].clone()]);
        assert!(cx.debug_bounds("palette").is_none());
    }

    #[gpui::test]
    fn esc_는_고르지_않고_닫는다(cx: &mut TestAppContext) {
        let tree = TempTree::new("palette-esc", &[]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        palette_open(&view, cx);
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(cx.debug_bounds("palette").is_none(), "Esc 로 닫히지 않았다");
        assert!(palette_chosen(&view, cx).is_empty(), "Esc 인데 골랐다");
    }

    fn compare_pair_on<'a>(
        cx: &'a mut TestAppContext,
        tag: &str,
    ) -> (
        Entity<MoaWindow>,
        &'a mut VisualTestContext,
        TempTree,
        TempTree,
    ) {
        let left = TempTree::new(&format!("{tag}-l"), &["same.txt", "left-only.txt"]);
        let right = TempTree::new(&format!("{tag}-r"), &["same.txt"]);
        std::fs::write(left.0.join("diff.txt"), b"abc").expect("시험 파일");
        std::fs::write(right.0.join("diff.txt"), b"abcde").expect("시험 파일");
        let (view, cx) = open_at(cx, &left.0, ViewMode::Details);
        split_at(&view, cx, &right.0);
        click(cx, "panel-menu-0");
        click(cx, "panel-menu-item-compare");
        assert!(
            wait_until(&view, cx, |this| {
                this.app
                    .view_mut()
                    .panel(PanelId(0))
                    .is_some_and(|panel| panel.compare_counts().is_some())
            }),
            "비교 표시가 서지 않았다"
        );
        (view, cx, left, right)
    }

    fn row_index(view: &Entity<MoaWindow>, cx: &mut VisualTestContext, name: &str) -> usize {
        view.update(cx, |this, _| {
            let list = this.app.view_mut().panel(PanelId(0))?.list();
            (0..list.len()).find(|&index| {
                list.row_view(index, &[crate::ui::list_details::ColumnKind::Name])
                    .is_some_and(|row| row.cells.first().is_some_and(|cell| cell == name))
            })
        })
        .unwrap_or_else(|| panic!("{name} 줄이 없다"))
    }

    #[gpui::test]
    fn 비교_강조는_자세히_보기_행에_칠해진다(cx: &mut TestAppContext) {
        let (view, cx, _l, _r) = compare_pair_on(cx, "cmp-details");
        let only = row_index(&view, cx, "left-only.txt");
        let diff = row_index(&view, cx, "diff.txt");
        let same = row_index(&view, cx, "same.txt");
        assert!(
            cx.debug_bounds(leak(format!("row-{only}-compare-only")))
                .is_some(),
            "한쪽에만 있는 행이 칠해지지 않았다"
        );
        assert!(
            cx.debug_bounds(leak(format!("row-{diff}-compare-diff")))
                .is_some(),
            "다른 행이 칠해지지 않았다"
        );
        assert!(
            cx.debug_bounds(leak(format!("row-{same}-compare-only")))
                .is_none()
        );
        assert!(
            cx.debug_bounds(leak(format!("row-{same}-compare-diff")))
                .is_none()
        );
    }

    #[gpui::test]
    fn 비교_강조는_격자_칸에_칠해진다(cx: &mut TestAppContext) {
        let (view, cx, _l, _r) = compare_pair_on(cx, "cmp-grid");
        view.update(cx, |this, cx| {
            if let Some(panel) = this.app.view_mut().panel_mut(PanelId(0)) {
                panel.list_mut().set_view_mode(ViewMode::LargeIcons);
            }
            cx.notify();
        });
        cx.run_until_parked();
        let only = row_index(&view, cx, "left-only.txt");
        let diff = row_index(&view, cx, "diff.txt");
        assert!(
            cx.debug_bounds(leak(format!("cell-{only}-compare-only")))
                .is_some(),
            "한쪽에만 있는 칸이 칠해지지 않았다"
        );
        assert!(
            cx.debug_bounds(leak(format!("cell-{diff}-compare-diff")))
                .is_some(),
            "다른 칸이 칠해지지 않았다"
        );
    }

    #[gpui::test]
    fn 비교_중이면_상태_줄에_요약이_선다(cx: &mut TestAppContext) {
        let (_view, cx, _l, _r) = compare_pair_on(cx, "cmp-status");
        assert!(
            cx.debug_bounds("status-compare-0").is_some(),
            "왼쪽 상태 줄에 비교 요약이 없다"
        );
        assert!(cx.debug_bounds("status-compare-1").is_some());
    }

    #[gpui::test]
    fn 비교가_켜지면_한쪽에만_있는_것_선택이_선다(cx: &mut TestAppContext) {
        let (view, cx, _l, _r) = compare_pair_on(cx, "cmp-select");
        click(cx, "panel-menu-0");
        assert!(
            cx.debug_bounds("panel-menu-item-compare-checked").is_some(),
            "켜진 비교 줄에 체크가 없다"
        );
        click(cx, "panel-menu-item-compare-only");
        let picked = view.update(cx, |this, _| {
            this.app
                .view_mut()
                .panel(PanelId(0))
                .map(|panel| panel.list().selected_paths())
                .unwrap_or_default()
        });
        assert_eq!(picked, vec![_l.0.join("left-only.txt")]);
    }

    #[gpui::test]
    fn 비교_줄은_후보가_없으면_흐리다(cx: &mut TestAppContext) {
        let (_, cx) = open(cx);
        click(cx, "panel-menu-0");
        assert!(
            cx.debug_bounds("panel-menu-item-compare-disabled")
                .is_some()
        );
    }

    #[gpui::test]
    fn 비교_줄은_후보가_여럿이면_하위_메뉴다(cx: &mut TestAppContext) {
        let tree = TempTree::new("cmp-pick", &["a.txt"]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        cx.simulate_keystrokes("ctrl-alt-right");
        cx.run_until_parked();
        cx.simulate_keystrokes("ctrl-alt-right");
        cx.run_until_parked();
        assert_eq!(panel_count(&view, cx), 3);
        click(cx, "panel-menu-0");
        assert!(
            cx.debug_bounds("panel-menu-item-compare").is_none(),
            "후보가 여럿인데 바로 켜는 줄이다"
        );
        let refresh = cx
            .debug_bounds("panel-menu-item-refresh")
            .expect("새로 고침 줄");
        let next = cx
            .debug_bounds("panel-menu-item-new-file")
            .expect("새 파일 줄");
        let gap = next.top() - refresh.bottom();
        let below = point(refresh.center().x, refresh.bottom() + gap * 0.3);
        cx.simulate_mouse_move(below, None, Modifiers::none());
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("panel-menu-compare-1").is_some(),
            "하위 메뉴에 후보 패널이 없다"
        );
    }

    #[gpui::test]
    fn 셸_메뉴를_쓸_수_없으면_본문_위에_알린다(cx: &mut TestAppContext) {
        let (_view, cx) = open(cx);
        assert!(
            cx.debug_bounds("shell-unavailable").is_some(),
            "COM 이 없는데 셸 메뉴 알림이 없다"
        );
    }

    #[gpui::test]
    fn space_는_미리보기_토글이다(cx: &mut TestAppContext) {
        let tree = TempTree::new("preview-toggle", &["a.txt"]);
        let (_view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        cx.simulate_keystrokes("space");
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("preview-pane").is_some(),
            "Space 로 미리보기 창이 열리지 않았다"
        );
        cx.simulate_keystrokes("space");
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("preview-pane").is_none(),
            "다시 Space 인데 닫히지 않았다"
        );
    }

    #[gpui::test]
    fn delete_는_고른_파일을_지우라고_워커에_요청한다(cx: &mut TestAppContext) {
        let tree = TempTree::new("delete-request", &["a.txt", "b.txt"]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        view.update(cx, |this, _| this.app.delete_log = Some(Vec::new()));
        let id = view.update(cx, |this, _| this.app.view_mut().active().0);
        let row = row_in(&view, cx, id, "a.txt");
        cx.simulate_click(row, Modifiers::none());
        cx.simulate_keystrokes("delete");
        cx.simulate_keystrokes("shift-delete");
        cx.run_until_parked();
        let log = view.read_with(cx, |this, _| this.app.delete_log.clone());
        let a = tree.0.join("a.txt");
        assert_eq!(
            log,
            Some(vec![(vec![a.clone()], false), (vec![a.clone()], true)]),
            "Delete·Shift+Delete 가 그 파일을 휴지통·영구 삭제로 요청하지 않았다"
        );
        assert!(a.exists(), "시험이 실제로 지웠다");
    }

    #[gpui::test]
    fn 미리보기를_닫으면_패널이_원래_폭으로_돌아온다(cx: &mut TestAppContext) {
        let tree = TempTree::new("preview-relayout", &["a.txt"]);
        let (_view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        let redraw = |cx: &mut VisualTestContext| {
            cx.update(|window, cx| window.simulate_next_frame(cx));
            cx.run_until_parked();
        };
        let before = cx.debug_bounds("pane-0").expect("패널").size.width;
        cx.simulate_keystrokes("space");
        cx.run_until_parked();
        redraw(cx);
        let open = cx.debug_bounds("pane-0").expect("패널").size.width;
        assert!(open < before, "미리보기를 열었는데 패널이 줄지 않았다");
        cx.simulate_keystrokes("space");
        cx.run_until_parked();
        redraw(cx);
        let after = cx.debug_bounds("pane-0").expect("패널").size.width;
        assert_eq!(after, before, "닫은 뒤 패널이 원래 폭으로 돌아오지 않았다");
    }

    #[gpui::test]
    fn 열면_사유_문구를_그린다(cx: &mut TestAppContext) {
        let tree = TempTree::new("preview-reason", &["a.txt"]);
        let (_view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        cx.simulate_keystrokes("space");
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("preview-nothing").is_some(),
            "고른 파일이 없는데 사유 문구가 없다"
        );
    }

    #[gpui::test]
    fn 미리보기_왼쪽_가장자리를_끌면_폭이_바뀐다(cx: &mut TestAppContext) {
        let tree = TempTree::new("preview-resize", &["a.txt"]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        cx.simulate_keystrokes("space");
        cx.run_until_parked();
        let edge = cx
            .debug_bounds("preview-resize")
            .expect("가장자리")
            .center();
        let before = view.read_with(cx, |this, _| this.app.preview().width());
        cx.simulate_mouse_down(edge, MouseButton::Left, Modifiers::none());
        let to = point(edge.x - px(80.0), edge.y);
        cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        let after = view.read_with(cx, |this, _| this.app.preview().width());
        assert!((after - before - 80.0).abs() < 1.0, "폭 {before} → {after}");
    }

    #[gpui::test]
    fn 수식_키를_든_space_는_받지_않는다(cx: &mut TestAppContext) {
        let tree = TempTree::new("preview-modifier", &["a.txt"]);
        let (_view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        for keys in ["shift-space", "alt-space", "ctrl-space"] {
            cx.simulate_keystrokes(keys);
            cx.run_until_parked();
            assert!(
                cx.debug_bounds("preview-pane").is_none(),
                "{keys} 로 미리보기가 열렸다"
            );
        }
    }

    fn os_drop(cx: &mut VisualTestContext, at: gpui::Point<Pixels>, paths: Vec<PathBuf>) {
        cx.simulate_event(gpui::FileDropEvent::Entered {
            position: at,
            paths: gpui::ExternalPaths(paths.into_iter().collect()),
        });
        cx.simulate_event(gpui::FileDropEvent::Pending { position: at });
        cx.run_until_parked();
        cx.simulate_event(gpui::FileDropEvent::Submit { position: at });
        cx.run_until_parked();
    }

    #[gpui::test]
    fn 바깥에서_끌어온_파일을_패널에_놓으면_그_폴더로_복사한다(
        cx: &mut TestAppContext,
    ) {
        let outside = TempTree::new("os-drop-src", &["밖.txt"]);
        let target = TempTree::new("os-drop-dst", &[]);
        let (view, cx) = open_at(cx, &target.0, ViewMode::Details);
        let id = view.update(cx, |this, _| this.app.view_mut().active().0);
        let area = cx
            .debug_bounds(leak(format!("list-area-{id}")))
            .expect("목록 자리");
        os_drop(cx, area.center(), vec![outside.0.join("밖.txt")]);
        assert!(
            wait_until(&view, cx, |_| target.0.join("밖.txt").exists()),
            "끌어온 파일이 그 폴더로 복사되지 않았다"
        );
        assert!(
            outside.0.join("밖.txt").exists(),
            "복사인데 원본이 사라졌다"
        );
    }

    #[gpui::test]
    fn 키보드를_쓴_직후에_끌어온_파일도_받는다(cx: &mut TestAppContext) {
        let outside = TempTree::new("key-drop-src", &["밖.txt"]);
        let target = TempTree::new("key-drop-dst", &[]);
        let (view, cx) = open_at(cx, &target.0, ViewMode::Details);
        let id = view.update(cx, |this, _| this.app.view_mut().active().0);
        let area = cx
            .debug_bounds(leak(format!("list-area-{id}")))
            .expect("목록 자리");
        cx.simulate_keystrokes("escape");
        assert!(cx.update(|window, _| window.last_input_was_keyboard()));
        os_drop(cx, area.center(), vec![outside.0.join("밖.txt")]);
        assert!(
            wait_until(&view, cx, |_| target.0.join("밖.txt").exists()),
            "키보드를 쓴 뒤 끌어온 파일이 버려졌다"
        );
    }

    #[gpui::test]
    fn 내보내기_끌기_중_자기_창에_놓으면_복사하지_않는다(
        cx: &mut TestAppContext,
    ) {
        let outside = TempTree::new("self-drop-src", &["밖.txt"]);
        let target = TempTree::new("self-drop-dst", &["a.txt"]);
        let (view, cx) = open_at(cx, &target.0, ViewMode::Details);
        let id = view.update(cx, |this, _| this.app.view_mut().active());
        let hovered: Rc<Cell<Option<Option<PanelId>>>> = Rc::default();
        view.update(cx, |this, cx| {
            let entity = cx.entity();
            let hovered = hovered.clone();
            let dropped = outside.0.join("밖.txt");
            this.modal_runner = Some(Rc::new(move |job, async_cx| {
                if matches!(job, ModalJob::Export { .. }) {
                    entity.update(async_cx, |this, cx| {
                        this.hover_drop(id, true, cx);
                        hovered.set(Some(this.drop_hover));
                        this.app.os_drop(id, vec![dropped.clone()]);
                    });
                }
                ModalDone::Nothing
            }));
            this.app.queue_modals_for_test(&target.0);
            cx.notify();
        });
        for _ in 0..6 {
            cx.run_until_parked();
            view.update(cx, |_, cx| cx.notify());
        }
        assert_eq!(
            hovered.get(),
            Some(None),
            "내보내기 끌기 중 자기 창에 놓기 강조가 섰다"
        );
        assert!(
            !wait_until(&view, cx, |_| target.0.join("밖.txt").exists()),
            "내보내기 끌기 중 자기 창에 놓은 파일이 복사됐다"
        );
    }

    #[gpui::test]
    fn 끌어온_파일이_패널_밖이면_아무것도_하지_않는다(cx: &mut TestAppContext) {
        let outside = TempTree::new("os-drop-miss-src", &["밖.txt"]);
        let target = TempTree::new("os-drop-miss-dst", &[]);
        let (_view, cx) = open_at(cx, &target.0, ViewMode::Details);
        let side = cx.debug_bounds("sidebar-add").expect("사이드바");
        os_drop(cx, side.center(), vec![outside.0.join("밖.txt")]);
        std::thread::sleep(Duration::from_millis(500));
        assert!(
            !target.0.join("밖.txt").exists(),
            "패널 밖에 놓았는데 복사됐다"
        );
    }

    #[gpui::test]
    fn 창_밖으로_나가면_내보내기를_한_번만_요청한다(cx: &mut TestAppContext) {
        let tree = TempTree::new("export-drag", &["보낼.txt"]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        let id = view.update(cx, |this, _| this.app.view_mut().active().0);
        let from = row_in(&view, cx, id, "보낼.txt");
        cx.simulate_event(gpui::MouseDownEvent {
            button: MouseButton::Left,
            position: from,
            modifiers: Modifiers::none(),
            click_count: 1,
            first_mouse: false,
        });
        for x in [20.0, 0.0, -30.0, -60.0, -90.0] {
            cx.simulate_mouse_move(
                gpui::point(px(x), from.y),
                MouseButton::Left,
                Modifiers::none(),
            );
            cx.run_until_parked();
        }
        assert!(
            !cx.update(|_, cx| cx.has_active_drag()),
            "앱 안 끌기가 남았다"
        );
        let log = view.update(cx, |this, _| this.app.export_log().to_vec());
        assert_eq!(
            log,
            vec![vec![tree.0.join("보낼.txt")]],
            "내보내기 요청이 한 번이 아니다"
        );
    }

    #[gpui::test]
    fn 모달이_도는_동안_전경_작업이_앱을_빌려도_죽지_않는다(
        cx: &mut TestAppContext,
    ) {
        let tree = TempTree::new("modal-borrow", &["a.txt"]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        let opened: Rc<std::cell::RefCell<Vec<&'static str>>> = Rc::default();
        view.update(cx, |this, cx| {
            let opened = opened.clone();
            this.modal_runner = Some(Rc::new(move |job, async_cx| {
                async_cx.update(|cx| cx.refresh_windows());
                opened.borrow_mut().push(match job {
                    ModalJob::ShowMore { .. } => "표준 메뉴",
                    ModalJob::Export { .. } => "끌기 내보내기",
                    ModalJob::SiteFile { .. } => "사이트 파일 대화",
                });
                ModalDone::Nothing
            }));
            this.app.queue_modals_for_test(&tree.0);
            cx.notify();
        });
        for _ in 0..6 {
            cx.run_until_parked();
            view.update(cx, |_, cx| cx.notify());
        }
        assert_eq!(
            *opened.borrow(),
            ["표준 메뉴", "끌기 내보내기", "사이트 파일 대화"],
            "세 모달이 차례로 열리며 앱을 빌리지 못했다"
        );
    }

    #[gpui::test]
    fn 즐겨찾기를_끌어_차례를_바꾼다(cx: &mut TestAppContext) {
        let root = TempTree::new("fav-drag", &[]);
        let dirs: Vec<PathBuf> = ["가", "나", "다"]
            .iter()
            .map(|name| {
                let dir = root.0.join(name);
                std::fs::create_dir_all(&dir).expect("시험 폴더");
                dir
            })
            .collect();
        let (view, cx) = open_at(cx, &root.0, ViewMode::Details);
        tree_setup(&view, cx, &dirs, vec![drive(r"C:\", false, false)]);
        let first = tree_index(&view, cx, &dirs[0]);
        let last = tree_index(&view, cx, &dirs[2]);
        let from = cx
            .debug_bounds(leak(format!("tree-row-{first}")))
            .expect("첫 즐겨찾기")
            .center();
        let target = cx
            .debug_bounds(leak(format!("tree-row-{last}")))
            .expect("마지막 즐겨찾기");
        let to = gpui::point(target.center().x, target.bottom() - px(3.0));
        drag_to(cx, from, to, false, |cx| {
            let line = cx.debug_bounds("tree-insert-line").expect("놓일 자리 선");
            assert!(
                (line.center().y - target.bottom()).abs() <= px(2.0),
                "선이 마지막 줄 아래 경계에 서지 않았다"
            );
        });
        assert_eq!(
            favorites_now(&view, cx),
            [dirs[1].clone(), dirs[2].clone(), dirs[0].clone()]
        );
        assert!(
            cx.debug_bounds("tree-insert-line").is_none(),
            "놓은 뒤 선이 남았다"
        );
    }

    #[gpui::test]
    fn 놓일_자리_선은_그_줄의_경계에_선다(cx: &mut TestAppContext) {
        let root = TempTree::new("fav-line", &[]);
        let dirs: Vec<PathBuf> = ["라", "마"]
            .iter()
            .map(|name| {
                let dir = root.0.join(name);
                std::fs::create_dir_all(&dir).expect("시험 폴더");
                dir
            })
            .collect();
        let (view, cx) = open_at(cx, &root.0, ViewMode::Details);
        tree_setup(&view, cx, &dirs, vec![drive(r"C:\", false, false)]);
        let second = tree_index(&view, cx, &dirs[1]);
        let first = tree_index(&view, cx, &dirs[0]);
        let from = cx
            .debug_bounds(leak(format!("tree-row-{second}")))
            .expect("둘째")
            .center();
        let target = cx
            .debug_bounds(leak(format!("tree-row-{first}")))
            .expect("첫째");
        let to = gpui::point(target.center().x, target.origin.y + px(3.0));
        drag_to(cx, from, to, false, |cx| {
            let line = cx.debug_bounds("tree-insert-line").expect("놓일 자리 선");
            assert!(
                (line.center().y - target.origin.y).abs() <= px(2.0),
                "위쪽 절반이면 그 줄 위 경계에 서야 한다"
            );
        });
        assert_eq!(favorites_now(&view, cx), [dirs[1].clone(), dirs[0].clone()]);
    }

    #[gpui::test]
    fn 워크스페이스를_끌어_차례를_바꾼다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        click(cx, "sidebar-add");
        cx.simulate_keystrokes("enter");
        click(cx, "sidebar-add");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        let names = |view: &Entity<MoaWindow>, cx: &mut VisualTestContext| -> Vec<String> {
            view.update(cx, |this, _| {
                this.app
                    .workspace_list()
                    .items()
                    .iter()
                    .map(|item| item.name.clone())
                    .collect()
            })
        };
        let before = names(&view, cx);
        assert_eq!(before.len(), 3);
        let from = cx.debug_bounds("workspace-2").expect("셋째 카드").center();
        let target = cx.debug_bounds("workspace-0").expect("첫 카드");
        let to = gpui::point(target.center().x, target.origin.y + px(4.0));
        drag_to(cx, from, to, false, |cx| {
            assert!(
                cx.debug_bounds("workspace-insert-line").is_some(),
                "놓일 자리 선이 없다"
            );
        });
        assert_eq!(
            names(&view, cx),
            [before[2].clone(), before[0].clone(), before[1].clone()]
        );
    }

    #[gpui::test]
    fn 다른_패널의_탭에_놓으면_그_탭의_폴더로_복사한다(
        cx: &mut TestAppContext,
    ) {
        let left = TempTree::new("drag-tab-left", &["사.txt"]);
        let right = TempTree::new("drag-tab-right", &[]);
        let other = TempTree::new("drag-tab-other", &[]);
        let (view, cx) = open_at(cx, &left.0, ViewMode::Details);
        let (l, r) = split_at(&view, cx, &right.0);
        let repaint = view.read_with(cx, |this, _| this.repaint.clone());
        view.update(cx, |this, cx| {
            if let Some(panel) = this.app.view_mut().panel_mut(PanelId(r)) {
                panel.open_local_tab(other.0.clone(), &repaint);
            }
            cx.notify();
        });
        cx.run_until_parked();
        let from = row_in(&view, cx, l, "사.txt");
        let area = cx
            .debug_bounds(leak(format!("list-area-{r}")))
            .expect("오른쪽 목록");
        let tab = gpui::point(
            area.origin.x + px(40.0),
            area.origin.y - px(PANE_CHROME_HEIGHT - crate::ui::view::tabs::STRIP_HEIGHT / 2.0),
        );
        drag_to(cx, from, tab, false, |_| {});
        assert!(
            wait_until(&view, cx, |_| right.0.join("사.txt").exists()),
            "첫 탭의 폴더로 복사되지 않았다"
        );
        assert!(!other.0.join("사.txt").exists(), "활성 탭 폴더로 갔다");
    }

    fn open_second_tab(
        view: &Entity<MoaWindow>,
        cx: &mut VisualTestContext,
        dir: &std::path::Path,
    ) {
        let repaint = view.read_with(cx, |this, _| this.repaint.clone());
        view.update(cx, |this, cx| {
            let workspace = this.app.view_mut();
            let active = workspace.active();
            if let Some(panel) = workspace.panel_mut(active) {
                panel.open_local_tab(dir.to_path_buf(), &repaint);
            }
            cx.notify();
        });
        cx.run_until_parked();
    }

    fn active_tab(view: &Entity<MoaWindow>, cx: &mut VisualTestContext) -> usize {
        view.update(cx, |this, _| {
            let workspace = this.app.view_mut();
            let active = workspace.active();
            workspace
                .panel(active)
                .map(|panel| panel.active_tab())
                .unwrap_or(usize::MAX)
        })
    }

    #[gpui::test]
    fn 워크스페이스_항목_아래에_탭마다_들여_쓴_경로_줄이_선다(
        cx: &mut TestAppContext,
    ) {
        let first = TempTree::new("ws-lines-a", &[]);
        let second = TempTree::new("ws-lines-b", &[]);
        let (view, cx) = open_at(cx, &first.0, ViewMode::Details);
        open_second_tab(&view, cx, &second.0);
        let name = cx
            .debug_bounds("workspace-0-name")
            .expect("워크스페이스 이름");
        let line0 = cx.debug_bounds("workspace-0-tab-0").expect("첫 탭 경로 줄");
        let line1 = cx
            .debug_bounds("workspace-0-tab-1")
            .expect("둘째 탭 경로 줄");
        assert!(line1.top() > line0.top());
        assert!(
            line0.left() >= name.left() + px(8.0),
            "경로 줄이 이름보다 들여 써지지 않았다: 줄 {:?} 이름 {:?}",
            line0.left(),
            name.left()
        );
        assert!(
            cx.debug_bounds("workspace-0-folded").is_none(),
            "기본은 펼침"
        );
    }

    #[gpui::test]
    fn 워크스페이스_카드는_떨어져_서고_그_사이에도_놓을_수_있다(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = open(cx);
        for _ in 0..2 {
            click(cx, "sidebar-add");
            cx.simulate_keystrokes("enter");
        }
        cx.run_until_parked();
        let names = |view: &Entity<MoaWindow>, cx: &mut VisualTestContext| -> Vec<String> {
            view.update(cx, |this, _| {
                let list = this.app.workspace_list();
                list.items().iter().map(|item| item.name.clone()).collect()
            })
        };
        let before = names(&view, cx);
        let first = cx.debug_bounds("workspace-0").expect("첫 카드");
        let second = cx.debug_bounds("workspace-1").expect("둘째 카드");
        let third = cx.debug_bounds("workspace-2").expect("셋째 카드");
        assert_eq!(second.top() - first.bottom(), px(4.0));
        let gap = gpui::point(first.center().x, first.bottom() + px(1.0));
        drag_to(cx, third.center(), gap, false, |cx| {
            assert!(cx.debug_bounds("workspace-insert-line").is_some());
        });
        assert_eq!(
            names(&view, cx),
            [before[0].clone(), before[2].clone(), before[1].clone()]
        );
    }

    #[gpui::test]
    fn 워크스페이스_이름_앞에_폴더_아이콘이_선다(cx: &mut TestAppContext) {
        let first = TempTree::new("ws-icon", &[]);
        let (_view, cx) = open_at(cx, &first.0, ViewMode::Details);
        let icon = cx.debug_bounds("workspace-0-icon").expect("폴더 아이콘");
        let name = cx
            .debug_bounds("workspace-0-name")
            .expect("워크스페이스 이름");
        assert!(icon.size.width > px(0.0));
        assert!(icon.right() <= name.left());
        assert!((icon.center().y - name.center().y).abs() <= px(1.0));
    }

    #[gpui::test]
    fn 워크스페이스_경로_줄은_전체_경로_툴팁을_단다(cx: &mut TestAppContext) {
        let first = TempTree::new("ws-tip-a", &[]);
        let (_view, cx) = open_at(cx, &first.0, ViewMode::Details);
        assert!(
            cx.debug_bounds("workspace-0-tab-0-tip").is_some(),
            "경로 줄에 전체 경로 툴팁이 없다"
        );
    }

    #[gpui::test]
    fn 접기_버튼은_경로_줄을_숨기고_다시_누르면_보인다(
        cx: &mut TestAppContext,
    ) {
        let first = TempTree::new("ws-fold", &[]);
        let (_, cx) = open_at(cx, &first.0, ViewMode::Details);
        assert!(cx.debug_bounds("workspace-0-tab-0").is_some());
        click(cx, "workspace-0-fold");
        assert!(
            cx.debug_bounds("workspace-0-tab-0").is_none(),
            "접었는데 경로 줄이 보인다"
        );
        assert!(cx.debug_bounds("workspace-0-folded").is_some());
        click(cx, "workspace-0-fold");
        assert!(
            cx.debug_bounds("workspace-0-tab-0").is_some(),
            "다시 펼치지 않았다"
        );
    }

    #[gpui::test]
    fn 경로_줄을_누르면_그_탭이_활성이_된다(cx: &mut TestAppContext) {
        let first = TempTree::new("ws-focus-a", &[]);
        let second = TempTree::new("ws-focus-b", &[]);
        let (view, cx) = open_at(cx, &first.0, ViewMode::Details);
        open_second_tab(&view, cx, &second.0);
        assert_eq!(active_tab(&view, cx), 1);
        click(cx, "workspace-0-tab-0");
        assert_eq!(
            active_tab(&view, cx),
            0,
            "경로 줄을 눌렀는데 그 탭으로 가지 않았다"
        );
    }

    #[gpui::test]
    fn 상위_폴더_줄은_폴더와_다른_전용_아이콘을_쓴다(cx: &mut TestAppContext) {
        let tree = TempTree::new("parent-icon", &["a.txt"]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        let parent = index_of(&view, cx, "..");
        let file = index_of(&view, cx, "a.txt");
        assert!(
            cx.debug_bounds(leak(format!("row-{parent}-parent-icon")))
                .is_some(),
            "`..` 줄에 전용 아이콘이 없다"
        );
        assert!(
            cx.debug_bounds(leak(format!("row-{file}-parent-icon")))
                .is_none()
        );
    }

    #[gpui::test]
    fn 탭은_최대_폭에서_이름을_자르고_올리면_전체_이름을_띄운다(
        cx: &mut TestAppContext,
    ) {
        let tree = TempTree::new("tab-tip", &[]);
        let folder = tree.0.join("long-folder-name-".repeat(6));
        std::fs::create_dir(&folder).expect("긴 이름 폴더");
        let (view, cx) = open_at(cx, &folder, ViewMode::Details);
        let panel = view.update(cx, |this, _| this.app.view_mut().active().0);
        let tab = cx.debug_bounds(leak(format!("tab-{panel}-0"))).expect("탭");
        assert_eq!(tab.size.width, px(280.0));
        let tip = leak(format!("tab-tip-{panel}-0"));
        assert!(cx.debug_bounds(tip).is_none());
        let title = cx.debug_bounds("tab-title-0").expect("탭 제목");
        cx.simulate_mouse_move(title.center(), None, Modifiers::none());
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(1));
        cx.run_until_parked();
        let shown = cx.debug_bounds(tip).expect("이름 툴팁");
        assert!(
            shown.size.width > title.size.width,
            "툴팁이 잘린 제목보다 넓지 않다: {shown:?} {title:?}"
        );
    }

    #[gpui::test]
    fn 자세히_보기의_종류_칸은_전체_문구_툴팁을_단다(cx: &mut TestAppContext) {
        let tree = TempTree::new("kind-tip", &["a.txt"]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        let file = index_of(&view, cx, "a.txt");
        assert!(
            cx.debug_bounds(leak(format!("row-{file}-col-2-tip")))
                .is_some(),
            "종류 칸에 툴팁이 없다"
        );
    }

    fn list_names(view: &Entity<MoaWindow>, cx: &mut VisualTestContext) -> Vec<String> {
        view.update(cx, |this, _| {
            let view = this.app.view_mut();
            let active = view.active();
            let Some(list) = view.panel(active).map(|panel| panel.list()) else {
                return Vec::new();
            };
            (0..list.len())
                .filter_map(|index| {
                    list.row_view(index, &[crate::ui::list_details::ColumnKind::Name])
                        .and_then(|row| row.cells.first().cloned())
                })
                .collect()
        })
    }

    #[gpui::test]
    fn 넓으면_필터란이_고정_폭을_갖는다(cx: &mut TestAppContext) {
        let (_view, cx) = open(cx);
        let filter = cx.debug_bounds("filter-input-0").expect("필터란");
        let address = cx.debug_bounds("address-input-0").expect("주소창");
        assert!(
            (f32::from(filter.size.width) - crate::ui::address_bar::FILTER_WIDTH).abs() < 0.5,
            "필터란 폭 {:?}",
            filter.size.width
        );
        assert!(
            address.size.width > filter.size.width,
            "주소창이 남은 폭을 갖지 않았다"
        );
    }

    #[gpui::test]
    fn 좁아지면_필터란이_먼저_줄어든다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let mut narrowest = 0;
        for _ in 0..6 {
            cx.simulate_keystrokes("ctrl-alt-right");
            cx.run_until_parked();
            narrowest = view.update(cx, |this, _| this.app.view_mut().active().0);
            let filter = cx
                .debug_bounds(leak(format!("filter-input-{narrowest}")))
                .expect("필터란");
            if f32::from(filter.size.width) < crate::ui::address_bar::FILTER_WIDTH - 1.0 {
                break;
            }
        }
        let filter = cx
            .debug_bounds(leak(format!("filter-input-{narrowest}")))
            .expect("필터란");
        let address = cx
            .debug_bounds(leak(format!("address-input-{narrowest}")))
            .expect("주소창");
        assert!(
            f32::from(filter.size.width) < crate::ui::address_bar::FILTER_WIDTH - 1.0,
            "좁은 패널에서도 필터란이 줄지 않았다"
        );
        assert!(
            f32::from(address.size.width) >= crate::ui::address_bar::ADDRESS_MIN_WIDTH - 0.5,
            "주소창이 최소 폭 아래로 줄었다: {:?}",
            address.size.width
        );
    }

    #[gpui::test]
    fn 필터를_치면_이름이_걸리는_줄만_남는다(cx: &mut TestAppContext) {
        let tree = TempTree::new("filter-type", &["a.txt", "b.txt", "c.log"]);
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        click(cx, "filter-input-0");
        cx.simulate_input("txt");
        cx.run_until_parked();
        let names = list_names(&view, cx);
        assert!(
            names.contains(&"a.txt".to_owned()) && names.contains(&"b.txt".to_owned()),
            "{names:?}"
        );
        assert!(
            !names.contains(&"c.log".to_owned()),
            "걸리지 않는 줄이 남았다: {names:?}"
        );
    }

    #[gpui::test]
    fn 필터란에서_enter를_누르면_검색_요청을_올린다(cx: &mut TestAppContext) {
        let tree = TempTree::new("filter-search", &["top.txt"]);
        std::fs::create_dir_all(tree.0.join("sub")).expect("하위 폴더");
        std::fs::write(tree.0.join("sub").join("deep-hit.txt"), b"x").expect("하위 파일");
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        click(cx, "filter-input-0");
        cx.simulate_input("deep");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(
            wait_until(&view, cx, |this| {
                let view = this.app.view_mut();
                let active = view.active();
                view.panel(active)
                    .is_some_and(|panel| panel.list().is_searching() && !panel.list().is_empty())
            }),
            "하위 폴더 검색이 서지 않았다"
        );
        assert!(
            list_names(&view, cx).contains(&"deep-hit.txt".to_owned()),
            "하위 폴더의 결과가 없다"
        );
    }

    #[gpui::test]
    fn zip_파일을_두_번_누르면_안_목록이_선다(cx: &mut TestAppContext) {
        use std::io::Write;
        let tree = TempTree::new("zip-open", &[]);
        let archive = tree.0.join("묶음.zip");
        let mut writer = zip::ZipWriter::new(std::fs::File::create(&archive).expect("zip"));
        writer
            .start_file("속.txt", zip::write::SimpleFileOptions::default())
            .expect("항목");
        writer.write_all(b"zip").expect("본문");
        writer.finish().expect("zip 닫기");
        let (view, cx) = open_at(cx, &tree.0, ViewMode::Details);
        let at = row_in(&view, cx, 0, "묶음.zip");
        press(cx, at, 2);
        assert!(
            wait_until(&view, cx, |this| {
                this.app.view_mut().panel(PanelId(0)).is_some_and(|panel| {
                    panel.address_view().text.contains("묶음.zip") && panel.list().len() > 1
                })
            }),
            "zip 안 목록이 서지 않았다"
        );
        assert!(list_names(&view, cx).contains(&"속.txt".to_owned()));
    }

    #[gpui::test]
    fn zip_항목을_로컬_패널에_놓으면_풀린다(cx: &mut TestAppContext) {
        use std::io::Write;
        let left = TempTree::new("drag-zip-left", &[]);
        let right = TempTree::new("drag-zip-right", &[]);
        let archive = left.0.join("자료.zip");
        let mut writer = zip::ZipWriter::new(std::fs::File::create(&archive).expect("zip"));
        writer
            .start_file("안.txt", zip::write::SimpleFileOptions::default())
            .expect("항목");
        writer.write_all(b"zip").expect("본문");
        writer.finish().expect("zip 닫기");
        let (view, cx) = open_at(cx, &left.0, ViewMode::Details);
        let (l, r) = split_at(&view, cx, &right.0);
        let repaint = view.read_with(cx, |this, _| this.repaint.clone());
        let index = view.update(cx, |this, _| {
            let list = this.app.view_mut().panel(PanelId(l)).expect("왼쪽").list();
            (0..list.len())
                .find(|&index| {
                    list.row_view(index, &[crate::ui::list_details::ColumnKind::Name])
                        .is_some_and(|row| row.cells.first().is_some_and(|c| c == "자료.zip"))
                })
                .expect("zip 줄")
        });
        view.update(cx, |this, _| {
            if let Some(panel) = this.app.view_mut().panel_mut(PanelId(l)) {
                panel.open_row(index, &repaint);
            }
        });
        assert!(
            wait_until(&view, cx, |this| {
                this.app.view_mut().panel(PanelId(l)).is_some_and(|p| {
                    p.list().len() > 1 && p.address_view().text.contains("자료.zip")
                })
            }),
            "zip 안으로 들어가지 못했다"
        );
        let from = row_in(&view, cx, l, "안.txt");
        let to = row_in(&view, cx, r, "..");
        drag_to(cx, from, to, false, |_| {});
        let landed = right.0.join("안.txt");
        assert!(
            settle_until(&view, cx, || landed.exists()),
            "zip 항목이 풀리지 않았다"
        );
    }

    #[gpui::test]
    fn 팝업에_가린_누름은_아래_패널을_활성으로_만들지_않는다(
        cx: &mut TestAppContext,
    ) {
        let tree = menu_tree("menu-occlude");
        let (view, cx) = open_menu_at(cx, &tree.0);
        cx.simulate_keystrokes("ctrl-alt-right");
        cx.run_until_parked();
        let ids: Vec<u32> = view.update(cx, |this, _| {
            let mut ids: Vec<u32> = this
                .app
                .view_mut()
                .layout()
                .panel_ids()
                .iter()
                .map(|id| id.0)
                .collect();
            ids.sort();
            ids
        });
        let (left, right) = (ids[0], ids[1]);
        let left_area = cx
            .debug_bounds(leak(format!("list-area-{left}")))
            .expect("왼쪽 목록");
        let right_area = cx
            .debug_bounds(leak(format!("list-area-{right}")))
            .expect("오른쪽 목록");
        right_click(
            cx,
            gpui::point(left_area.right() - px(20.0), left_area.bottom() - px(300.0)),
        );
        assert!(menu_open(cx));
        let menu = cx.debug_bounds("shell-menu").expect("메뉴");
        let over = gpui::point(
            (menu.right() - px(8.0)).max(right_area.origin.x + px(4.0)),
            menu.origin.y + px(40.0),
        );
        assert!(right_area.contains(&over) && menu.contains(&over));
        cx.simulate_event(gpui::MouseDownEvent {
            button: MouseButton::Left,
            position: over,
            modifiers: Modifiers::none(),
            click_count: 1,
            first_mouse: false,
        });
        cx.run_until_parked();
        assert_eq!(
            view.update(cx, |this, _| this.app.view_mut().active().0),
            left,
            "메뉴 위의 누름이 아래 패널을 활성으로 만들었다"
        );
        assert!(menu_open(cx));
    }
}
