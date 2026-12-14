use super::*;
use eframe::egui;

/// 시험용 하단 자리 — 왼쪽 위를 원점에 두고 폭만 바꾼다
pub(super) fn 자리(width: f32) -> egui::Rect {
    egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(width, FOOTER_HEIGHT))
}

/// 고정 크기 대화의 본문이 버튼 줄에 닿지 않는지 — 새 팝업이 여백을 빠뜨려도 셸이 지킨다.
///
/// 2026-08-19 화면 확인에서 라이선스 대화의 목록 웰 테두리가 버튼 줄 구분선과 겹쳐
/// 한 줄처럼 보였다. 각 대화가 각자 빼던 것을 셸로 올렸으므로 그 계약을 여기서 못 박는다
#[test]
pub(super) fn 고정_크기_대화의_본문은_버튼_줄과_떨어진다() {
    let ctx = egui::Context::default();
    let 프레임 = egui::vec2(480.0, 560.0);
    let mut 받은_자리 = egui::Rect::ZERO;
    let _ = ctx.run_ui(Default::default(), |ctx| {
        show_fixed(
            ctx,
            egui::Id::new("여백 시험"),
            프레임,
            &[ButtonSpec::plain("닫기")],
            |_ui, rect| 받은_자리 = rect,
        );
    });
    // 프레임 = 본문 + 여백 + 버튼 줄
    assert!(
        (프레임.y - 받은_자리.height() - BODY_GAP_BOTTOM - FOOTER_HEIGHT).abs() < 0.5,
        "본문 높이 {}px + 여백 {BODY_GAP_BOTTOM}px + 버튼 {FOOTER_HEIGHT}px이 프레임 {}px과 맞지 않는다",
        받은_자리.height(),
        프레임.y
    );
}

#[test]
pub(super) fn 버튼_둘이면_반씩_나눠_갖는다() {
    // 워크스페이스 삭제·이름 입력 등 — 본문 360이면 프레임은 396이다
    let slots = footer_slots(자리(396.0), 2);
    assert_eq!(slots.len(), 2);
    assert_eq!(slots[0].width(), 198.0);
    assert_eq!(slots[1].width(), 198.0);
    assert_eq!(slots[0].right(), slots[1].left(), "칸 사이가 벌어졌다");
    assert_eq!(
        slots[1].right(),
        396.0,
        "마지막 칸이 오른쪽 끝에 닿지 않는다"
    );
}

#[test]
pub(super) fn 버튼_셋이면_삼등분한다() {
    // 같은 이름 확인 — 본문 420이면 프레임은 456이고 칸은 152다
    let slots = footer_slots(자리(456.0), 3);
    assert_eq!(slots.len(), 3);
    for slot in &slots {
        assert_eq!(slot.width(), 152.0);
    }
    assert_eq!(slots[2].right(), 456.0);
}

#[test]
pub(super) fn 나눠떨어지지_않아도_틈_없이_끝까지_채운다() {
    // 100을 셋으로 나누면 딱 떨어지지 않는다. 칸을 모두 같은 폭으로 잡으면 오른쪽 끝에
    // 틈이 남고, 경계를 서로 다른 식으로 세면 칸 사이에 머리카락만 한 금이 생긴다
    let slots = footer_slots(자리(100.0), 3);
    assert_eq!(slots[0].left(), 0.0);
    assert_eq!(
        slots[0].right(),
        slots[1].left(),
        "첫 칸과 둘째 칸 사이가 벌어졌다"
    );
    assert_eq!(
        slots[1].right(),
        slots[2].left(),
        "둘째 칸과 셋째 칸 사이가 벌어졌다"
    );
    assert_eq!(
        slots[2].right(),
        100.0,
        "마지막 칸이 오른쪽 끝에 닿지 않는다"
    );
}

#[test]
pub(super) fn 버튼이_없으면_칸도_없다() {
    assert!(footer_slots(자리(396.0), 0).is_empty());
}

#[test]
pub(super) fn 버튼_하나면_아래_두_모서리를_다_갖는다() {
    let corners = slot_corners(0, 1, CORNER_RADIUS);
    assert_eq!(corners.sw, CORNER_RADIUS);
    assert_eq!(corners.se, CORNER_RADIUS);
    assert_eq!(corners.nw, 0);
    assert_eq!(corners.ne, 0);
}

#[test]
pub(super) fn 가운데_칸은_어느_모서리도_둥글지_않다() {
    // 양 끝 칸만 프레임 테두리에 닿는다
    assert_eq!(slot_corners(0, 3, CORNER_RADIUS).sw, CORNER_RADIUS);
    assert_eq!(slot_corners(0, 3, CORNER_RADIUS).se, 0);
    assert_eq!(slot_corners(1, 3, CORNER_RADIUS), egui::CornerRadius::ZERO);
    assert_eq!(slot_corners(2, 3, CORNER_RADIUS).se, CORNER_RADIUS);
    assert_eq!(slot_corners(2, 3, CORNER_RADIUS).sw, 0);
}

#[test]
pub(super) fn 버튼_한_개면_가로선만_긋는다() {
    // `settings_dialog`의 `바닥_줄_위에_구분선을_긋는다`에서 옮겨 왔다 — 그 대화의 바닥은
    // 이제 이 모듈이 그린다. 세로 구분선은 칸이 둘 이상일 때만 생긴다
    let ctx = egui::Context::default();
    let output = ctx.run_ui(Default::default(), |ui| {
        footer(ui, 자리(480.0), &[ButtonSpec::plain("닫기")]);
    });
    let 선 = 선_개수(&output);
    assert_eq!(선, 1, "본문과 가르는 가로선이 없다");
}

#[test]
pub(super) fn 버튼_셋이면_세로선_둘을_더_긋는다() {
    let ctx = egui::Context::default();
    let output = ctx.run_ui(Default::default(), |ui| {
        footer(
            ui,
            자리(456.0),
            &[
                ButtonSpec::strong("덮어쓰기"),
                ButtonSpec::plain("건너뛰기"),
                ButtonSpec::plain("취소"),
            ],
        );
    });
    assert_eq!(선_개수(&output), 3, "가로선 하나에 세로선 둘이어야 한다");
}

pub(super) fn 선_개수(output: &egui::FullOutput) -> usize {
    output
        .shapes
        .iter()
        .filter(|clipped| matches!(clipped.shape, egui::Shape::LineSegment { .. }))
        .count()
}
