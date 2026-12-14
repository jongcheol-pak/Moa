use super::*;
use eframe::egui;

pub(super) fn key(key: egui::Key) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

/// 한 프레임 — 이벤트를 넣어 그리고, 그린 글자들과 고른 대상을 돌려준다
pub(super) fn frame(
    ctx: &egui::Context,
    palette: &mut QuickOpen,
    events: Vec<egui::Event>,
) -> (Vec<String>, Option<Target>) {
    let mut chosen = None;
    let input = egui::RawInput {
        events,
        ..Default::default()
    };
    let output = ctx.run_ui(input, |ctx| {
        chosen = palette.show(ctx);
    });
    let texts = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::epaint::Shape::Text(text) => Some(text.galley.text().to_owned()),
            _ => None,
        })
        .collect();
    (texts, chosen)
}

#[test]
pub(super) fn 닫혀_있으면_아무것도_그리지_않는다() {
    let ctx = egui::Context::default();
    let mut palette = QuickOpen::new();
    let output = ctx.run_ui(Default::default(), |ctx| {
        palette.show(ctx);
    });
    let shapes = output
        .shapes
        .iter()
        .filter(|shape| !matches!(shape.shape, egui::epaint::Shape::Noop))
        .count();
    assert_eq!(shapes, 0);
}

#[test]
pub(super) fn 열면_후보를_그린다() {
    // 떠 있는 영역은 첫 프레임에 자리만 잡는다 — 두 프레임을 돌린다
    let ctx = egui::Context::default();
    let mut palette = QuickOpen::new();
    palette.open(candidates());
    frame(&ctx, &mut palette, Vec::new());
    let (texts, _) = frame(&ctx, &mut palette, Vec::new());
    for label in ["첫째", "둘째", "기본"] {
        assert!(
            texts.iter().any(|t| t == label),
            "{label} 줄이 없다: {texts:?}"
        );
    }
}

#[test]
pub(super) fn 아래_화살표와_enter_로_둘째_후보를_고른다() {
    let ctx = egui::Context::default();
    let mut palette = QuickOpen::new();
    palette.open(candidates());
    frame(&ctx, &mut palette, Vec::new());
    frame(&ctx, &mut palette, vec![key(egui::Key::ArrowDown)]);
    let (_, chosen) = frame(&ctx, &mut palette, vec![key(egui::Key::Enter)]);
    assert_eq!(chosen, Some(Target::Path(PathBuf::from(r"C:\둘째"))));
    assert!(!palette.is_open(), "고른 뒤에도 열려 있다");
}

#[test]
pub(super) fn 질의를_치면_걸리는_줄만_남고_enter_가_그것을_고른다() {
    let ctx = egui::Context::default();
    let mut palette = QuickOpen::new();
    palette.open(candidates());
    frame(&ctx, &mut palette, Vec::new());
    frame(
        &ctx,
        &mut palette,
        vec![egui::Event::Text("기본".to_owned())],
    );
    let (_, chosen) = frame(&ctx, &mut palette, vec![key(egui::Key::Enter)]);
    assert_eq!(chosen, Some(Target::Workspace(WorkspaceId(1))));
}

#[test]
pub(super) fn esc_는_고르지_않고_닫는다() {
    let ctx = egui::Context::default();
    let mut palette = QuickOpen::new();
    palette.open(candidates());
    frame(&ctx, &mut palette, Vec::new());
    let (_, chosen) = frame(&ctx, &mut palette, vec![key(egui::Key::Escape)]);
    assert_eq!(chosen, None);
    assert!(!palette.is_open());
}
