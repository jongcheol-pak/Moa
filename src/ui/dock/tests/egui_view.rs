use super::*;
use eframe::egui;

#[test]
pub(super) fn 탭_문구는_인벤토리_원문_그대로다() {
    // 인벤토리 #29~#32 — 건수는 호출부가 붙인다
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    assert_eq!(crate::i18n::dock_queue(), "전송 큐");
    assert_eq!(crate::i18n::dock_log(), "서버 로그");
    assert_eq!(crate::i18n::dock_success(), "성공");
    assert_eq!(crate::i18n::dock_failed(), "실패");
    // 아이콘은 **아이콘 글꼴의 것**이어야 한다 — 원본 글리프를 그대로 쓰면 두부가 된다
    for icon in [ICON_PAUSE, ICON_CLEAR, ICON_COLLAPSE, ICON_COPY] {
        let code = icon.chars().next().expect("한 글자") as u32;
        assert!(
            (0xE000..=0xF8FF).contains(&code),
            "아이콘 글꼴의 사용자 영역 밖이다: {icon:?} (U+{code:04X})"
        );
    }
}

#[test]
pub(super) fn 도크는_아래쪽_패널로_자리를_떼야_그리드가_남는다() {
    // T19 quality 리뷰 B1 — 사각형을 직접 잡아 `allocate_rect`로 떼면 위→아래 배치에서
    // 커서가 **화면 바닥 너머**로 밀려 뒤에 오는 그리드가 높이 0이 된다.
    // 앱이 기대는 것은 egui의 아래쪽 패널이 남은 자리를 줄여 준다는 성질이라, 그것을 고정한다
    let ctx = egui::Context::default();
    let mut before = 0.0;
    let mut after = 0.0;
    let height = 100.0;
    let _ = ctx.run_ui(Default::default(), |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            before = ui.available_rect_before_wrap().height();
            egui::Panel::bottom(egui::Id::new("도크 자리 시험"))
                .resizable(false)
                .default_size(height)
                .size_range(egui::Rangef::new(height, height))
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    ui.label("도크");
                });
            after = ui.available_rect_before_wrap().height();
        });
    });
    assert!(before > 0.0, "시험 자체가 성립하지 않았다");
    assert!(
        after > 0.0,
        "도크를 뗀 뒤 그리드 자리가 사라졌다 — 파일 목록이 통째로 보이지 않게 된다"
    );
    assert!(
        (before - after - height).abs() < 1.0,
        "뗀 높이가 도크 높이와 다르다: {before} → {after}"
    );
}

#[test]
pub(super) fn 도크_스트립은_큐와_로그_탭을_보인다() {
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    // 연결별 탭은 **스트립이 아니라 그 아래 줄**에 선다 (디자인 `:272` — 도크에 줄은 하나다).
    // 여기서는 위 줄이 네 탭을 그대로 내는지만 본다
    let queue = TransferQueue::new();
    let view = DockView {
        queue: &queue,
        failed: &[],
        connected: &[SiteId(1)],
    };
    let ctx = egui::Context::default();
    let mut state = DockState {
        panel: Some(DockPanel::Log),
        ..DockState::default()
    };
    let 글자 = draw_strip(&ctx, &mut state, &view);
    for 탭 in [
        crate::i18n::dock_queue(),
        crate::i18n::dock_log(),
        crate::i18n::dock_success(),
        crate::i18n::dock_failed(),
    ] {
        assert!(
            글자.iter().any(|text| text.starts_with(탭)),
            "`{탭}` 탭이 없다: {글자:?}"
        );
    }
}

#[test]
pub(super) fn 필터_탭을_바꾸면_선택이_비고_같은_탭은_남는다() {
    // Acceptance ④(필터 탭) — 보이는 목록이 통째로 갈리므로 고른 것을 남기지 않는다.
    // **같은 탭 재클릭은 비우지 않는다** — 이 대입은 이미 활성인 탭에도 실행되므로
    // 견주지 않으면 다시 누르는 것만으로 선택이 사라진다
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let queue = TransferQueue::new();
    let view = DockView {
        queue: &queue,
        failed: &[],
        connected: &[SiteId(1)],
    };
    let 고른것: HashSet<TransferId> = [TransferId(1), TransferId(2)].into_iter().collect();

    // `전체` 탭에서 `성공` 탭으로 — 비운다
    let mut state = DockState {
        panel: Some(DockPanel::Queue),
        filter: QueueFilter::All,
        queue_selection: 고른것.clone(),
        queue_anchor: Some(TransferId(1)),
        ..DockState::default()
    };
    let 성공_탭 = 탭_가운데(&state, &view, crate::i18n::dock_success());
    click_strip(&mut state, &view, 성공_탭);
    assert_eq!(
        state.filter,
        QueueFilter::Done,
        "필터 탭 클릭이 먹지 않았다"
    );
    assert!(
        state.queue_selection.is_empty(),
        "필터 탭을 바꿨는데 고른 것이 남았다"
    );
    assert_eq!(state.queue_anchor, None);

    // 이미 활성인 `성공` 탭을 다시 누른다 — 그대로 남는다
    let mut state = DockState {
        panel: Some(DockPanel::Queue),
        filter: QueueFilter::Done,
        queue_selection: 고른것.clone(),
        queue_anchor: Some(TransferId(1)),
        ..DockState::default()
    };
    click_strip(&mut state, &view, 성공_탭);
    assert_eq!(state.filter, QueueFilter::Done);
    assert_eq!(
        state.queue_selection, 고른것,
        "같은 탭을 다시 눌렀는데 고른 것이 사라졌다"
    );
    assert_eq!(state.queue_anchor, Some(TransferId(1)));
}

/// 그 문구로 시작하는 탭 글자의 한가운데 — 탭 폭이 건수·글꼴에 따라 달라 자리를 잰다.
///
/// 상태를 고치지 않는다(사본에 그린다) — 자리를 재는 것뿐이라 클릭이 없다
pub(super) fn 탭_가운데(state: &DockState, view: &DockView<'_>, 문구: &str) -> egui::Pos2 {
    let state = &mut state.clone();
    let ctx = egui::Context::default();
    let output = ctx.run_ui(Default::default(), |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            let rect =
                egui::Rect::from_min_size(ui.max_rect().min, egui::vec2(900.0, STRIP_HEIGHT));
            show_strip(ui, rect, state, view);
        });
    });
    for clipped in &output.shapes {
        if let egui::Shape::Text(text) = &clipped.shape
            && text.galley.text().starts_with(문구)
        {
            return egui::pos2(
                text.pos.x + text.galley.size().x / 2.0,
                text.pos.y + text.galley.size().y / 2.0,
            );
        }
    }
    panic!("`{문구}` 탭을 찾지 못했다");
}

/// 스트립의 그 자리를 누른다 — 자리 잡기·누름·뗌 세 프레임
pub(super) fn click_strip(state: &mut DockState, view: &DockView<'_>, at: egui::Pos2) {
    let ctx = egui::Context::default();
    let mut time = 0.0;
    let frames = [
        vec![egui::Event::PointerMoved(at)],
        vec![egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }],
        vec![egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    ];
    for events in [Vec::new()].into_iter().chain(frames) {
        time += 0.1;
        let input = egui::RawInput {
            time: Some(time),
            events,
            ..Default::default()
        };
        let _ = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let rect =
                    egui::Rect::from_min_size(ui.max_rect().min, egui::vec2(900.0, STRIP_HEIGHT));
                show_strip(ui, rect, state, view);
            });
        });
    }
}

/// 스트립을 한 프레임 그리고 글자를 모은다
pub(super) fn draw_strip(
    ctx: &egui::Context,
    state: &mut DockState,
    view: &DockView<'_>,
) -> Vec<String> {
    let mut texts = Vec::new();
    let output = ctx.run_ui(Default::default(), |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            let rect =
                egui::Rect::from_min_size(ui.max_rect().min, egui::vec2(900.0, STRIP_HEIGHT));
            show_strip(ui, rect, state, view);
        });
    });
    for clipped in &output.shapes {
        if let egui::Shape::Text(text) = &clipped.shape {
            texts.push(text.galley.text().to_owned());
        }
    }
    texts
}
