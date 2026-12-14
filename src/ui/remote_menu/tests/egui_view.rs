use super::*;
use eframe::egui;

#[test]
pub(super) fn 메뉴가_한_프레임을_그린다() {
    // 선택 개수·연결 유무·대상 유무 조합이 모두 패닉 없이 도는지 본다
    let ctx = egui::Context::default();
    for selected in [0, 1, 3] {
        for connected in [false, true] {
            for targets in [TransferTargets::default(), 대상_있음()] {
                let _ = ctx.run_ui(Default::default(), |ui| {
                    egui::CentralPanel::default().show(ui, |ui| {
                        show_remote_menu(ui, selected, connected, targets);
                    });
                });
            }
        }
    }
}
