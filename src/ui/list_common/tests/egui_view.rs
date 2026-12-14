use super::*;
use eframe::egui;

#[test]
pub(super) fn 숨김_항목만_흐려진다() {
    // 숨김이 아닌 항목의 색은 손대지 않는다 — 목록 전체가 흐려지면 표시가 뜻을 잃는다
    assert_eq!(dim_if_hidden(theme::TEXT, false), theme::TEXT);
    let dimmed = dim_if_hidden(theme::TEXT, true);
    assert!(
        dimmed.a() < theme::TEXT.a(),
        "숨김 항목인데 불투명도가 그대로다"
    );
    // 아이콘 tint도 같은 규칙을 쓴다 (한쪽만 흐리면 항목이 반쯤 지워진 것처럼 보인다)
    assert_eq!(
        dim_if_hidden(egui::Color32::WHITE, true).a(),
        dimmed.a(),
        "글자와 아이콘의 흐림 정도가 다르다"
    );
}

/// 갤리에 실제로 구워진 색 — `Painter::galley`에 넘기는 색은 이 값이 `PLACEHOLDER`일 때만 쓰인다
pub(super) fn baked_color(galley: &egui::Galley) -> egui::Color32 {
    galley.job.sections[0].format.color
}

#[test]
pub(super) fn 색을_지정한_갤리는_그_색을_구워_넣는다() {
    // T20 리뷰 — 기본색으로 만든 갤리를 그리면서 다른 색을 넘겨도 아무 일도 일어나지 않는다.
    // 로그 본문·큐 표의 색이 실제로는 전부 기본색으로 나오던 결함이 여기서 비롯됐다
    let ctx = egui::Context::default();
    let mut plain = None;
    let mut colored = None;
    let _ = ctx.run_ui(Default::default(), |ui| {
        let painter = ui.painter();
        plain = Some(elided_galley_colored(
            painter,
            "본문".to_owned(),
            egui::FontId::proportional(13.0),
            100.0,
            theme::TEXT,
        ));
        colored = Some(elided_galley_colored(
            painter,
            "본문".to_owned(),
            egui::FontId::proportional(13.0),
            100.0,
            theme::TEXT_LOG,
        ));
    });
    assert_eq!(baked_color(&plain.expect("기본")), theme::TEXT);
    assert_eq!(baked_color(&colored.expect("지정")), theme::TEXT_LOG);
}

/// 앱과 같은 글꼴을 설치한 뒤 배치한다 — 이 crate는 egui 기본 글꼴 기능을 끄고
/// 맑은 고딕을 직접 등록하므로, 글꼴 없이 배치하면 모든 글자 폭이 0이 되어
/// 폭 기준 검증이 무의미해진다
pub(super) fn layout(text: &str, width: f32, rows: usize) -> (usize, bool) {
    let ctx = egui::Context::default();
    let has_font = crate::ui::app::install_fonts(&ctx, None);
    let mut result = (0, false);
    let _ = ctx.run_ui(Default::default(), |ui| {
        let font = egui::TextStyle::Body.resolve(ui.style());
        let galley = elided_galley_rows(
            ui.painter(),
            text.to_owned(),
            font,
            width,
            rows,
            theme::TEXT,
        );
        result = (galley.rows.len(), galley.elided);
    });
    assert!(has_font, "맑은 고딕을 읽지 못해 폭 기준 검증을 할 수 없다");
    result
}

#[test]
pub(super) fn 한_줄_배치는_폭을_넘으면_줄인다() {
    let long = "NTUSER.DAT{71e7eeb8-8e0f-11f0-80fa-000d3aa7ca88}.TM.blf";
    let (rows, elided) = layout(long, 100.0, 1);
    assert_eq!(rows, 1);
    assert!(elided);
}

#[test]
pub(super) fn 격자_이름은_두_줄까지_쓴다() {
    // 한 줄로 자르면 격자에서 이름이 지나치게 짧아진다 — 탐색기도 두 줄을 쓴다
    let long = "아주긴한글파일이름입니다그리고더깁니다.txt";
    let (one, _) = layout(long, 100.0, 1);
    let (two, _) = layout(long, 100.0, 2);
    assert_eq!(one, 1);
    assert_eq!(two, 2, "두 줄을 허용했는데 한 줄로 잘렸다");
}

#[test]
pub(super) fn 두_줄에_들어가면_줄이지_않는다() {
    let (rows, elided) = layout("짧은이름.txt", 300.0, 2);
    assert_eq!(rows, 1);
    assert!(!elided);
}

#[test]
pub(super) fn 아주_좁은_폭에서도_패닉하지_않는다() {
    for width in [0.0, 1.0, 3.0, -10.0] {
        for rows in [1, 2] {
            let (drawn, _) = layout("아주긴한글파일이름.txt", width, rows);
            assert!(drawn <= rows, "폭 {width}·{rows}줄: 허용 줄 수를 넘겼다");
        }
    }
}
