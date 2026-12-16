use super::MoaWindow;
use crate::ui::app::DockEvent;
use crate::ui::dock::DockPanel;
use crate::ui::view::dock::OnDock;
use crate::ui::view::queue::{OnQueueHeader, QueueHeader, QueueHeaderEvent, QueueMenuSource};
use gpui::{
    AnyElement, Context, ElementId, IntoElement, MouseButton, MouseMoveEvent, ParentElement,
    Styled, Window, div,
};
use std::rc::Rc;

const REORDER_THRESHOLD: f32 = 4.0;

#[derive(Debug, Clone, Copy)]
struct QueueHeaderDrag {
    slot: usize,
    resize: bool,
    start_x: f32,
    last_x: f32,
}

#[derive(Default)]
pub(super) struct DockUi {
    header: Option<QueueHeaderDrag>,
    widths: Vec<f32>,
    log_scroll: gpui::UniformListScrollHandle,
    queue_scroll: gpui::UniformListScrollHandle,
}

fn mono_width(window: &Window, text: &str) -> f32 {
    let style = window.text_style();
    let run = gpui::TextRun {
        len: text.len(),
        font: gpui::font(crate::ui::view::log::MONO_FONT),
        color: style.color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = window.text_system().shape_line(
        gpui::SharedString::from(text.to_owned()),
        gpui::px(crate::ui::log_panel::FONT_PX),
        &[run],
        None,
    );
    f32::from(line.width)
}

fn offsets(widths: &[f32]) -> Vec<f32> {
    widths
        .iter()
        .scan(0.0, |left, width| {
            let start = *left;
            *left += width;
            Some(start)
        })
        .collect()
}

impl MoaWindow {
    pub(super) fn dock_handler(&self, cx: &Context<Self>) -> OnDock {
        let entity = cx.entity().downgrade();
        Rc::new(move |event, window, cx| {
            let _ = entity.update(cx, |this, cx| this.on_dock(event, window, cx));
        })
    }

    fn on_dock(&mut self, event: DockEvent, _window: &mut Window, cx: &mut Context<Self>) {
        self.app.dock_event(event);
        if let Some(text) = self.app.take_clipboard() {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
        }
        cx.notify();
    }

    fn on_queue_header(&mut self, event: QueueHeaderEvent, cx: &mut Context<Self>) {
        match event {
            QueueHeaderEvent::Press { slot, resize, x } => {
                self.dock_ui.header = Some(QueueHeaderDrag {
                    slot,
                    resize,
                    start_x: x,
                    last_x: x,
                });
            }
            QueueHeaderEvent::Release { x, .. } => {
                let Some(drag) = self.dock_ui.header.take() else {
                    return;
                };
                if let Some(to) = self.reorder_target(drag, x) {
                    self.app.dock_event(DockEvent::MoveColumn {
                        from: drag.slot,
                        to,
                    });
                }
            }
        }
        cx.notify();
    }

    fn reorder_target(&self, drag: QueueHeaderDrag, x: f32) -> Option<usize> {
        if drag.resize || (x - drag.start_x).abs() < REORDER_THRESHOLD {
            return None;
        }
        let widths = &self.dock_ui.widths;
        crate::ui::queue_panel::slot_at_x(&offsets(widths), widths, x)
            .filter(|target| *target != drag.slot)
    }

    pub(super) fn dock_drag(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) -> bool {
        let Some(drag) = self.dock_ui.header.as_mut() else {
            return false;
        };
        if event.pressed_button != Some(MouseButton::Left) {
            self.dock_ui.header = None;
            return true;
        }
        let x = f32::from(event.position.x);
        let delta = x - drag.last_x;
        drag.last_x = x;
        if drag.resize {
            let slot = drag.slot;
            self.app.dock_event(DockEvent::ResizeColumn { slot, delta });
        }
        cx.notify();
        true
    }

    pub(super) fn dock_section(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let strip = self.app.dock_strip();
        let panel = strip.panel?;
        let viewport = window.viewport_size();
        let top = f32::from(self.body.get().origin.y);
        let available = f32::from(viewport.height) - top - crate::ui::status_bar::HEIGHT;
        let height = crate::ui::dock::dock_height(available);
        if height <= 0.0 {
            return None;
        }
        let on = self.dock_handler(cx);
        let strip_el = crate::ui::view::dock::dock_strip(&strip, &on, cx);
        let body = match panel {
            DockPanel::Queue => self.queue_body(f32::from(viewport.width), &on, cx),
            DockPanel::Log => {
                let (selected, tabs) = self.app.queue_site_tabs(false);
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .child(crate::ui::view::queue::site_tab_row(
                        selected, tabs, &on, cx,
                    ))
                    .child(self.log_body(f32::from(viewport.width), cx))
                    .into_any_element()
            }
        };
        Some(crate::ui::view::dock::dock(height, strip_el, body, cx))
    }

    fn log_body(&mut self, total: f32, cx: &mut Context<Self>) -> AnyElement {
        let count = self.app.log_len();
        let width = crate::ui::view::log::body_width(total);
        let list = gpui::uniform_list(
            ElementId::Name("log-lines".into()),
            count,
            cx.processor(
                move |this, range: std::ops::Range<usize>, window: &mut Window, cx| {
                    let start = range.start;
                    this.app
                        .log_lines(range)
                        .into_iter()
                        .enumerate()
                        .map(|(offset, line)| {
                            let elided = mono_width(window, &line.text) > width;
                            crate::ui::view::log::log_line(start + offset, line, elided, cx)
                        })
                        .collect::<Vec<_>>()
                },
            ),
        )
        .track_scroll(&self.dock_ui.log_scroll)
        .flex_1();
        let list = crate::ui::view::with_vertical_scrollbar(list, &self.dock_ui.log_scroll)
            .into_any_element();
        crate::ui::view::log::log_frame(list, cx)
    }

    fn queue_body(&mut self, total: f32, on: &OnDock, cx: &mut Context<Self>) -> AnyElement {
        let (selected, tabs) = self.app.queue_site_tabs(true);
        let (kinds, widths) = self.app.queue_columns(total);
        self.dock_ui.widths = widths.clone();
        let guide = self.dock_ui.header.and_then(|drag| {
            let target = self.reorder_target(drag, drag.last_x)?;
            let starts = offsets(&widths);
            Some(if target < drag.slot {
                starts[target]
            } else {
                starts[target] + widths[target]
            })
        });
        let entity = cx.entity().downgrade();
        let on_header: OnQueueHeader = {
            let entity = entity.clone();
            Rc::new(move |event, _, cx| {
                let _ = entity.update(cx, |this, cx| this.on_queue_header(event, cx));
            })
        };
        let on_column: crate::ui::view::popup::OnColumnPick = {
            let entity = entity.clone();
            Rc::new(move |index, _, cx| {
                let _ = entity.update(cx, |this, cx| {
                    if let Some((kind, _)) = this.app.queue_column_menu().get(index).copied() {
                        this.app.dock_event(DockEvent::ToggleColumn(kind));
                    }
                    cx.notify();
                });
            })
        };
        let header = crate::ui::view::queue::header(
            QueueHeader {
                kinds,
                widths,
                guide,
                menu: self.app.queue_column_menu(),
            },
            on_header,
            on_column,
            cx,
        );
        let count = self.app.queue_visible_len();
        let rows = if count == 0 {
            crate::ui::view::queue::empty(cx)
        } else {
            let on = on.clone();
            let menu: QueueMenuSource = {
                let entity = entity.clone();
                Rc::new(move |index, cx| {
                    entity
                        .upgrade()
                        .map(|this| this.read(cx).app.queue_row_menu(index))
                        .unwrap_or_default()
                })
            };
            let list = gpui::uniform_list(
                ElementId::Name("queue-rows".into()),
                count,
                cx.processor(move |this, range, _window: &mut Window, cx| {
                    let widths = this.dock_ui.widths.clone();
                    this.app
                        .queue_rows(range)
                        .into_iter()
                        .map(|row| crate::ui::view::queue::row(row, &widths, &on, &menu, cx))
                        .collect::<Vec<_>>()
                }),
            )
            .track_scroll(&self.dock_ui.queue_scroll)
            .flex_1();
            crate::ui::view::with_vertical_scrollbar(list, &self.dock_ui.queue_scroll)
                .into_any_element()
        };
        let (selected_site, site_tabs) = (selected, tabs);
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(crate::ui::view::queue::site_tab_row(
                selected_site,
                site_tabs,
                on,
                cx,
            ))
            .child(header)
            .child(rows)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{click, drag_to, leak, open, open_with};
    use super::*;
    use crate::remote::connection::TransferId;
    use crate::remote::queue::{QueueFilter, TransferState};
    use crate::remote::types::SiteId;
    use crate::ui::queue_panel::QueueColumnKind;
    use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};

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

    fn click_with(cx: &mut VisualTestContext, selector: &'static str, modifiers: Modifiers) {
        let at = cx
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("{selector} 가 그려지지 않았다"))
            .center();
        cx.simulate_click(at, modifiers);
        cx.run_until_parked();
    }

    fn push(
        view: &Entity<MoaWindow>,
        cx: &mut VisualTestContext,
        site: SiteId,
        name: &str,
        state: TransferState,
    ) -> TransferId {
        let id = view.update(cx, |this, cx| {
            let id = this.app.queue_push_for_test(site, name, state);
            cx.notify();
            id
        });
        cx.run_until_parked();
        id
    }

    fn site(view: &Entity<MoaWindow>, cx: &mut VisualTestContext, name: &str) -> SiteId {
        view.update(cx, |this, _| this.app.sites_mut().add(name))
    }

    fn open_dock(cx: &mut VisualTestContext) {
        click(cx, "status-queue-toggle");
        assert!(cx.debug_bounds("dock").is_some(), "도크가 열리지 않았다");
    }

    fn with_rows(
        cx: &mut TestAppContext,
        count: usize,
    ) -> (Entity<MoaWindow>, &mut VisualTestContext, Vec<TransferId>) {
        let (view, cx) = open(cx);
        let web = site(&view, cx, "web");
        let ids = (0..count)
            .map(|index| {
                push(
                    &view,
                    cx,
                    web,
                    &format!("f{index}.bin"),
                    TransferState::Wait,
                )
            })
            .collect();
        open_dock(cx);
        (view, cx, ids)
    }

    fn selected(view: &Entity<MoaWindow>, cx: &mut VisualTestContext) -> Vec<TransferId> {
        let mut ids: Vec<TransferId> = view.read_with(cx, |this, _| {
            this.app
                .dock_state()
                .queue_selection
                .iter()
                .copied()
                .collect()
        });
        ids.sort_by_key(|id| id.0);
        ids
    }

    fn visible(view: &Entity<MoaWindow>, cx: &mut VisualTestContext) -> Vec<QueueColumnKind> {
        view.read_with(cx, |this, _| {
            let dock = this.app.dock_state();
            dock.columns.visible(dock.filter)
        })
    }

    fn head(kind: QueueColumnKind) -> &'static str {
        leak(format!("queue-head-{}", kind.as_key()))
    }

    #[gpui::test]
    fn 저장된_세션이_있어도_도크는_닫힌_채_시작한다(cx: &mut TestAppContext) {
        let session = {
            let (view, first) = open(cx);
            click(first, "status-queue-toggle");
            assert!(first.debug_bounds("dock").is_some(), "도크를 열지 못했다");
            view.read_with(first, |this, _| this.app.collect_session())
        };
        let (_view, cx) = open_with(cx, Some(session));
        assert!(cx.debug_bounds("dock").is_none(), "도크가 열린 채 떴다");
        assert!(cx.debug_bounds("status-caret-closed").is_some());
    }

    #[gpui::test]
    fn 캐럿을_누르면_도크가_열리고_같은_탭을_다시_누르면_접힌다(
        cx: &mut TestAppContext,
    ) {
        let (_view, cx) = open(cx);
        click(cx, "status-queue-toggle");
        assert!(cx.debug_bounds("dock").is_some(), "캐럿으로 열리지 않았다");
        assert!(cx.debug_bounds("dock-tab-queue-active").is_some());
        click(cx, "status-queue-toggle");
        assert!(
            cx.debug_bounds("dock").is_none(),
            "같은 캐럿으로 접히지 않았다"
        );
        click(cx, "status-queue-toggle");
        click(cx, "dock-collapse");
        assert!(
            cx.debug_bounds("dock").is_none(),
            "접기 버튼으로 접히지 않았다"
        );
    }

    #[gpui::test]
    fn 캐럿이_도크_상태를_따라간다(cx: &mut TestAppContext) {
        let (_view, cx) = open(cx);
        assert!(cx.debug_bounds("status-caret-closed").is_some());
        click(cx, "status-queue-toggle");
        assert!(cx.debug_bounds("status-caret-open").is_some());
        click(cx, "dock-tab-log");
        assert!(
            cx.debug_bounds("status-caret-open").is_some(),
            "로그 화면도 도크가 열린 것이다"
        );
    }

    #[gpui::test]
    fn 실패가_있을_때만_알약이_자리를_차지한다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let web = site(&view, cx, "web");
        push(&view, cx, web, "ok.bin", TransferState::Done);
        assert!(
            cx.debug_bounds("status-fail-pill").is_none(),
            "실패 없이 알약이 섰다"
        );
        push(
            &view,
            cx,
            web,
            "bad.bin",
            TransferState::Error {
                message: "550 권한 거부".to_owned(),
            },
        );
        assert!(
            cx.debug_bounds("status-fail-pill").is_some(),
            "실패가 있는데 알약이 없다"
        );
    }

    #[gpui::test]
    fn 도크_스트립은_큐와_로그_탭을_보인다(cx: &mut TestAppContext) {
        let (_view, cx) = open(cx);
        open_dock(cx);
        for key in [
            "dock-tab-queue",
            "dock-tab-done",
            "dock-tab-error",
            "dock-tab-log",
        ] {
            assert!(cx.debug_bounds(key).is_some(), "{key} 가 없다");
        }
        assert!(cx.debug_bounds("dock-pause").is_some());
        click(cx, "dock-tab-log");
        assert!(cx.debug_bounds("dock-tab-log-active").is_some());
        assert!(cx.debug_bounds("dock-copy-log").is_some());
        assert!(
            cx.debug_bounds("dock-pause").is_none(),
            "로그 화면에 큐 아이콘이 남았다"
        );
    }

    #[gpui::test]
    fn 도크는_아래쪽_패널로_자리를_떼야_그리드가_남는다(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = open(cx);
        let before = view.update(cx, |this, _| this.body.get());
        open_dock(cx);
        let after = view.update(cx, |this, _| this.body.get());
        let dock = cx.debug_bounds("dock").expect("도크");
        let status = cx.debug_bounds("app-status").expect("상태 줄");
        assert!(
            after.size.height < before.size.height,
            "도크가 본문 자리를 떼지 않았다"
        );
        assert!(
            after.bottom() <= dock.top() + gpui::px(1.0),
            "도크가 본문을 덮었다"
        );
        assert!(
            dock.bottom() <= status.top() + gpui::px(1.0),
            "상태 줄이 도크 위에 섰다"
        );
    }

    #[gpui::test]
    fn 필터_탭을_바꾸면_선택이_비고_같은_탭은_남는다(cx: &mut TestAppContext) {
        let (view, cx, ids) = with_rows(cx, 2);
        click(cx, "queue-row-0");
        assert_eq!(selected(&view, cx), [ids[0]]);
        click(cx, "dock-tab-queue");
        assert_eq!(selected(&view, cx), [ids[0]], "같은 탭인데 선택이 비었다");
        click(cx, "dock-tab-done");
        assert!(
            selected(&view, cx).is_empty(),
            "탭을 바꿨는데 선택이 남았다"
        );
    }

    #[gpui::test]
    fn 행을_클릭하면_선택_배경이_칠해진다(cx: &mut TestAppContext) {
        let (_view, cx, _) = with_rows(cx, 2);
        assert!(cx.debug_bounds("queue-row-1-selected").is_none());
        click(cx, "queue-row-1");
        assert!(cx.debug_bounds("queue-row-1-selected").is_some());
    }

    #[gpui::test]
    fn 선택이_hover를_이긴다(cx: &mut TestAppContext) {
        let (_view, cx, _) = with_rows(cx, 2);
        click(cx, "queue-row-0");
        let at = cx.debug_bounds("queue-row-0").expect("줄").center();
        cx.simulate_mouse_move(at, None, Modifiers::none());
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("queue-row-0-selected").is_some(),
            "올려 둔 줄이 선택 표시를 잃었다"
        );
    }

    #[gpui::test]
    fn ctrl_누르기는_더하고_shift_누르기는_범위를_고른다(cx: &mut TestAppContext) {
        let (view, cx, ids) = with_rows(cx, 4);
        click(cx, "queue-row-0");
        click_with(cx, "queue-row-2", Modifiers::control());
        assert_eq!(selected(&view, cx), [ids[0], ids[2]]);
        click_with(cx, "queue-row-3", Modifiers::shift());
        assert_eq!(
            selected(&view, cx),
            [ids[2], ids[3]],
            "기준점부터 범위를 골라야 한다"
        );
    }

    #[gpui::test]
    fn 선택_밖의_행을_우클릭하면_그_행만_고른다(cx: &mut TestAppContext) {
        let (view, cx, ids) = with_rows(cx, 3);
        click(cx, "queue-row-0");
        click_with(cx, "queue-row-1", Modifiers::control());
        right_click(cx, "queue-row-2");
        assert_eq!(selected(&view, cx), [ids[2]]);
    }

    #[gpui::test]
    fn 줄_우클릭_취소가_그_전송을_멈춘다(cx: &mut TestAppContext) {
        let (view, cx, ids) = with_rows(cx, 2);
        right_click(cx, "queue-row-1");
        click(cx, "queue-menu-cancel");
        let states = view.read_with(cx, |this, _| {
            ids.iter()
                .map(|id| this.app.queue_state_for_test(*id))
                .collect::<Vec<_>>()
        });
        assert_eq!(states[1], Some(TransferState::Cancelled));
        assert_eq!(
            states[0],
            Some(TransferState::Wait),
            "고르지 않은 줄이 멈췄다"
        );
    }

    #[gpui::test]
    fn 메뉴_조작은_고른_것_전부를_싣는다(cx: &mut TestAppContext) {
        let (view, cx, ids) = with_rows(cx, 3);
        click(cx, "queue-row-0");
        click_with(cx, "queue-row-2", Modifiers::control());
        right_click(cx, "queue-row-2");
        click(cx, "queue-menu-cancel");
        let states = view.read_with(cx, |this, _| {
            ids.iter()
                .map(|id| this.app.queue_state_for_test(*id))
                .collect::<Vec<_>>()
        });
        assert_eq!(states[0], Some(TransferState::Cancelled));
        assert_eq!(states[2], Some(TransferState::Cancelled));
        assert_eq!(states[1], Some(TransferState::Wait));
    }

    #[gpui::test]
    fn 머리글_경계를_끌면_그_열_폭만_바뀐다(cx: &mut TestAppContext) {
        let (view, cx, _) = with_rows(cx, 1);
        let widths = |view: &Entity<MoaWindow>, cx: &mut VisualTestContext| {
            view.read_with(cx, |this, _| {
                this.app.dock_state().columns.to_saved(QueueFilter::All)
            })
        };
        let before = widths(&view, cx);
        let from = cx.debug_bounds("queue-handle-1").expect("경계").center();
        let to = gpui::point(from.x + gpui::px(40.0), from.y);
        drag_to(cx, from, to, false, |_| {});
        let after = widths(&view, cx);
        let kinds = visible(&view, cx);
        let order = crate::ui::queue_panel::columns_for(QueueFilter::All);
        let changed: Vec<usize> = (0..before.len())
            .filter(|i| before[*i] != after[*i])
            .collect();
        assert_eq!(
            changed.len(),
            1,
            "한 열만 바뀌어야 한다: {before:?} → {after:?}"
        );
        assert_eq!(order[changed[0]], kinds[1], "끈 경계의 왼쪽 열이 아니다");
        assert!((after[changed[0]] - before[changed[0]] - 40.0).abs() < 1.0);
    }

    #[gpui::test]
    fn 머리글_가운데를_끌면_열_차례가_바뀐다(cx: &mut TestAppContext) {
        let (view, cx, _) = with_rows(cx, 1);
        let kinds = visible(&view, cx);
        let from = cx.debug_bounds(head(kinds[1])).expect("머리글").center();
        let to = cx.debug_bounds(head(kinds[3])).expect("머리글").center();
        drag_to(cx, from, to, false, |cx| {
            assert!(
                cx.debug_bounds("queue-reorder-guide").is_some(),
                "끄는 동안 가이드 선이 없다"
            );
        });
        let after = visible(&view, cx);
        assert_ne!(after, kinds, "차례가 그대로다");
        assert_eq!(after.iter().position(|k| *k == kinds[1]), Some(2));
    }

    #[gpui::test]
    fn 바꾼_차례대로_머리글이_선다(cx: &mut TestAppContext) {
        let (view, cx, _) = with_rows(cx, 1);
        view.update(cx, |this, cx| {
            this.app
                .dock_event(DockEvent::MoveColumn { from: 1, to: 3 });
            cx.notify();
        });
        cx.run_until_parked();
        let kinds = visible(&view, cx);
        let lefts: Vec<f32> = kinds
            .iter()
            .map(|kind| f32::from(cx.debug_bounds(head(*kind)).expect("머리글").left()))
            .collect();
        assert!(
            lefts.windows(2).all(|pair| pair[0] < pair[1]),
            "머리글이 차례대로 서지 않았다: {lefts:?}"
        );
    }

    #[gpui::test]
    fn 큐_열_메뉴는_켜진_열에만_체크를_붙인다(cx: &mut TestAppContext) {
        let (view, cx, _) = with_rows(cx, 1);
        view.update(cx, |this, cx| {
            this.app
                .dock_event(DockEvent::ToggleColumn(QueueColumnKind::Server));
            cx.notify();
        });
        cx.run_until_parked();
        right_click(cx, head(QueueColumnKind::Local));
        for kind in crate::ui::queue_panel::columns_for(QueueFilter::All) {
            let checked = cx
                .debug_bounds(leak(format!("queue-column-{}-checked", kind.as_key())))
                .is_some();
            assert_eq!(
                checked,
                *kind != QueueColumnKind::Server,
                "{kind:?} 체크가 어긋난다"
            );
        }
    }

    #[gpui::test]
    fn 받은_후보는_끈_열까지_모두_줄로_그린다(cx: &mut TestAppContext) {
        let (view, cx, _) = with_rows(cx, 1);
        view.update(cx, |this, cx| {
            this.app
                .dock_event(DockEvent::ToggleColumn(QueueColumnKind::Server));
            cx.notify();
        });
        cx.run_until_parked();
        right_click(cx, head(QueueColumnKind::Local));
        for kind in crate::ui::queue_panel::columns_for(QueueFilter::All) {
            assert!(
                cx.debug_bounds(leak(format!("queue-column-{}", kind.as_key())))
                    .is_some(),
                "{kind:?} 줄이 메뉴에 없다"
            );
        }
    }

    #[gpui::test]
    fn 끈_열을_메뉴에서_다시_켤_수_있다(cx: &mut TestAppContext) {
        let (_view, cx, _) = with_rows(cx, 1);
        let server = head(QueueColumnKind::Server);
        right_click(cx, head(QueueColumnKind::Local));
        click(cx, "queue-column-server");
        assert!(cx.debug_bounds(server).is_none(), "끈 열이 남았다");
        right_click(cx, head(QueueColumnKind::Local));
        click(cx, "queue-column-server");
        assert!(
            cx.debug_bounds(server).is_some(),
            "다시 켠 열이 서지 않았다"
        );
    }

    #[gpui::test]
    fn 끈_열의_머리글은_그려지지_않는다(cx: &mut TestAppContext) {
        let (view, cx, _) = with_rows(cx, 1);
        assert!(cx.debug_bounds(head(QueueColumnKind::Size)).is_some());
        view.update(cx, |this, cx| {
            this.app
                .dock_event(DockEvent::ToggleColumn(QueueColumnKind::Size));
            cx.notify();
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds(head(QueueColumnKind::Size)).is_none());
    }

    #[gpui::test]
    fn 큐_화면이_끈_열을_그리지_않는다(cx: &mut TestAppContext) {
        let (view, cx, _) = with_rows(cx, 1);
        assert!(cx.debug_bounds("queue-cell-0-size").is_some());
        view.update(cx, |this, cx| {
            this.app
                .dock_event(DockEvent::ToggleColumn(QueueColumnKind::Size));
            cx.notify();
        });
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("queue-cell-0-size").is_none(),
            "끈 열의 칸이 남았다"
        );
        assert!(cx.debug_bounds("queue-cell-0-local").is_some());
    }

    #[gpui::test]
    fn 큐_표가_세_탭에서_모두_그려진다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let web = site(&view, cx, "web");
        push(&view, cx, web, "a.bin", TransferState::Wait);
        push(&view, cx, web, "b.bin", TransferState::Done);
        push(
            &view,
            cx,
            web,
            "c.bin",
            TransferState::Error {
                message: "550".to_owned(),
            },
        );
        open_dock(cx);
        for tab in ["dock-tab-queue", "dock-tab-done", "dock-tab-error"] {
            click(cx, tab);
            assert!(
                cx.debug_bounds("queue-header").is_some(),
                "{tab} 머리글이 없다"
            );
            assert!(cx.debug_bounds("queue-row-0").is_some(), "{tab} 줄이 없다");
        }
        click(cx, "dock-tab-done");
        assert!(
            cx.debug_bounds("queue-cell-0-time").is_some(),
            "성공 탭에 시간 열이 없다"
        );
    }

    #[gpui::test]
    fn 실패_탭의_이유_칸에_서버_사유가_그대로_적힌다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let web = site(&view, cx, "web");
        push(
            &view,
            cx,
            web,
            "c.bin",
            TransferState::Error {
                message: "550 권한 거부".to_owned(),
            },
        );
        open_dock(cx);
        click(cx, "dock-tab-error");
        assert!(
            cx.debug_bounds("queue-cell-0-reason").is_some(),
            "이유 칸이 없다"
        );
        let reason = view.read_with(cx, |this, _| {
            this.app.queue_rows(0..1).first().and_then(|row| {
                row.cells
                    .iter()
                    .find_map(|(kind, cell)| match (kind, cell) {
                        (QueueColumnKind::Reason, crate::ui::app::QueueCell::Text(text, _)) => {
                            Some(text.clone())
                        }
                        _ => None,
                    })
            })
        });
        assert_eq!(reason.as_deref(), Some("550 권한 거부"));
    }

    #[gpui::test]
    fn 연결된_서버는_큐가_비어도_탭에_선다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let web = view.update(cx, |this, _| {
            this.app.use_fake_remote();
            let site = this.app.sites_mut().add("web");
            if let Some(record) = this.app.sites_mut().get_mut(site) {
                record.host = "fake.invalid".to_owned();
            }
            this.app.connect_site(site);
            site
        });
        cx.run_until_parked();
        open_dock(cx);
        assert!(
            cx.debug_bounds(leak(format!("queue-site-{}", web.0)))
                .is_some(),
            "연결된 서버가 탭에 없다"
        );
    }

    #[gpui::test]
    fn 연결별_탭_건수가_거르개를_따르고_로그에서는_사라진다(
        cx: &mut TestAppContext,
    ) {
        let (view, cx) = open(cx);
        let web = site(&view, cx, "web");
        push(&view, cx, web, "a.bin", TransferState::Wait);
        push(&view, cx, web, "b.bin", TransferState::Done);
        open_dock(cx);
        let label = |view: &Entity<MoaWindow>, cx: &mut VisualTestContext, counts: bool| {
            view.read_with(cx, |this, _| {
                this.app
                    .queue_site_tabs(counts)
                    .1
                    .into_iter()
                    .find(|tab| tab.site == Some(web))
                    .map(|tab| tab.label)
            })
        };
        assert_eq!(label(&view, cx, true).as_deref(), Some("web (2)"));
        click(cx, "dock-tab-done");
        assert_eq!(label(&view, cx, true).as_deref(), Some("web (1)"));
        click(cx, "dock-tab-log");
        assert!(
            cx.debug_bounds("queue-sites").is_some(),
            "로그 화면에 연결별 탭이 없다"
        );
        assert_eq!(label(&view, cx, false).as_deref(), Some("web"));
    }

    #[gpui::test]
    fn 연결별_탭을_바꾸면_선택이_빈다(cx: &mut TestAppContext) {
        let (view, cx) = open(cx);
        let web = site(&view, cx, "web");
        let cdn = site(&view, cx, "cdn");
        push(&view, cx, web, "a.bin", TransferState::Wait);
        push(&view, cx, cdn, "b.bin", TransferState::Wait);
        open_dock(cx);
        click(cx, "queue-row-0");
        assert_eq!(selected(&view, cx).len(), 1);
        click(cx, leak(format!("queue-site-{}", cdn.0)));
        assert!(
            selected(&view, cx).is_empty(),
            "연결별 탭을 바꿨는데 선택이 남았다"
        );
    }

    fn open_log(cx: &mut TestAppContext) -> (Entity<MoaWindow>, &mut VisualTestContext) {
        let (view, cx) = open(cx);
        view.update(cx, |this, _| {
            this.app.use_fake_remote();
            let site = this.app.sites_mut().add("web");
            if let Some(record) = this.app.sites_mut().get_mut(site) {
                record.host = "fake.invalid".to_owned();
            }
            this.app.connect_site(site);
        });
        assert!(
            super::super::tests::wait_until(&view, cx, |this| this.app.log_len() >= 2),
            "연결 로그가 두 줄 이상 쌓이지 않았다"
        );
        open_dock(cx);
        click(cx, "dock-tab-log");
        assert!(
            cx.debug_bounds("log-line-1").is_some(),
            "로그 줄이 그려지지 않았다"
        );
        (view, cx)
    }

    fn select_two_lines(cx: &mut VisualTestContext) {
        let from = cx.debug_bounds("log-time-0").expect("첫 줄 시각");
        let to = cx.debug_bounds("log-kind-1").expect("둘째 줄 종류");
        let start = gpui::point(from.left() + gpui::px(1.0), from.center().y);
        drag_to(cx, start, to.center(), false, |_| {});
    }

    fn selected_text(cx: &mut VisualTestContext) -> String {
        cx.update(gpui_base::TextSelection::selected_text)
    }

    #[gpui::test]
    fn 본문이_한_프레임을_그린다(cx: &mut TestAppContext) {
        let (view, cx) = open_log(cx);
        let count = view.read_with(cx, |this, _| this.app.log_len());
        assert!(cx.debug_bounds("log-body").is_some());
        assert!(
            cx.debug_bounds(leak(format!("log-line-{}", count - 1)))
                .is_some()
        );
    }

    #[gpui::test]
    fn 로그_줄은_고를_수_있는_라벨이고_열_x가_원본과_같다(
        cx: &mut TestAppContext,
    ) {
        use crate::ui::log_panel::{COLUMN_GAP, KIND_WIDTH, PAD_X, TIME_WIDTH};
        let (_view, cx) = open_log(cx);
        let line = cx.debug_bounds("log-line-0").expect("줄");
        let time = cx.debug_bounds("log-time-0").expect("시각");
        let kind = cx.debug_bounds("log-kind-0").expect("종류");
        let body = cx.debug_bounds("log-body-0").expect("본문");
        let left = |b: gpui::Bounds<gpui::Pixels>| f32::from(b.left());
        assert!((left(time) - left(line) - PAD_X).abs() < 0.5);
        assert!((left(kind) - left(time) - TIME_WIDTH - COLUMN_GAP).abs() < 0.5);
        assert!((left(body) - left(kind) - KIND_WIDTH - COLUMN_GAP).abs() < 0.5);
        select_two_lines(cx);
        assert!(
            !selected_text(cx).is_empty(),
            "끌어도 글자가 골라지지 않았다"
        );
    }

    #[gpui::test]
    fn 로그를_끌어_고른_글자만_복사된다(cx: &mut TestAppContext) {
        let (view, cx) = open_log(cx);
        select_two_lines(cx);
        let picked = selected_text(cx);
        let lines = view.read_with(cx, |this, _| this.app.log_lines(0..2));
        assert!(
            picked.contains(&lines[0].text),
            "첫 줄 본문이 빠졌다: {picked:?}"
        );
        assert!(
            picked.contains(lines[1].kind.label()),
            "둘째 줄 종류가 빠졌다: {picked:?}"
        );
        assert!(
            !picked.contains(&lines[1].text),
            "고르지 않은 둘째 줄 본문이 들었다: {picked:?}"
        );
    }

    #[gpui::test]
    fn 우클릭해도_고른_글자가_남는다(cx: &mut TestAppContext) {
        let (_view, cx) = open_log(cx);
        select_two_lines(cx);
        let before = selected_text(cx);
        right_click(cx, "log-body-0");
        assert!(
            cx.debug_bounds("log-menu-copy").is_some(),
            "복사 메뉴가 뜨지 않았다"
        );
        assert_eq!(selected_text(cx), before, "우클릭이 고른 글자를 접었다");
    }

    #[gpui::test]
    fn 메뉴의_복사가_고른_글자를_클립보드로_보낸다(cx: &mut TestAppContext) {
        let (_view, cx) = open_log(cx);
        select_two_lines(cx);
        let picked = selected_text(cx);
        right_click(cx, "log-body-0");
        click(cx, "log-menu-copy");
        let copied = cx.read_from_clipboard().and_then(|item| item.text());
        assert_eq!(copied.as_deref(), Some(picked.as_str()));
    }

    #[gpui::test]
    fn 고른_것이_없으면_복사가_흐리다(cx: &mut TestAppContext) {
        let (_view, cx) = open_log(cx);
        right_click(cx, "log-body-0");
        assert!(
            cx.debug_bounds("log-menu-copy-disabled").is_some(),
            "고른 것 없이 복사가 켜졌다"
        );
    }

    #[gpui::test]
    fn 메뉴는_팝업_규약과_카탈로그를_거친다(cx: &mut TestAppContext) {
        let _guard =
            crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
        let (_view, cx) = open_log(cx);
        right_click(cx, "log-body-0");
        assert!(cx.debug_bounds("log-menu-copy").is_some());
        assert_eq!(crate::i18n::menu_copy(), "복사");
    }

    #[gpui::test]
    fn 잘린_칸은_원문을_툴팁으로_보인다(cx: &mut TestAppContext) {
        let (_view, cx) = open_log(cx);
        assert!(cx.debug_bounds("log-tip-0").is_none(), "넓은 창에서 잘렸다");
        cx.simulate_resize(gpui::size(gpui::px(260.0), gpui::px(700.0)));
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("log-tip-0").is_some(),
            "좁은 창에서 잘린 칸에 툴팁 자리가 없다"
        );
    }

    #[gpui::test]
    fn 같은_연결별_탭을_다시_눌러도_선택은_남는다(cx: &mut TestAppContext) {
        let (view, cx, ids) = with_rows(cx, 2);
        click(cx, "queue-row-1");
        click(cx, "queue-site-all");
        assert_eq!(selected(&view, cx), [ids[1]]);
    }
}
