use super::*;
use eframe::egui;

#[test]
pub(super) fn 토글을_누르면_바뀜을_알린다() {
    // Acceptance ① — 배선(`Sense::click()` → `.clicked()`)이 실제로 이어졌는지는
    // 눈으로는 확인되지 않는다. 포인터 이벤트를 직접 넣어 반환값을 본다
    fn press(pos: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }
    fn frame(ctx: &egui::Context, time: f64, events: Vec<egui::Event>) -> bool {
        let input = egui::RawInput {
            time: Some(time),
            events,
            ..Default::default()
        };
        let mut toggled = false;
        let _ = ctx.run_ui(input, |ui| {
            toggled = toggle_row(ui, "닫기 시 트레이로", false);
        });
        toggled
    }

    let ctx = egui::Context::default();
    // 첫 프레임에 위젯이 자리를 잡아야 그다음 클릭이 그 자리에 닿는다
    assert!(
        !frame(&ctx, 0.0, Vec::new()),
        "그리기만 했는데 눌렸다고 한다"
    );
    let spot = egui::pos2(20.0, 20.0);
    assert!(
        !frame(&ctx, 0.05, vec![press(spot, true)]),
        "누르는 중에 이미 바뀜을 알렸다"
    );
    assert!(
        frame(&ctx, 0.10, vec![press(spot, false)]),
        "손을 뗐는데 바뀜을 알리지 않았다"
    );
}

#[test]
pub(super) fn 토글_줄은_폼_행_높이를_쓴다() {
    // 같은 대화 안에서 드롭다운·체크박스와 줄 높이가 어긋나면 항목이 들쭉날쭉해 보인다
    let ctx = egui::Context::default();
    let mut allocated = 0.0;
    let _ = ctx.run_ui(Default::default(), |ui| {
        // `cursor()` 차이는 항목 사이 간격(`item_spacing`)까지 포함하므로
        // 이 줄이 실제로 차지한 높이는 `min_rect`로 잰다
        toggle_row(ui, "윈도우 시작 시 실행", false);
        allocated = ui.min_rect().height();
    });
    assert_eq!(
        allocated, FORM_FIELD_HEIGHT,
        "토글 줄 높이가 폼 기준과 다르다"
    );
}

/// 가로 배치에서 필드가 차지한 크기를 잰다
pub(super) fn field_size(width: f32, enabled: bool) -> egui::Vec2 {
    let ctx = egui::Context::default();
    let mut size = egui::Vec2::ZERO;
    let mut value = "값".to_owned();
    let _ = ctx.run_ui(Default::default(), |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let before = ui.cursor().min.x;
                let response = text_field(
                    ui,
                    "테스트",
                    &mut value,
                    egui::vec2(width, FORM_FIELD_HEIGHT),
                    enabled,
                    false,
                );
                size = egui::vec2(ui.cursor().min.x - before, response.rect.height());
            });
        });
    });
    size
}

/// 스피너를 한 프레임 그리고 돌려준 값을 본다 (아무것도 누르지 않은 상태)
pub(super) fn spinner_once(value: u8, range: std::ops::RangeInclusive<u8>) -> u8 {
    let ctx = egui::Context::default();
    let mut out = value;
    let _ = ctx.run_ui(Default::default(), |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            out = spinner_field(ui, value, range.clone(), true);
        });
    });
    out
}

#[test]
pub(super) fn 스피너는_범위_밖의_값을_끌어당긴다() {
    // Acceptance ④ — 화살표를 계속 눌러도, 저장된 값이 이상해도 1~10 안에 머문다
    assert_eq!(spinner_once(5, 1..=10), 5);
    assert_eq!(spinner_once(0, 1..=10), 1);
    assert_eq!(spinner_once(200, 1..=10), 10);
}

#[test]
pub(super) fn 입력_필드는_지정한_폭과_28px_높이를_차지한다() {
    // Acceptance ② — 필드 높이가 디자인 값이어야 라벨 행이 원본과 같은 자리에 온다
    let size = field_size(240.0, true);
    assert_eq!(size.x, 240.0);
    assert!(
        size.y <= FORM_FIELD_HEIGHT,
        "편집기가 웰(28px) 밖으로 자랐다: {}",
        size.y
    );
    // 비활성 필드도 같은 자리를 차지한다 — 활성 여부로 행 높이가 흔들리지 않는다
    assert_eq!(field_size(240.0, false).x, 240.0);
}

#[test]
pub(super) fn 아이콘_판정은_아이콘_글꼴만_받아들인다() {
    assert!(is_icon_font(egui_phosphor::regular::CHECK));
    assert!(is_icon_font(egui_phosphor::regular::CARET_DOWN));
    // 원본 디자인의 기호들 — 이 앱 글꼴에 없어 두부가 된다
    for glyph in ["\u{23F8}", "\u{2715}", "\u{29C9}", "\u{25B2}", "\u{2713}"] {
        assert!(!is_icon_font(glyph), "{glyph:?}를 아이콘으로 보았다");
    }
    // 글자 여럿·빈 문자열은 아이콘이 아니다
    assert!(!is_icon_font(""));
    assert!(!is_icon_font("가나"));
}

#[test]
pub(super) fn 화면_코드에_원본_아이콘_기호가_남아_있지_않다() {
    // **규약: 아이콘은 `egui_phosphor`에서만 가져온다** (2026-08-05 사용자 결정).
    // 원본 HTML의 기호를 그대로 쓰면 이 앱의 글꼴(맑은 고딕+phosphor)에 없어 두부가 된다.
    // 소스를 훑어 그 기호가 **문자열 리터럴로** 다시 들어오는 것을 막는다
    const 금지: [(char, &str); 11] = [
        ('\u{23F8}', "일시정지"),
        ('\u{2715}', "닫기"),
        ('\u{29C9}', "복사"),
        ('\u{25B2}', "위 캐럿"),
        ('\u{25BC}', "아래 캐럿"),
        ('\u{2713}', "체크"),
        ('\u{27F3}', "새로 고침"),
        ('\u{23F5}', "메뉴 화살표"),
        ('\u{25BE}', "작은 아래 캐럿"),
        ('\u{25B4}', "작은 위 캐럿"),
        ('\u{2022}', "글머리 점"),
    ];
    let ui_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui");
    let mut 소스 = Vec::new();
    ui_sources(&ui_dir, &mut 소스);
    let mut 발견 = Vec::new();
    for path in 소스 {
        let text = std::fs::read_to_string(&path).expect("소스 읽기");
        for (line_no, line) in text.lines().enumerate() {
            // 주석은 설명하려고 그 기호를 적을 수 있다 — 코드 부분만 본다
            let code = line.split("//").next().unwrap_or("");
            for (glyph, 이름) in 금지 {
                if code.contains(&format!("\"{glyph}\"")) {
                    발견.push(format!(
                        "{}:{} {이름}({glyph})",
                        path.file_name().unwrap_or_default().to_string_lossy(),
                        line_no + 1
                    ));
                }
            }
        }
    }
    assert!(
        발견.is_empty(),
        "아이콘은 `egui_phosphor`에서 가져와야 한다 — 원본 기호가 남았다: {발견:?}"
    );
}

#[test]
pub(super) fn 메뉴_줄은_자기_높이를_알린다() {
    // **하위 메뉴를 고른 줄 옆에 띄우는 규칙(2026-08-26)이 이 값에 걸려 있다** —
    // 종전에는 부모 메뉴 맨 위에 붙어 어느 줄을 펼쳤든 같은 자리에 떴다
    let ctx = egui::Context::default();
    let mut 위 = None;
    let mut 아래 = None;
    let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
        위 = Some(menu_row_rich(ui, MenuRowIcon::None, "첫째", "", true, true));
        아래 = Some(menu_row_rich(ui, MenuRowIcon::None, "둘째", "", true, true));
    });
    let 위 = 위.expect("첫 줄");
    let 아래 = 아래.expect("둘째 줄");
    assert!(
        아래.top > 위.top,
        "아래 줄이 더 큰 y를 가져야 한다 (위 {}, 아래 {})",
        위.top,
        아래.top
    );
    // 두 줄 사이가 적어도 한 줄 높이만큼 벌어져 있다 — 같은 값을 두 번 돌려주면
    // 하위 메뉴가 여전히 한 자리에 몰린다
    assert!(아래.top - 위.top >= theme::MENU_ITEM_HEIGHT);
}

#[test]
pub(super) fn 메뉴_줄은_마우스가_얹힌_것을_알린다() {
    // **하위 메뉴를 마우스로 펼치는 규칙(2026-08-26)이 이 값에 걸려 있다** — 그리는
    // 쪽은 이 함수가 주는 `hovered`만 보고 펼칠지 정한다.
    //
    // **두 프레임이 필요하다**: egui는 **직전 프레임에 등록된 위젯 사각형**으로
    // hit-test하므로, 포인터를 옮긴 그 프레임에는 아직 잡히지 않는다
    // (`ui::titlebar`의 배지 시험이 같은 이유로 프레임을 나눈다)
    let ctx = egui::Context::default();

    // 1프레임 — 줄을 그려 자리를 등록한다. 포인터가 없으니 얹힘이 아니다
    let mut 자리 = egui::Pos2::ZERO;
    let mut 첫판 = None;
    let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
        자리 = ui.cursor().min;
        첫판 = Some(menu_row_rich(ui, MenuRowIcon::None, "열기", "", true, true));
    });
    let 첫판 = 첫판.expect("첫 프레임이 줄을 그려야 한다");
    assert!(!첫판.hovered, "포인터가 없는데 얹혔다고 나왔다");
    assert!(!첫판.clicked);

    // 2프레임 — 그 줄 한가운데로 포인터를 옮긴다
    let 가운데 = 자리 + egui::vec2(20.0, theme::MENU_ITEM_HEIGHT / 2.0);
    let mut input = egui::RawInput::default();
    input.events.push(egui::Event::PointerMoved(가운데));
    let mut 둘째판 = None;
    let _ = ctx.run_ui(input, |ui| {
        둘째판 = Some(menu_row_rich(ui, MenuRowIcon::None, "열기", "", true, true));
    });
    let 둘째판 = 둘째판.expect("둘째 프레임이 줄을 그려야 한다");
    assert!(
        둘째판.hovered,
        "마우스를 올렸는데 얹힘이 잡히지 않았다 — 이 값이 거짓이면 하위 메뉴가 펼쳐지지 않는다"
    );
    assert!(!둘째판.clicked, "누르지 않았는데 눌렸다고 나왔다");
}
