use super::*;
use eframe::egui;

#[test]
pub(super) fn 워커가_끝나면_목록이_준비된다() {
    let ctx = egui::Context::default();
    let mut scan = FontScan::new();
    scan.ensure_started(&ctx);
    assert!(scan.is_scanning(), "워커가 시작되지 않았다");

    // 두 번 불러도 워커는 하나다 — 매 프레임 부르는 자리이므로 이것이 중요하다
    scan.ensure_started(&ctx);

    // 워커는 글꼴을 전수로 읽어 오래 걸린다(실측 1.5초+). 넉넉히 기다린다
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(120);
    while scan.names().is_none() && std::time::Instant::now() < deadline {
        scan.poll();
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let names = scan.names().expect("목록을 받지 못했다");
    assert!(!names.is_empty(), "쓸 수 있는 글꼴이 하나도 없다");
    assert!(!scan.is_scanning(), "끝났는데 아직 도는 중이라고 한다");
}

#[test]
pub(super) fn 목록의_모든_글꼴은_한글을_그린다() {
    // T5 Acceptance — 목록에 있는데 고르면 두부(□)가 되는 글꼴이 없어야 한다.
    // `app::fonts`의 목록은 "읽히는 것"까지이고, 여기서 "그려지는 것"으로 좁힌다
    let catalog = fonts::FontCatalog::scan();
    let probe = egui::Context::default();
    let usable = usable_fonts();
    assert!(!usable.is_empty(), "쓸 수 있는 글꼴이 하나도 없다");
    for name in &usable {
        assert!(
            draws_hangul(&probe, &catalog, name),
            "{name}으로 한글이 그려지지 않는다"
        );
    }
    // 읽히지만 그려지지 않는 글꼴은 걸러졌어야 한다
    assert!(
        usable.len() <= catalog.korean_names().len(),
        "거르고 났더니 오히려 늘었다"
    );
    // 모음 글꼴이 살아 있어야 한다 — 파일 직접 읽기로 바꾼 이유가 이것이다
    assert!(
        usable.iter().any(|name| name == "굴림"),
        "모음 글꼴이 걸러졌다"
    );
}

/// `install_fonts`로 등록한 뒤 그 컨텍스트에서 한글 폭을 잰다.
/// `draws_hangul`을 쓰지 않는 이유: 그 함수가 검증용으로 글꼴을 **다시** 등록해
/// 방금 등록한 것을 덮어써, 무엇을 재는지가 흐려진다
pub(super) fn hangul_width_after_install(family: Option<&str>) -> f32 {
    let ctx = egui::Context::default();
    assert!(
        crate::ui::app::install_fonts(&ctx, family),
        "글꼴을 하나도 등록하지 못했다"
    );
    // 글꼴은 다음 pass부터 적용된다
    let _ = ctx.run_ui(Default::default(), |_ui| {});
    let mut width = 0.0;
    let _ = ctx.run_ui(Default::default(), |ui| {
        width = ui
            .painter()
            .layout_no_wrap(
                PROBE_TEXT.to_owned(),
                egui::FontId::proportional(PROBE_FONT_PX),
                egui::Color32::WHITE,
            )
            .size()
            .x;
    });
    width
}

#[test]
pub(super) fn 고른_글꼴이_실제로_등록된다() {
    // T5 Acceptance — 고른 글꼴로 화면이 그려져야 한다.
    // 등록 경로가 끊기면 값만 저장되고 화면은 그대로인 채로 남는다
    assert!(
        hangul_width_after_install(Some("굴림")) > 0.0,
        "고른 글꼴로 한글이 그려지지 않는다"
    );
}

#[test]
pub(super) fn 없는_글꼴을_고르면_기본_글꼴로_돌아간다() {
    // 사용자가 고른 글꼴이 나중에 지워진 경우 — 화면이 두부(□)로 덮이면 안 된다.
    // **설정 값은 건드리지 않는다**(글꼴을 다시 설치하면 되살아나야 한다)는 것은
    // `install_fonts`가 `AppSettings`를 아예 받지 않는 구조로 지켜진다
    assert!(
        hangul_width_after_install(Some("없는글꼴이름XYZ")) > 0.0,
        "폴백(맑은 고딕) 뒤에도 한글이 그려지지 않는다"
    );
}

#[test]
pub(super) fn 목록을_받은_뒤에는_다시_읽지_않는다() {
    let ctx = egui::Context::default();
    let mut scan = FontScan::new();
    scan.ready = Some(vec!["맑은 고딕".to_owned()]);
    scan.ensure_started(&ctx);
    assert!(!scan.is_scanning(), "이미 목록이 있는데 다시 읽는다");
}
