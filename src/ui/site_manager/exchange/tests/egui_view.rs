use super::*;
use eframe::egui;

#[test]
pub(super) fn 가져오기_대화가_한_프레임을_그린다() {
    // 이 모듈에 남은 대화 둘의 그리기 경로가 패닉 없이 도는지 본다 (FR-59).
    // 내보내기 쪽은 대화가 없어져 그릴 것이 없다
    let (mut manager, mut store) = manager_with_two_sites();
    let ctx = egui::Context::default();
    let document = site_export::build(&store).expect("내보내기").document;
    manager.exchange = Exchange::ImportAsk {
        document: Box::new(document.clone()),
        pass: String::new(),
        error: Some("맞지 않습니다".to_owned()),
    };
    let _ = ctx.run_ui(Default::default(), |ui| {
        manager.show(ui.ctx(), &mut store, &[]);
    });

    let plan = site_export::plan_import(&document, &store, "").expect("계획");
    manager.exchange = Exchange::ImportConflict {
        plan: Box::new(plan),
    };
    let _ = ctx.run_ui(Default::default(), |ui| {
        manager.show(ui.ctx(), &mut store, &[]);
    });
}
