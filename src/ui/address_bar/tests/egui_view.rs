use super::*;
use eframe::egui;

/// 주소 스트립을 한 프레임 그리고 결과를 돌려준다 — 같은 `Context`를 이어 쓴다
pub(super) fn frame(
    ctx: &egui::Context,
    bar: &mut AddressBar,
    events: Vec<egui::Event>,
) -> AddressBarOutcome {
    let mut out = None;
    let input = egui::RawInput {
        events,
        ..Default::default()
    };
    let _ = ctx.run_ui(input, |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            out = Some(bar.show(
                ui,
                AddressTarget::Local(Path::new(r"C:\")),
                false,
                false,
                "abc",
            ));
        });
    });
    out.expect("스트립을 그리지 않았다")
}

pub(super) fn enter() -> egui::Event {
    egui::Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

#[test]
pub(super) fn 필터란에서_enter를_누르면_검색_요청을_올린다() {
    // FR-70 — 하위 폴더 검색은 필터란의 Enter 로 시작한다
    let ctx = egui::Context::default();
    let mut bar = AddressBar::new();
    let _ = frame(&ctx, &mut bar, Vec::new());
    let id = bar.filter_id.expect("필터란 id가 없다");
    ctx.memory_mut(|memory| memory.request_focus(id));
    let idle = frame(&ctx, &mut bar, Vec::new());
    assert!(!idle.filter_submitted, "Enter 없이 검색 요청이 올라갔다");
    let pressed = frame(&ctx, &mut bar, vec![enter()]);
    assert!(
        pressed.filter_submitted,
        "필터란 Enter 가 검색 요청으로 올라가지 않았다"
    );
}
