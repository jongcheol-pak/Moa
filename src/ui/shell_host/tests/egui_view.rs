use super::*;
use eframe::egui;

#[test]
pub(super) fn 물리_픽셀을_배율로_나눠_논리_pt로_옮긴다() {
    // Acceptance ⓓ (FR-61) — 이 환산이 빠지면 배율 125%·150%에서 대상이 어긋난다
    assert_eq!(client_px_to_pt((200, 100), 1.0), egui::pos2(200.0, 100.0));
    assert_eq!(client_px_to_pt((250, 125), 1.25), egui::pos2(200.0, 100.0));
    assert_eq!(client_px_to_pt((300, 150), 1.5), egui::pos2(200.0, 100.0));
}

#[test]
pub(super) fn 배율이_0이면_1배로_본다() {
    // 그런 값은 오지 않지만 오면 0으로 나눠 좌표가 무한대가 된다
    assert_eq!(client_px_to_pt((200, 100), 0.0), egui::pos2(200.0, 100.0));
}
