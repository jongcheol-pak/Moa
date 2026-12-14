use super::*;
use eframe::egui;

#[test]
pub(super) fn 닫혀_있으면_아무것도_쥐지_않는다() {
    let ctx = egui::Context::default();
    let mut pane = PreviewPane::new();
    pane.update(file("없는파일.txt", 1), &ctx);
    assert!(!pane.is_open());
    assert!(pane.worker.is_none(), "닫힌 창이 워커를 띄웠다");
    assert!(pane.current.is_none());
}

#[test]
pub(super) fn 닫으면_결과와_텍스처를_놓는다() {
    let ctx = egui::Context::default();
    let mut pane = PreviewPane::new();
    pane.toggle();
    pane.update(file("없는파일.txt", 1), &ctx);
    assert!(pane.worker.is_some(), "열어 고른 파일이 있는데 워커가 없다");
    pane.shown = Shown::Text("내용".to_owned());
    pane.toggle();
    assert!(pane.worker.is_none(), "닫았는데 워커가 남았다");
    assert!(pane.current.is_none());
    assert!(
        matches!(pane.shown, Shown::Nothing),
        "닫았는데 내용을 쥐고 있다"
    );
}

#[test]
pub(super) fn 같은_대상은_다시_요청하지_않는다() {
    let ctx = egui::Context::default();
    let mut pane = PreviewPane::new();
    pane.toggle();
    pane.update(file("같은파일.txt", 1), &ctx);
    // 결과가 온 것으로 친다 — 같은 대상이면 그것을 지키고 다시 읽는 중으로 돌아가지 않는다
    pane.shown = Shown::Text("내용".to_owned());
    pane.update(file("같은파일.txt", 1), &ctx);
    assert!(matches!(pane.shown, Shown::Text(_)));
}

#[test]
pub(super) fn 도장이_바뀌면_다시_요청한다() {
    let ctx = egui::Context::default();
    let mut pane = PreviewPane::new();
    pane.toggle();
    pane.update(file("바뀐파일.txt", 1), &ctx);
    pane.shown = Shown::Text("옛 내용".to_owned());
    pane.update(file("바뀐파일.txt", 2), &ctx);
    assert!(
        matches!(pane.shown, Shown::Loading),
        "내용이 바뀌었는데 옛 것을 보인다"
    );
}

#[test]
pub(super) fn 열면_사유_문구를_그린다() {
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let ctx = egui::Context::default();
    let mut pane = PreviewPane::new();
    pane.toggle();
    pane.update(PreviewTarget::Remote, &ctx);
    let output = ctx.run_ui(Default::default(), |ui| {
        egui::CentralPanel::default().show(ui, |ui| pane.show(ui));
    });
    let texts: Vec<String> = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::epaint::Shape::Text(text) => Some(text.galley.text().to_owned()),
            _ => None,
        })
        .collect();
    assert!(
        texts.iter().any(|t| t == "원격 파일은 미리보지 않습니다"),
        "{texts:?}"
    );
}
