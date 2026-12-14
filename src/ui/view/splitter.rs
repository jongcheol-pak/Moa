use crate::app::layout::{ComputedLayout, PanelId, Rect, SplitDir};
use gpui::{
    AnyElement, App, InteractiveElement, IntoElement, MouseButton, ParentElement, Styled, Window,
    div, prelude::FluentBuilder, px,
};
use gpui_component::ActiveTheme;
use std::rc::Rc;

pub type OnSplitterDown = Rc<dyn Fn(usize, &mut Window, &mut App)>;

const GRAB_PAD: f32 = 3.0;

fn place(element: gpui::Div, rect: Rect) -> gpui::Div {
    element
        .absolute()
        .left(px(rect.x as f32))
        .top(px(rect.y as f32))
        .w(px(rect.w.max(0) as f32))
        .h(px(rect.h.max(0) as f32))
}

/// 자유 분할 배치 (FR-1·FR-2) — 패널을 계산된 자리에 두고 그 사이에 끌 수 있는 1px 경계를 긋는다.
/// 패널이 둘 이상이면 활성 패널에 테두리를 둘러 입력이 가는 곳을 보인다
pub fn layout(
    computed: &ComputedLayout,
    active: PanelId,
    mut panes: Vec<(PanelId, AnyElement)>,
    on_down: OnSplitterDown,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let many = computed.panes.len() > 1;
    let mut root = div().size_full().relative();
    for (id, rect) in &computed.panes {
        let Some(at) = panes.iter().position(|(pane, _)| pane == id) else {
            continue;
        };
        let (_, element) = panes.swap_remove(at);
        root = root.child(place(div(), *rect).overflow_hidden().child(element).when(
            many && *id == active,
            |pane| {
                pane.child(
                    div()
                        .absolute()
                        .inset_0()
                        .border_1()
                        .border_color(theme.ring),
                )
            },
        ));
    }
    for (index, splitter) in computed.splitters.iter().enumerate() {
        let line = splitter.rect;
        let grab = match splitter.dir {
            SplitDir::Horizontal => Rect {
                x: line.x - GRAB_PAD as i32,
                w: line.w + 2 * GRAB_PAD as i32,
                ..line
            },
            SplitDir::Vertical => Rect {
                y: line.y - GRAB_PAD as i32,
                h: line.h + 2 * GRAB_PAD as i32,
                ..line
            },
        };
        let down = on_down.clone();
        let handle = place(div(), grab)
            .debug_selector(move || format!("splitter-{index}"))
            .flex()
            .justify_center()
            .items_center()
            .map(|handle| match splitter.dir {
                SplitDir::Horizontal => handle
                    .cursor_col_resize()
                    .child(div().w(px(1.0)).h_full().bg(theme.border)),
                SplitDir::Vertical => handle
                    .cursor_row_resize()
                    .child(div().h(px(1.0)).w_full().bg(theme.border)),
            })
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                down(index, window, cx);
            });
        root = root.child(handle);
    }
    root.into_any_element()
}
