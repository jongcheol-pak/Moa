use super::*;
use eframe::egui;

/// 100×100 창 — 가장자리 판정만 보므로 위치는 원점으로 둔다
pub(super) fn window() -> egui::Rect {
    egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(100.0, 100.0))
}

#[test]
pub(super) fn 창_안쪽에서는_크기_조절이_아니다() {
    assert_eq!(
        resize_direction(egui::pos2(50.0, 50.0), window(), 4.0),
        None
    );
}

#[test]
pub(super) fn 창_밖은_판정하지_않는다() {
    // 다른 창 위에 있는 포인터까지 잡으면 엉뚱한 곳에서 커서가 바뀐다
    assert_eq!(
        resize_direction(egui::pos2(-5.0, 50.0), window(), 4.0),
        None
    );
}

#[test]
pub(super) fn 네_변을_각각_판정한다() {
    let (w, m) = (window(), 4.0);
    assert_eq!(
        resize_direction(egui::pos2(1.0, 50.0), w, m),
        Some(egui::ResizeDirection::West)
    );
    assert_eq!(
        resize_direction(egui::pos2(99.0, 50.0), w, m),
        Some(egui::ResizeDirection::East)
    );
    assert_eq!(
        resize_direction(egui::pos2(50.0, 1.0), w, m),
        Some(egui::ResizeDirection::North)
    );
    assert_eq!(
        resize_direction(egui::pos2(50.0, 99.0), w, m),
        Some(egui::ResizeDirection::South)
    );
}

#[test]
pub(super) fn 모서리는_변보다_먼저_판정된다() {
    // 두 변이 겹치는 자리를 변으로 판정하면 대각선 크기 조절을 할 수 없다
    let (w, m) = (window(), 4.0);
    assert_eq!(
        resize_direction(egui::pos2(1.0, 1.0), w, m),
        Some(egui::ResizeDirection::NorthWest)
    );
    assert_eq!(
        resize_direction(egui::pos2(99.0, 1.0), w, m),
        Some(egui::ResizeDirection::NorthEast)
    );
    assert_eq!(
        resize_direction(egui::pos2(1.0, 99.0), w, m),
        Some(egui::ResizeDirection::SouthWest)
    );
    assert_eq!(
        resize_direction(egui::pos2(99.0, 99.0), w, m),
        Some(egui::ResizeDirection::SouthEast)
    );
}

#[test]
pub(super) fn 최대화_중에는_크기_조절을_받지_않는다() {
    // 최대화된 창은 크기를 바꿀 수 없다 — 가드가 빠지면 가장자리에서 커서만 바뀌고 동작하지 않는
    // 어정쩡한 상태가 된다. 이 분기는 `resize_direction`이 아니라 여기 있어 Context가 필요하다
    let ctx = egui::Context::default();
    assert_eq!(show_resize_handles(&ctx, true, RIGHT_GROUP_BASE), None);
}

#[test]
pub(super) fn 도는_아이콘은_가운데에_놓인다() {
    // `TextShape::pos`는 좌상단이라 중심을 그대로 넘기면 글자가 오른쪽 아래로 밀린다 —
    // 실제로 도는 아이콘이 문구보다 아래에 떴다(2026-08-22 사용자 보고)
    let center = egui::pos2(100.0, 18.0);
    let size = egui::vec2(14.0, 20.0);
    let top_left = text_top_left(center, size);

    assert_eq!(top_left, egui::pos2(93.0, 8.0));
    // 좌상단에서 크기만큼 내려온 사각형의 한가운데가 다시 `center`여야 한다
    let drawn = egui::Rect::from_min_size(top_left, size);
    assert_eq!(drawn.center(), center, "그려진 자리의 가운데가 어긋난다");
}

#[test]
pub(super) fn 받는_중에는_문구가_갈리고_눌리지_않는다() {
    // 두 번 누르면 두 번 받는다 — 그래서 받는 동안에는 클릭 자체가 나오지 않아야 한다
    let downloading = UpdateBadge {
        visible: true,
        downloading: true,
        percent: None,
        update_enabled: true,
    };
    let idle = UpdateBadge {
        visible: true,
        downloading: false,
        percent: None,
        update_enabled: true,
    };
    // 문구가 갈린다
    assert_eq!(badge_parts(idle).1, crate::i18n::update_available());
    assert_eq!(
        badge_parts(downloading).1,
        crate::i18n::update_downloading()
    );
    // 전체 크기를 알면 그 자리에 백분율이 든다 (T3 acceptance ⓐ·ⓑ)
    let with_percent = UpdateBadge {
        percent: Some(42),
        ..downloading
    };
    assert_eq!(
        badge_parts(with_percent).1,
        crate::i18n::dynamic::update_downloading_percent(42)
    );
    assert_eq!(
        badge_parts(with_percent).0,
        badge_parts(downloading).0,
        "아이콘은 그대로다 — 갈리는 것은 글자뿐이다"
    );
    assert_ne!(
        badge_parts(idle).0,
        badge_parts(downloading).0,
        "아이콘도 갈린다"
    );

    // 배지 자리를 눌러도 명령이 나오지 않는다
    let ctx = egui::Context::default();
    let first = run_frame_with(&ctx, 0.0, Vec::new(), downloading);
    let badge_x = 800.0 - RIGHT_GROUP_BASE - 1.0;
    assert!(first.right_group_width > RIGHT_GROUP_BASE);
    let frames = [
        run_frame_with(
            &ctx,
            0.05,
            vec![egui::Event::PointerMoved(egui::pos2(badge_x, 18.0))],
            downloading,
        ),
        run_frame_with(
            &ctx,
            0.10,
            vec![press(egui::pos2(badge_x, 18.0), true)],
            downloading,
        ),
        run_frame_with(
            &ctx,
            0.15,
            vec![press(egui::pos2(badge_x, 18.0), false)],
            downloading,
        ),
    ];
    let commands: Vec<_> = frames.iter().map(|frame| frame.command).collect();
    assert!(
        !commands.contains(&Some(Command::StartUpdate)),
        "받는 중에 눌려 명령이 나왔다: {commands:?}"
    );
}

#[test]
pub(super) fn 배지_자리에서_눌러도_창이_끌리지_않는다() {
    // D13이 겨냥한 회귀의 나머지 절반 — 끌기 영역이 배지 폭을 셈하지 않으면
    // 배지를 누르는 순간 OS 창 이동 루프가 열려 그 클릭이 삼켜진다
    let badge = UpdateBadge {
        visible: true,
        downloading: false,
        percent: None,
        update_enabled: true,
    };
    let ctx = egui::Context::default();
    // 첫 프레임으로 그 프레임의 우측 폭을 얻는다(폭은 글꼴에 따라 달라 미리 알 수 없다)
    let first = run_frame_with(&ctx, 0.0, Vec::new(), badge);
    assert!(
        first.right_group_width > RIGHT_GROUP_BASE,
        "배지가 서면 우측 폭이 넓어져야 한다"
    );
    // 배지가 놓인 자리 — 설정 버튼(36px) 왼쪽
    let badge_x = 800.0 - RIGHT_GROUP_BASE - 1.0;
    let frames = [
        run_frame_with(
            &ctx,
            0.05,
            vec![egui::Event::PointerMoved(egui::pos2(badge_x, 18.0))],
            badge,
        ),
        run_frame_with(
            &ctx,
            0.10,
            vec![press(egui::pos2(badge_x, 18.0), true)],
            badge,
        ),
        run_frame_with(
            &ctx,
            0.15,
            vec![egui::Event::PointerMoved(egui::pos2(badge_x - 30.0, 18.0))],
            badge,
        ),
    ];
    let windows: Vec<_> = frames.iter().map(|frame| frame.window).collect();
    assert!(
        !windows.contains(&Some(WindowRequest::Drag)),
        "배지 위에서 끌기를 요청했다: {windows:?}"
    );
    // **같은 자리**에서 위쪽 변 크기 조절도 비켜야 한다 — 둘 중 하나만 지키면
    // 그 자리를 누르는 클릭이 여전히 삼켜진다
    let window = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
    assert!(
        over_titlebar_button(badge_x, window, first.right_group_width),
        "배지가 놓인 x에서 크기 조절이 비켜주지 않는다"
    );
}

#[test]
pub(super) fn 배지가_없으면_우측_폭이_종전과_같다() {
    // 기존 시험(`위쪽_변은_버튼_구간을_비켜준다`)이 174를 전제하므로 이 값이 흔들리면
    // 그 시험이 조용히 다른 것을 재게 된다
    let ctx = egui::Context::default();
    let outcome = run_frame_with(&ctx, 0.0, Vec::new(), UpdateBadge::default());
    assert_eq!(outcome.right_group_width, RIGHT_GROUP_BASE);
}

#[test]
pub(super) fn 배지가_서면_비켜주는_구간도_함께_넓어진다() {
    // D13이 겨냥한 회귀 — 배지가 우측 그룹을 넓혔는데 이 판정만 기본 폭에 머물면
    // 배지 위쪽 4px에서 크기 조절 루프가 열려 그 클릭이 삼켜진다
    let wide = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(600.0, 100.0));
    let badge_width = 100.0;
    let with_badge = RIGHT_GROUP_BASE + badge_width;
    // 배지가 놓이는 자리 — 기본 폭 밖이지만 넓어진 폭 안이다
    let x = wide.max.x - RIGHT_GROUP_BASE - badge_width / 2.0;

    assert!(
        !over_titlebar_button(x, wide, RIGHT_GROUP_BASE),
        "기본 폭만 보면 이 자리는 버튼 구간 밖이다"
    );
    assert!(
        over_titlebar_button(x, wide, with_badge),
        "배지 폭을 더한 값을 넘기면 비켜줘야 한다"
    );
}

#[test]
pub(super) fn 위쪽_변은_버튼_구간을_비켜준다() {
    // 버튼 위쪽 4px가 크기 조절에 먹히면 그 버튼을 누를 수 없다.
    // 창 폭 100px에서 좌측 38px·우측 174px 구간이 버튼 자리이므로 여기서는 폭을 넉넉히 잡는다
    let wide = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(600.0, 100.0));
    assert!(over_titlebar_button(10.0, wide, RIGHT_GROUP_BASE)); // 좌측 토글 자리
    assert!(over_titlebar_button(590.0, wide, RIGHT_GROUP_BASE)); // 우측 캡션 버튼 자리
    assert!(!over_titlebar_button(300.0, wide, RIGHT_GROUP_BASE)); // 가운데 — 제목 자리
}

#[test]
pub(super) fn 경계_바로_안쪽까지_잡는다() {
    // margin과 정확히 같은 거리도 가장자리로 본다 — 4px 띠가 3px로 좁아지면 잡기 어려워진다
    let (w, m) = (window(), 4.0);
    assert_eq!(
        resize_direction(egui::pos2(4.0, 50.0), w, m),
        Some(egui::ResizeDirection::West)
    );
    assert_eq!(resize_direction(egui::pos2(4.1, 50.0), w, m), None);
}

// ── 타이틀바 끌기·더블클릭 판정 (헤드리스 egui) ──

/// 드래그 영역 안의 한 점 — 좌우 버튼군을 피한 빈 자리
pub(super) const DRAG_POS: egui::Pos2 = egui::pos2(300.0, 18.0);

/// 타이틀바 한 프레임을 돌리고 이번 프레임의 창 요청을 돌려준다.
/// 창 조작 판정은 프레임에 걸친 포인터 상태에서 나오므로 한 프레임만으로는 볼 수 없다
pub(super) fn run_frame(
    ctx: &egui::Context,
    time: f64,
    events: Vec<egui::Event>,
) -> Option<WindowRequest> {
    run_frame_with(ctx, time, events, UpdateBadge::default()).window
}

/// 배지를 세운 채 한 프레임 돌리고 **결과 전체**를 돌려준다 —
/// 배지가 놓인 x를 알려면 그 프레임의 우측 폭(`right_group_width`)이 필요하다
pub(super) fn run_frame_with(
    ctx: &egui::Context,
    time: f64,
    events: Vec<egui::Event>,
    badge: UpdateBadge,
) -> TitlebarOutcome {
    let input = egui::RawInput {
        time: Some(time),
        events,
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(800.0, TITLEBAR_HEIGHT),
        )),
        ..Default::default()
    };
    let mut outcome = TitlebarOutcome::default();
    let _ = ctx.run_ui(input, |ui| {
        outcome = show_titlebar(
            ui,
            "제목",
            TitlebarState {
                maximized: false,
                sidebar_collapsed: false,
            },
            None,
            badge,
        );
    });
    outcome
}

pub(super) fn press(pos: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

#[test]
pub(super) fn 제자리_클릭은_창을_끌지_않는다() {
    // 누른 즉시 끌기를 요청하면 OS 창 이동 루프가 열려, 손이 미세하게 흔들린 만큼
    // 창이 따라 움직인다 — 최대화 토글이 그 위에 겹치면 화면이 떨리며 바뀐다
    let ctx = egui::Context::default();
    let frames = [
        run_frame(&ctx, 0.0, vec![egui::Event::PointerMoved(DRAG_POS)]),
        run_frame(&ctx, 0.05, vec![press(DRAG_POS, true)]),
        run_frame(&ctx, 0.10, vec![press(DRAG_POS, false)]),
    ];
    assert!(
        !frames.contains(&Some(WindowRequest::Drag)),
        "제자리 클릭에서 끌기를 요청했다: {frames:?}"
    );
}

#[test]
pub(super) fn 더블클릭은_끌기_없이_최대화만_토글한다() {
    // 프레임 간격은 egui가 더블클릭으로 묶는 시간(`max_double_click_delay`, 0.3초) 안이어야 한다
    let ctx = egui::Context::default();
    let frames = [
        run_frame(&ctx, 0.0, vec![egui::Event::PointerMoved(DRAG_POS)]),
        run_frame(&ctx, 0.05, vec![press(DRAG_POS, true)]),
        run_frame(&ctx, 0.10, vec![press(DRAG_POS, false)]),
        run_frame(&ctx, 0.15, vec![press(DRAG_POS, true)]),
        run_frame(&ctx, 0.20, vec![press(DRAG_POS, false)]),
    ];
    assert!(
        !frames.contains(&Some(WindowRequest::Drag)),
        "더블클릭 도중 끌기를 요청했다: {frames:?}"
    );
    assert!(
        frames.contains(&Some(WindowRequest::ToggleMaximize)),
        "더블클릭이 최대화 토글로 이어지지 않았다: {frames:?}"
    );
}

#[test]
pub(super) fn 다른_자리를_누른_직후에도_더블클릭이_최대화를_토글한다() {
    // egui는 앞선 클릭에서 0.6초 안에 든 더블클릭을 **트리플클릭**으로 센다
    // (`max_double_click_delay`의 두 배). 앞선 클릭이 **다른 자리**면 이어지는 두 번째
    // 클릭이 더블로 서지 못하고 세 번째가 트리플이 되어, 최대화가 통째로 죽는다
    let ctx = egui::Context::default();
    let 앞선 = egui::pos2(500.0, 18.0);
    let frames = [
        run_frame(&ctx, 0.0, vec![egui::Event::PointerMoved(앞선)]),
        run_frame(&ctx, 0.05, vec![press(앞선, true)]),
        run_frame(&ctx, 0.10, vec![press(앞선, false)]),
        run_frame(&ctx, 0.15, vec![egui::Event::PointerMoved(DRAG_POS)]),
        run_frame(&ctx, 0.20, vec![press(DRAG_POS, true)]),
        run_frame(&ctx, 0.25, vec![press(DRAG_POS, false)]),
        run_frame(&ctx, 0.30, vec![press(DRAG_POS, true)]),
        run_frame(&ctx, 0.35, vec![press(DRAG_POS, false)]),
    ];
    assert!(
        frames.contains(&Some(WindowRequest::ToggleMaximize)),
        "앞선 클릭 뒤의 더블클릭이 최대화로 이어지지 않았다: {frames:?}"
    );
}

#[test]
pub(super) fn 설정_메뉴_폭_안에서_라벨이_한_줄로_그려진다() {
    // 사용자가 본 결함이 그대로 재현되는 자리다 — 폭이 모자라면 `Open source licenses`가
    // 두 줄로 접힌다. **폭 계산을 되풀이해 견주지 않는다**(그러면 늘 참이라 아무것도
    // 지키지 못한다) — 잰 폭을 줄바꿈 한계로 삼아 **실제로 몇 줄이 나오는지**를 본다
    let ctx = egui::Context::default();
    for language in [
        crate::app::settings::LanguageSetting::Korean,
        crate::app::settings::LanguageSetting::English,
    ] {
        let _guard = crate::i18n::LanguageGuard::lock(language);
        let mut folded: Vec<(String, usize)> = Vec::new();
        let _ = ctx.run_ui(Default::default(), |ui| {
            // **실제 팝업과 같은 순서로 스타일을 세운다** — egui가 메뉴 스타일을 먼저
            // 입히고 그 위에 앱 토큰이 온다. 이 순서를 빼고 재면 여백이 전역 기본값
            // (4px)으로 잡혀, 실제로는 12px씩 떼는 화면과 다른 폭을 검사하게 된다
            egui::containers::menu::menu_style(ui.style_mut());
            theme::menu_style(ui);
            let width = settings_menu_width(ui);
            let font = egui::TextStyle::Button.resolve(ui.style());
            // 항목은 버튼이라 좌우 여백을 먼저 떼고 남은 자리에 글자가 앉는다
            let wrap = width - ui.style().spacing.button_padding.x * 2.0;
            for label in [
                crate::i18n::settings_title(),
                crate::i18n::titlebar_updates(),
                crate::i18n::titlebar_release_notes(),
                crate::i18n::titlebar_licenses(),
                crate::i18n::titlebar_about(),
            ] {
                let rows = ui
                    .painter()
                    .layout(label.to_owned(), font.clone(), theme::TEXT, wrap)
                    .rows
                    .len();
                if rows != 1 {
                    folded.push((label.to_owned(), rows));
                }
            }
        });
        assert!(
            folded.is_empty(),
            "{language:?}에서 접힌 항목이 있다: {folded:?}"
        );
    }
}

#[test]
pub(super) fn 충분히_움직이면_창을_끈다() {
    // 끌기 자체는 살아 있어야 한다 — egui는 클릭도 받는 위젯에서 포인터가
    // 조금 움직인 뒤에야 끌기로 판정한다(`max_click_dist`)
    let ctx = egui::Context::default();
    let moved = DRAG_POS + egui::vec2(20.0, 0.0);
    let frames = [
        run_frame(&ctx, 0.0, vec![egui::Event::PointerMoved(DRAG_POS)]),
        run_frame(&ctx, 0.05, vec![press(DRAG_POS, true)]),
        run_frame(&ctx, 0.10, vec![egui::Event::PointerMoved(moved)]),
        run_frame(&ctx, 0.15, vec![egui::Event::PointerMoved(moved)]),
    ];
    assert!(
        frames.contains(&Some(WindowRequest::Drag)),
        "충분히 움직였는데 끌기를 요청하지 않았다: {frames:?}"
    );
}
