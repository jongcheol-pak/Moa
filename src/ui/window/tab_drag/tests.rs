use super::MoaWindow;
use super::tests::{drag_to, leak, open};
use crate::app::layout::PanelId;
use crate::panel::tabs::TabId;
use crate::ui::view::tabs::STRIP_HEIGHT;
use gpui::{Bounds, Entity, Pixels, TestAppContext, VisualTestContext, point, px};

const ZONES: [&str; 5] = ["left", "right", "up", "down", "center"];

fn panel_count(view: &Entity<MoaWindow>, cx: &mut VisualTestContext) -> usize {
    view.update(cx, |this, _| this.app.view_mut().layout().panel_count())
}

fn tab_ids(view: &Entity<MoaWindow>, cx: &mut VisualTestContext, panel: u32) -> Vec<TabId> {
    view.update(cx, |this, _| {
        this.app
            .view_mut()
            .panel(PanelId(panel))
            .map(|panel| panel.tabs().iter().map(|tab| tab.id).collect())
            .unwrap_or_default()
    })
}

fn panel_ids(view: &Entity<MoaWindow>, cx: &mut VisualTestContext) -> Vec<u32> {
    view.update(cx, |this, _| {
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
    })
}

fn add_tab(view: &Entity<MoaWindow>, cx: &mut VisualTestContext, panel: u32) {
    let repaint = view.read_with(cx, |this, _| this.repaint.clone());
    view.update(cx, |this, cx| {
        if let Some(state) = this.app.view_mut().panel_mut(PanelId(panel)) {
            state.new_tab(&repaint);
        }
        cx.notify();
    });
    cx.run_until_parked();
}

fn split_two(cx: &mut TestAppContext) -> (Entity<MoaWindow>, &mut VisualTestContext) {
    let (view, cx) = open(cx);
    cx.simulate_keystrokes("ctrl-alt-right");
    cx.run_until_parked();
    assert_eq!(
        panel_ids(&view, cx),
        vec![0, 1],
        "좌우 두 패널을 만들지 못했다"
    );
    (view, cx)
}

fn tab_point(cx: &mut VisualTestContext, panel: u32, index: usize) -> gpui::Point<Pixels> {
    cx.debug_bounds(leak(format!("tab-{panel}-{index}")))
        .unwrap_or_else(|| panic!("{panel} 패널의 {index}번 탭이 그려지지 않았다"))
        .center()
}

fn body(cx: &mut VisualTestContext, panel: u32) -> Bounds<Pixels> {
    let pane = cx
        .debug_bounds(leak(format!("pane-{panel}")))
        .unwrap_or_else(|| panic!("{panel} 패널이 그려지지 않았다"));
    Bounds {
        origin: point(pane.origin.x, pane.origin.y + px(STRIP_HEIGHT)),
        size: gpui::size(pane.size.width, pane.size.height - px(STRIP_HEIGHT)),
    }
}

fn right_edge(body: Bounds<Pixels>) -> gpui::Point<Pixels> {
    point(body.origin.x + body.size.width - px(4.0), body.center().y)
}

fn top_edge(body: Bounds<Pixels>) -> gpui::Point<Pixels> {
    point(body.center().x, body.origin.y + px(4.0))
}

fn bottom_edge(body: Bounds<Pixels>) -> gpui::Point<Pixels> {
    point(body.center().x, body.origin.y + body.size.height - px(4.0))
}

fn overlay(cx: &mut VisualTestContext, panel: u32) -> Vec<&'static str> {
    ZONES
        .into_iter()
        .filter(|zone| {
            cx.debug_bounds(leak(format!("tab-drop-{panel}-{zone}")))
                .is_some()
        })
        .collect()
}

#[gpui::test]
fn 오른쪽_가장자리에_놓으면_나뉘고_새_패널에_그_탭만_있다(
    cx: &mut TestAppContext,
) {
    let (view, cx) = split_two(cx);
    add_tab(&view, cx, 0);
    let moved = tab_ids(&view, cx, 0)[1];
    let from = tab_point(cx, 0, 1);
    let to = right_edge(body(cx, 1));

    drag_to(cx, from, to, false, |_| {});

    assert_eq!(panel_ids(&view, cx), vec![0, 1, 2], "패널이 나뉘지 않았다");
    assert_eq!(
        tab_ids(&view, cx, 2),
        vec![moved],
        "새 패널에 끈 탭 하나만 있어야 한다"
    );
    assert_eq!(tab_ids(&view, cx, 0).len(), 1, "끈 탭이 원래 패널에 남았다");
    let right = body(cx, 1);
    let opened = body(cx, 2);
    assert!(
        opened.origin.x > right.origin.x,
        "새 패널이 오른쪽에 서지 않았다"
    );
}

#[gpui::test]
fn 위쪽_가장자리에_놓으면_위아래로_나뉜다(cx: &mut TestAppContext) {
    let (view, cx) = split_two(cx);
    add_tab(&view, cx, 0);
    let from = tab_point(cx, 0, 1);
    let to = top_edge(body(cx, 1));

    drag_to(cx, from, to, false, |_| {});

    assert_eq!(panel_count(&view, cx), 3);
    let below = body(cx, 1);
    let above = body(cx, 2);
    assert!(
        above.origin.y < below.origin.y,
        "새 패널이 위에 서지 않았다"
    );
    assert_eq!(above.origin.x, below.origin.x);
}

#[gpui::test]
fn 다른_패널_가운데에_놓으면_그_패널로_옮겨_활성이_된다(
    cx: &mut TestAppContext,
) {
    let (view, cx) = split_two(cx);
    add_tab(&view, cx, 0);
    let moved = tab_ids(&view, cx, 0)[1];
    let from = tab_point(cx, 0, 1);
    let to = body(cx, 1).center();

    drag_to(cx, from, to, false, |_| {});

    assert_eq!(
        panel_count(&view, cx),
        2,
        "가운데에 놓았는데 패널 수가 바뀌었다"
    );
    let right = tab_ids(&view, cx, 1);
    assert_eq!(right.len(), 2);
    assert!(right.contains(&moved));
    let active = view.update(cx, |this, _| {
        this.app
            .view_mut()
            .panel(PanelId(1))
            .map(|panel| panel.active_tab_id())
    });
    assert_eq!(active, Some(moved), "옮긴 탭이 활성이 아니다");
}

#[gpui::test]
fn 탭_하나뿐인_패널에서_옮기면_원래_패널이_닫힌다(cx: &mut TestAppContext) {
    let (view, cx) = split_two(cx);
    let moved = tab_ids(&view, cx, 0)[0];
    let from = tab_point(cx, 0, 0);
    let to = body(cx, 1).center();

    drag_to(cx, from, to, false, |_| {});

    assert_eq!(panel_ids(&view, cx), vec![1], "빈 패널이 닫히지 않았다");
    assert!(tab_ids(&view, cx, 1).contains(&moved));
}

#[gpui::test]
fn 끄는_동안_놓일_자리가_강조되고_놓으면_사라진다(cx: &mut TestAppContext) {
    let (view, cx) = split_two(cx);
    add_tab(&view, cx, 0);
    let from = tab_point(cx, 0, 1);
    let to = bottom_edge(body(cx, 1));
    let mut during = Vec::new();
    let mut pill = false;

    drag_to(cx, from, to, false, |cx| {
        during = overlay(cx, 1);
        pill = cx.debug_bounds("drag-preview").is_some();
    });

    assert_eq!(during, vec!["down"], "아래쪽 절반 강조가 서지 않았다");
    assert!(pill, "끄는 동안 탭 알약이 커서를 따라오지 않았다");
    let drag = view.read_with(cx, |this, _| this.tab_drop);
    assert!(drag.is_none(), "놓은 뒤에도 강조 상태가 남았다");
    for panel in panel_ids(&view, cx) {
        assert!(
            overlay(cx, panel).is_empty(),
            "놓은 뒤에도 {panel} 패널에 강조가 그려졌다"
        );
    }
}

#[gpui::test]
fn 탭_하나뿐인_패널은_자기_본문_위에서_강조하지_않는다(
    cx: &mut TestAppContext,
) {
    let (view, cx) = split_two(cx);
    let from = tab_point(cx, 0, 0);
    let to = bottom_edge(body(cx, 0));
    let mut during = vec!["미측정"];

    drag_to(cx, from, to, false, |cx| during = overlay(cx, 0));

    assert!(during.is_empty(), "자기 본문에 강조가 섰다: {during:?}");
    assert_eq!(panel_count(&view, cx), 2);
    assert_eq!(tab_ids(&view, cx, 0).len(), 1);
}

fn active_tab(view: &Entity<MoaWindow>, cx: &mut VisualTestContext, panel: u32) -> Option<TabId> {
    view.update(cx, |this, _| {
        this.app
            .view_mut()
            .panel(PanelId(panel))
            .map(|panel| panel.active_tab_id())
    })
}

fn tab_side(
    cx: &mut VisualTestContext,
    panel: u32,
    index: usize,
    right: bool,
) -> gpui::Point<Pixels> {
    let tab = cx
        .debug_bounds(leak(format!("tab-{panel}-{index}")))
        .unwrap_or_else(|| panic!("{panel} 패널의 {index}번 탭이 그려지지 않았다"));
    let x = if right {
        tab.origin.x + tab.size.width - px(6.0)
    } else {
        tab.origin.x + px(6.0)
    };
    point(x, tab.center().y)
}

#[gpui::test]
fn 같은_탭_줄_끝에_놓으면_순서가_바뀌고_보던_탭은_그대로다(
    cx: &mut TestAppContext,
) {
    let (view, cx) = split_two(cx);
    add_tab(&view, cx, 0);
    add_tab(&view, cx, 0);
    let ids = tab_ids(&view, cx, 0);
    let watching = active_tab(&view, cx, 0);
    let from = tab_point(cx, 0, 0);
    let to = tab_side(cx, 0, 2, true);
    let mut guide = false;

    drag_to(cx, from, to, false, |cx| {
        guide = cx.debug_bounds("tab-insert-0-3").is_some()
    });

    assert!(guide, "끼울 자리에 가이드 선이 서지 않았다");
    assert_eq!(tab_ids(&view, cx, 0), vec![ids[1], ids[2], ids[0]]);
    assert_eq!(active_tab(&view, cx, 0), watching, "보던 탭이 바뀌었다");
    assert_eq!(panel_count(&view, cx), 2);
    assert!(
        cx.debug_bounds("tab-insert-0-3").is_none(),
        "놓은 뒤에도 가이드 선이 남았다"
    );
}

#[gpui::test]
fn 다른_패널_탭_줄에_놓으면_그_자리에_끼워진다(cx: &mut TestAppContext) {
    let (view, cx) = split_two(cx);
    add_tab(&view, cx, 0);
    add_tab(&view, cx, 1);
    let moved = tab_ids(&view, cx, 0)[0];
    let before = tab_ids(&view, cx, 1);
    let from = tab_point(cx, 0, 0);
    let to = tab_side(cx, 1, 1, false);

    drag_to(cx, from, to, false, |_| {});

    assert_eq!(tab_ids(&view, cx, 1), vec![before[0], moved, before[1]]);
    assert_eq!(
        active_tab(&view, cx, 1),
        Some(moved),
        "끼운 탭이 활성이 아니다"
    );
    assert_eq!(tab_ids(&view, cx, 0).len(), 1, "끈 탭이 원래 패널에 남았다");
}
