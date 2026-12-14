use super::*;
use eframe::egui;

#[test]
pub(super) fn 종류별_색이_인벤토리와_같다() {
    // Acceptance ② (인벤토리 #49~#52, `:734-743`)
    assert_eq!(kind_colors(LogKind::Status), (theme::HEADER_TEXT, None));
    assert_eq!(kind_colors(LogKind::Command).0, COMMAND_COLOR);
    assert_eq!(
        COMMAND_COLOR,
        egui::Color32::from_rgb(0x6F, 0xA8, 0xFF),
        "명령 줄 색이 강조 파랑과 섞였다"
    );
    assert_ne!(COMMAND_COLOR, theme::ACCENT);
    assert_eq!(kind_colors(LogKind::Response), (theme::TEXT_MUTED, None));
    // 오류 줄만 배경이 깔린다
    assert_eq!(
        kind_colors(LogKind::Error),
        (theme::ERROR, Some(theme::ERROR_FILL))
    );
}

#[test]
pub(super) fn 종류_표기는_디자인_원문_그대로다() {
    // 인벤토리 #49~#52
    assert_eq!(LogKind::Status.label(), "상태:");
    assert_eq!(LogKind::Command.label(), "명령:");
    assert_eq!(LogKind::Response.label(), "응답:");
    assert_eq!(LogKind::Error.label(), "오류:");
}

/// 로그를 한 프레임 그리고 글자마다 (내용, x, 색)을 모은다.
///
/// **실제 렌더 경로로 잰다** — 유틸리티를 따로 부르면 화면이 그것을 더 이상 쓰지 않게 된
/// 뒤에도 시험이 통과한다(2026-08-18 리뷰가 그 상태를 잡았다)
pub(super) fn draw_log(log: &LogBuffer) -> Vec<(String, f32, egui::Color32)> {
    let ctx = egui::Context::default();
    let output = ctx.run_ui(Default::default(), |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(600.0, 200.0));
            show_log(ui, rect, log, &mut MenuState::default());
        });
    });
    let mut drawn = Vec::new();
    for clipped in &output.shapes {
        if let egui::Shape::Text(text) = &clipped.shape {
            let color = text
                .galley
                .job
                .sections
                .first()
                .map(|section| section.format.color)
                .unwrap_or(text.fallback_color);
            drawn.push((text.galley.text().to_owned(), text.pos.x, color));
        }
    }
    drawn
}

/// 그려진 것 중 그 조각을 담은 첫 글자
pub(super) fn 찾는다(
    drawn: &[(String, f32, egui::Color32)],
    조각: &str,
) -> (f32, egui::Color32) {
    drawn
        .iter()
        .find(|(text, _, _)| text.contains(조각))
        .map(|(_, x, color)| (*x, *color))
        .unwrap_or_else(|| panic!("`{조각}`이 그려지지 않았다: {drawn:?}"))
}

#[test]
pub(super) fn 본문_색은_종류와_무관하게_하나다() {
    // spec 리뷰 M1 — 원본은 본문 span에 `#B4B4B4` 고정색을 준다(`:313`).
    // 종류별 색은 **앞의 종류 열에만** 붙는다. 오류 줄 본문까지 빨갛게 칠하면 원본과 다르다
    let mut log = LogBuffer::new();
    log.push(LogKind::Status, "상태 본문");
    log.push(LogKind::Error, "오류 본문");
    let drawn = draw_log(&log);

    assert_eq!(찾는다(&drawn, "상태 본문").1, theme::TEXT_LOG);
    assert_eq!(찾는다(&drawn, "오류 본문").1, theme::TEXT_LOG);
    // 종류 열은 여전히 종류별로 갈린다
    assert_eq!(찾는다(&drawn, "상태:").1, kind_colors(LogKind::Status).0);
    assert_eq!(찾는다(&drawn, "오류:").1, kind_colors(LogKind::Error).0);
    assert_ne!(
        kind_colors(LogKind::Error).0,
        kind_colors(LogKind::Status).0
    );
}

#[test]
pub(super) fn 로그_줄은_고를_수_있는_라벨이고_열_x가_원본과_같다() {
    // 2026-08-18 사용자 요청 — `painter`로 그리면 위젯이 아니라 끌어서 고를 수 없다.
    // 라벨로 바꾸면서 열 x가 밀리지 않았는지 함께 본다(시각 10 · 종류 82 · 본문 136).
    // 커서 배치(`add_sized`·`allocate_ui_with_layout`)는 이 값을 밀었다 — 그 실측이
    // `show_line`의 주석에 있다
    let mut log = LogBuffer::new();
    log.push(LogKind::Response, "226 Transfer complete");
    let drawn = draw_log(&log);

    assert_eq!(찾는다(&drawn, "응답:").0, PAD_X + TIME_WIDTH + COLUMN_GAP);
    assert_eq!(
        찾는다(&drawn, "226").0,
        PAD_X + TIME_WIDTH + COLUMN_GAP + KIND_WIDTH + COLUMN_GAP
    );
    // 시각은 `HH:MM:SS`라 내용을 단정하지 않고 자리만 본다
    assert!(
        drawn.iter().any(|(_, x, _)| (*x - PAD_X).abs() < 0.01),
        "시각 열이 왼쪽 여백 자리에 없다: {drawn:?}"
    );

    // 끌어서 고르는 것은 egui의 라벨 선택이 맡는다. **두 스위치의 처지가 갈린다.**
    //
    // `selectable_labels`는 `Label::ui`가 보는데 이 화면은 우클릭 때 응답을 가리려고
    // 그 함수를 거치지 않으므로 더 이상 이 경로에 영향이 없다 — 대신 직접 호출이 실제로
    // 있는지를 본다(끌어 고르기가 되는지는 아래 선택 유지 시험이 잰다).
    //
    // 반면 `multi_widget_text_select`는 **`label_text_selection` 자신이** 본다
    // (egui `label_text_selection.rs:353`·`:596`·`:601`) — 꺼지면 시각·종류·본문 세 칸에
    // 걸친 선택이 한 칸으로 좁혀지므로 그 단정은 그대로 남긴다
    let source = 생산_코드();
    assert_eq!(
        source
            .matches("LabelSelectionState::label_text_selection(")
            .count(),
        1,
        "라벨 선택을 직접 부르지 않으면 끌어 고를 수 없다"
    );
    assert!(
        egui::Context::default()
            .style_of(egui::Theme::Dark)
            .interaction
            .multi_widget_text_select,
        "여러 칸에 걸친 선택이 꺼져 있다 — 한 줄을 통째로 고를 수 없게 된다"
    );
}

/// 로그를 한 프레임 그린다 — 시험이 입력을 먹이고 출력을 받는 유일한 길
pub(super) fn 한_프레임(
    ctx: &egui::Context,
    log: &LogBuffer,
    state: &mut MenuState,
    time: f64,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    let input = egui::RawInput {
        time: Some(time),
        events,
        screen_rect: Some(화면()),
        ..Default::default()
    };
    ctx.run_ui(input, |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(600.0, 200.0));
            show_log(ui, rect, log, state);
        });
    })
}

/// 그 문구로 그려진 글자의 한가운데 — 메뉴 항목을 누를 자리다
pub(super) fn 글자_자리(output: &egui::FullOutput, 문구: &str) -> Option<egui::Pos2> {
    for clipped in &output.shapes {
        if let egui::Shape::Text(text) = &clipped.shape
            && text.galley.text() == 문구
        {
            return Some(egui::pos2(
                text.pos.x + text.galley.size().x / 2.0,
                text.pos.y + text.galley.size().y / 2.0,
            ));
        }
    }
    None
}

/// 시험 화면 — 로그 자리(600x200)보다 넉넉해야 그리기가 잘리지 않는다
pub(super) fn 화면() -> egui::Rect {
    egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 400.0))
}

pub(super) fn 눌렀다(at: egui::Pos2, button: egui::PointerButton, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos: at,
        button,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

/// 첫 줄 본문 글자가 **실제로 그려진 자리** — 자리 계산을 손으로 다시 하면
/// 스크롤·여백이 바뀔 때 조용히 어긋난다
pub(super) fn 본문_시작(log: &LogBuffer, 조각: &str) -> egui::Pos2 {
    let ctx = egui::Context::default();
    let mut state = MenuState::default();
    let output = 한_프레임(&ctx, log, &mut state, 0.1, Vec::new());
    for clipped in &output.shapes {
        if let egui::Shape::Text(text) = &clipped.shape
            && text.galley.text().contains(조각)
        {
            return egui::pos2(text.pos.x + 2.0, text.pos.y + text.galley.size().y / 2.0);
        }
    }
    panic!("`{조각}`이 그려지지 않았다");
}

pub(super) fn 두_줄() -> LogBuffer {
    let mut log = LogBuffer::new();
    log.push(LogKind::Response, "226 Transfer complete");
    log.push(LogKind::Error, "550 Permission denied");
    log
}

/// 그 자리를 왼쪽 버튼으로 눌러 **글자 커서를 놓는다** — 선택 상태가 살아난다.
///
/// **범위를 끌어 만들지는 않는다** — 이 시험 환경에서는 egui의 끌기 판정이 재현되지
/// 않는다(대장 `[2026-08-18]`의 같은 벽 · 이번 회차가 세 번째 관측). 범위가 비어 있으면
/// egui가 그 칸 전문을 복사하므로, 아래 시험들이 견주는 것은 **문구가 우클릭·메뉴 조작을
/// 건너서도 그대로인가**다 — 억제가 없으면 그 문구가 아예 나오지 않는다(선택이 버려진다)
pub(super) fn 커서를_놓는다(at: egui::Pos2) -> Vec<Vec<egui::Event>> {
    vec![
        vec![egui::Event::PointerMoved(at)],
        vec![눌렀다(at, egui::PointerButton::Primary, true)],
        vec![눌렀다(at, egui::PointerButton::Primary, false)],
    ]
}

#[test]
pub(super) fn 우클릭해도_고른_글자가_남는다() {
    // Acceptance ① — egui는 오른쪽 버튼 누름에도 선택을 건드린다.
    // 우클릭을 건넌 뒤에도 같은 문구가 복사되고 선택 상태가 살아 있어야 한다
    let log = 두_줄();
    let 본문 = 본문_시작(&log, "226");
    let ctx = egui::Context::default();
    let mut state = MenuState::default();
    let mut time = 0.0;

    let mut 고른것 = None;
    for events in 커서를_놓는다(본문)
        .into_iter()
        .chain([vec![egui::Event::Copy]])
    {
        time += 0.1;
        고른것 = 복사된것(한_프레임(&ctx, &log, &mut state, time, events)).or(고른것);
    }
    let 고른것 = 고른것.expect("커서를 놓았는데 복사할 것이 없다");
    assert!(copy_enabled(&ctx), "시험 자체가 성립하지 않았다");

    // 우클릭 — 누름·뗌
    for events in [
        vec![눌렀다(본문, egui::PointerButton::Secondary, true)],
        vec![눌렀다(본문, egui::PointerButton::Secondary, false)],
    ] {
        time += 0.1;
        let _ = 한_프레임(&ctx, &log, &mut state, time, events);
    }
    assert!(copy_enabled(&ctx), "우클릭이 고른 것을 통째로 버렸다");

    time += 0.1;
    let 우클릭뒤 = 복사된것(한_프레임(
        &ctx,
        &log,
        &mut state,
        time,
        vec![egui::Event::Copy],
    ));
    assert_eq!(우클릭뒤, Some(고른것), "우클릭 뒤 복사되는 것이 달라졌다");
}

#[test]
pub(super) fn 메뉴의_복사가_고른_글자를_클립보드로_보낸다() {
    // Acceptance ② — **억제의 실질이 여기서 드러난다.** 메뉴 항목을 누르는 프레임에
    // 로그 라벨이 hover가 아니면 egui가 선택을 통째로 버려(`on_end_pass`), 다음 프레임의
    // 복사가 아무것도 내놓지 못한다. 억제가 그 프레임까지 hover를 유지한다
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let log = 두_줄();
    let 본문 = 본문_시작(&log, "226");
    let ctx = egui::Context::default();
    let mut state = MenuState::default();
    let mut time = 0.0;

    let mut 고른것 = None;
    for events in 커서를_놓는다(본문)
        .into_iter()
        .chain([vec![egui::Event::Copy]])
    {
        time += 0.1;
        고른것 = 복사된것(한_프레임(&ctx, &log, &mut state, time, events)).or(고른것);
    }
    let 고른것 = 고른것.expect("커서를 놓았는데 복사할 것이 없다");

    // 우클릭으로 메뉴를 띄우고 `복사` 항목의 자리를 잰다
    let mut 항목 = None;
    for events in [
        vec![눌렀다(본문, egui::PointerButton::Secondary, true)],
        vec![눌렀다(본문, egui::PointerButton::Secondary, false)],
        vec![],
    ] {
        time += 0.1;
        let output = 한_프레임(&ctx, &log, &mut state, time, events);
        항목 = 항목.or_else(|| 글자_자리(&output, crate::i18n::menu_copy()));
    }
    let at = 항목.expect("메뉴에 `복사`가 없다");

    // 그 자리를 누르고, 다음 프레임들에서 복사가 나가는지 본다
    let mut 복사본 = None;
    for events in [
        vec![egui::Event::PointerMoved(at)],
        vec![눌렀다(at, egui::PointerButton::Primary, true)],
        vec![눌렀다(at, egui::PointerButton::Primary, false)],
        vec![],
        vec![],
    ] {
        time += 0.1;
        복사본 = 복사된것(한_프레임(&ctx, &log, &mut state, time, events)).or(복사본);
    }
    assert_eq!(
        복사본,
        Some(고른것),
        "메뉴의 `복사`가 고른 글자를 클립보드로 보내지 않았다"
    );
}

pub(super) fn 복사된것(output: egui::FullOutput) -> Option<String> {
    output
        .platform_output
        .commands
        .into_iter()
        .find_map(|command| match command {
            egui::OutputCommand::CopyText(text) => Some(text),
            _ => None,
        })
}

#[test]
pub(super) fn 고른_것이_없으면_복사가_흐리다() {
    // Acceptance ③ — 무엇이 복사될지 알 수 없는 상태에서 클립보드를 덮지 않는다.
    // **재는 것은 그 판정 함수의 답**이다(그려진 버튼의 색은 egui 스타일이 정한다)
    let log = 두_줄();
    let 본문 = 본문_시작(&log, "226");
    let ctx = egui::Context::default();
    let mut state = MenuState::default();
    let _ = 한_프레임(&ctx, &log, &mut state, 0.1, Vec::new());
    assert!(
        !copy_enabled(&ctx),
        "아무것도 고르지 않았는데 `복사`가 눌린다"
    );

    let mut time = 0.1;
    for events in 커서를_놓는다(본문) {
        time += 0.1;
        let _ = 한_프레임(&ctx, &log, &mut state, time, events);
    }
    assert!(copy_enabled(&ctx), "골랐는데 `복사`가 흐리다");
}

#[test]
pub(super) fn 억제는_오른쪽_버튼과_메뉴가_떠_있는_동안_걸린다() {
    // Acceptance ①의 짝 — 억제 조건 자체를 못 박는다.
    // 메뉴가 떠 있는 동안까지 유지해야 **메뉴 항목을 누르는 프레임**을 덮는다
    let ctx = egui::Context::default();
    let 조용함 = MenuState::default();
    let 메뉴가_떴다 = MenuState {
        menu_open: true,
        ..MenuState::default()
    };
    // 아무 입력도 없는 프레임
    let _ = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(화면()),
            ..Default::default()
        },
        |_| {},
    );
    assert!(!suppress_pointer(&ctx, &조용함), "가만있는데 가렸다");
    assert!(
        suppress_pointer(&ctx, &메뉴가_떴다),
        "메뉴가 떠 있는데 가리지 않았다 — 항목을 누르는 프레임에 선택이 버려진다"
    );

    // 오른쪽 버튼을 누른 프레임
    let at = egui::pos2(50.0, 50.0);
    let _ = ctx.run_ui(
        egui::RawInput {
            time: Some(0.2),
            screen_rect: Some(화면()),
            events: vec![
                egui::Event::PointerMoved(at),
                눌렀다(at, egui::PointerButton::Secondary, true),
            ],
            ..Default::default()
        },
        |_| {},
    );
    assert!(
        suppress_pointer(&ctx, &조용함),
        "오른쪽 버튼이 눌렸는데 가리지 않았다"
    );
}

#[test]
pub(super) fn 가린_응답은_포인터를_못_보되_hover는_남는다() {
    // `doctor`가 손보는 세 플래그의 뜻을 못 박는다 — 앞의 둘이 선택을 접는 두 갈래를
    // 막고(`pointer_interaction`·`is_dragging`), `HOVERED`가 통째로 버리기를 막는다
    use egui::response::Flags;
    let ctx = egui::Context::default();
    let mut 원본 = None;
    let _ = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(화면()),
            ..Default::default()
        },
        |ui| {
            let (_, response) =
                ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::click_and_drag());
            let mut 세운것 = response;
            세운것.flags.insert(Flags::CONTAINS_POINTER);
            세운것.flags.insert(Flags::IS_POINTER_BUTTON_DOWN_ON);
            세운것.flags.remove(Flags::HOVERED);
            원본 = Some(세운것);
        },
    );
    let 원본 = 원본.expect("응답을 만들지 못했다");
    assert!(원본.contains_pointer() && 원본.is_pointer_button_down_on());

    let 가린것 = doctor(&원본);
    assert!(!가린것.contains_pointer(), "포인터가 여전히 보인다");
    assert!(
        !가린것.is_pointer_button_down_on(),
        "누른 대상으로 남아 끌기로 오인된다"
    );
    assert!(가린것.hovered(), "hover가 꺼지면 선택이 통째로 버려진다");
    assert_eq!(가린것.id, 원본.id, "다른 위젯으로 바뀌었다");
}

#[test]
pub(super) fn 본문이_한_프레임을_그린다() {
    // 자리 계산이 뒤집힌 사각형 없이 도는지 본다 — 빈 로그와 찬 로그 둘 다
    let mut log = LogBuffer::new();
    let ctx = egui::Context::default();
    for (index, kind) in [
        LogKind::Status,
        LogKind::Command,
        LogKind::Response,
        LogKind::Error,
    ]
    .into_iter()
    .enumerate()
    {
        log.push(
            kind,
            format!("{index}번째 줄 — 아주 긴 경로 /var/www/html/app.bundle.js"),
        );
    }
    for buffer in [LogBuffer::new(), log] {
        let _ = ctx.run_ui(Default::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let rect = egui::Rect::from_min_size(ui.max_rect().min, egui::vec2(900.0, 120.0));
                show_log(ui, rect, &buffer, &mut MenuState::default());
            });
        });
    }
}
