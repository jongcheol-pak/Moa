use super::*;
use eframe::egui;

/// 본문이 높이를 정하는 대화 — 확인·입력 대화가 쓴다.
///
/// `body_width`는 **본문 폭**이다(종전 `ui.set_width`에 넘기던 값 그대로). 프레임은 그보다
/// 여백 두 번만큼 넓어지며, 하단 버튼은 그 프레임 전폭을 나눠 갖는다
pub fn show(
    ctx: &egui::Context,
    id: egui::Id,
    body_width: f32,
    buttons: &[ButtonSpec<'_>],
    body: impl FnOnce(&mut egui::Ui),
) -> Shell {
    let frame_width = body_width + f32::from(BODY_MARGIN) * 2.0;
    let mut clicked = None;
    let response = egui::Modal::new(id)
        .backdrop_color(egui::Color32::from_black_alpha(SCRIM_ALPHA))
        .frame(frame())
        .show(ctx, |ui| {
            ui.set_width(frame_width);
            // 여백은 셸이 입힌다 — 대화마다 다시 넣게 하면 어딘가는 빠뜨린다
            egui::Frame::new()
                .inner_margin(egui::Margin::same(BODY_MARGIN))
                .show(ui, |ui| {
                    ui.set_width(body_width);
                    body(ui);
                });
            // 버튼이 없으면 자리도 잡지 않는다 — 빈 44px이 본문 아래에 남지 않게
            if !buttons.is_empty() {
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(frame_width, FOOTER_HEIGHT),
                    egui::Sense::hover(),
                );
                clicked = footer(ui, rect, buttons);
            }
        });
    Shell {
        clicked,
        should_close: response.should_close(),
    }
}

/// 자기 크기를 스스로 잡는 대화 — 설정·사이트 관리자·라이선스가 쓴다.
///
/// `content`가 받는 사각형은 **하단 버튼 줄과 그 위 여백(`BODY_GAP_BOTTOM`)을 뺀 나머지**다.
/// 그 안에서 헤더·본문을 어떻게 나눌지는 대화가 정한다(좌우 여백은 각자 관리한다 —
/// 세 대화가 서로 다른 값을 쓴다). **아래 여백만 셸이 쥔다** — 그것을 대화에 맡기면
/// 새 팝업이 빠뜨려 본문이 버튼 줄에 붙는다
pub fn show_fixed(
    ctx: &egui::Context,
    id: egui::Id,
    frame_size: egui::Vec2,
    buttons: &[ButtonSpec<'_>],
    content: impl FnOnce(&mut egui::Ui, egui::Rect),
) -> Shell {
    let mut clicked = None;
    let response = egui::Modal::new(id)
        .backdrop_color(egui::Color32::from_black_alpha(SCRIM_ALPHA))
        .frame(frame())
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(frame_size, egui::Sense::hover());
            let footer_rect = egui::Rect::from_min_max(
                egui::pos2(rect.left(), rect.bottom() - FOOTER_HEIGHT),
                rect.max,
            );
            let content_rect = egui::Rect::from_min_max(
                rect.min,
                egui::pos2(rect.right(), footer_rect.top() - BODY_GAP_BOTTOM),
            );
            content(ui, content_rect);
            clicked = footer(ui, footer_rect, buttons);
        });
    Shell {
        clicked,
        should_close: response.should_close(),
    }
}

/// 여덟 대화가 함께 쓰는 프레임.
///
/// **안쪽 여백이 0이다** — 하단 버튼이 좌우 테두리에 닿아야 하기 때문이다. 본문 여백은
/// `show`가 안쪽에서 따로 입히고, `show_fixed`를 쓰는 대화는 자기 자리 계산에 포함한다
pub(super) fn frame() -> egui::Frame {
    egui::Frame::new()
        .fill(theme::SURFACE_BG)
        .stroke(egui::Stroke::new(1.0, theme::BORDER_CONTROL))
        .corner_radius(CORNER_RADIUS)
        .shadow(egui::epaint::Shadow {
            offset: [0, SHADOW_OFFSET_Y],
            blur: SHADOW_BLUR,
            spread: 0,
            color: egui::Color32::from_black_alpha(SHADOW_ALPHA),
        })
}

/// 하단을 버튼 수로 나눈 칸들.
///
/// **나머지 픽셀은 마지막 칸이 가져간다** — 폭이 버튼 수로 나눠떨어지지 않을 때 칸을 모두
/// 같은 폭으로 잡으면 오른쪽 끝에 틈이 남는다
pub fn footer_slots(rect: egui::Rect, count: usize) -> Vec<egui::Rect> {
    if count == 0 {
        return Vec::new();
    }
    let width = rect.width() / count as f32;
    (0..count)
        .map(|index| {
            let left = rect.left() + width * index as f32;
            // 오른쪽 끝도 **왼쪽과 같은 식**으로 센다 — `left + width`로 두면 부동소수
            // 누적이 달라져 다음 칸의 왼쪽과 머리카락만큼 어긋난다
            let right = if index + 1 == count {
                rect.right()
            } else {
                rect.left() + width * (index + 1) as f32
            };
            egui::Rect::from_min_max(
                egui::pos2(left, rect.top()),
                egui::pos2(right, rect.bottom()),
            )
        })
        .collect()
}

/// 그 칸의 hover 채움이 가질 모서리.
///
/// 버튼이 프레임 바닥에 닿아 있으므로 **양 끝 칸의 아래쪽만** 둥글다 — 각지게 두면 채움이
/// 둥근 테두리 밖으로 삐져나온다. 버튼이 하나뿐이면 그 칸이 양쪽을 다 갖는다
pub fn slot_corners(index: usize, count: usize, radius: u8) -> egui::CornerRadius {
    egui::CornerRadius {
        nw: 0,
        ne: 0,
        sw: if index == 0 { radius } else { 0 },
        se: if index + 1 == count { radius } else { 0 },
    }
}

/// 하단 버튼 줄을 그리고 눌린 칸을 돌려준다. 버튼이 없으면 아무것도 그리지 않는다.
///
/// 세 번에 나눠 그린다 — 채움·선·라벨 순이다. 한 칸씩 셋을 몰아 그리면 hover 채움이 바로
/// 앞 칸의 구분선을 덮는다
pub(super) fn footer(ui: &egui::Ui, rect: egui::Rect, buttons: &[ButtonSpec<'_>]) -> Option<usize> {
    if buttons.is_empty() {
        return None;
    }
    let painter = ui.painter();
    let slots = footer_slots(rect, buttons.len());
    let mut clicked = None;

    for (index, (slot, spec)) in slots.iter().zip(buttons).enumerate() {
        let sense = if spec.enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        };
        let response = ui.interact(*slot, ui.id().with(("dialog_footer", index)), sense);
        if !spec.enabled {
            continue;
        }
        // 포커스에도 같은 표식을 준다 — `Sense::click()`이 포커스와 Space·Enter 활성화를
        // 함께 주는데(egui `context.rs`), 표식이 없으면 키보드로 옮겨 다닐 때 지금 어느
        // 버튼에 있는지 보이지 않는다. 종전 `ui.button`은 egui가 포커스 테두리를 그려 줬다
        if response.hovered() || response.has_focus() {
            painter.rect_filled(
                *slot,
                slot_corners(index, buttons.len(), CORNER_RADIUS),
                theme::ROW_HOT,
            );
        }
        if response.clicked() {
            clicked = Some(index);
        }
    }

    let line = egui::Stroke::new(DIVIDER, theme::BORDER_SUBTLE);
    // 선은 반 픽셀 안으로 밀어 그어야 1px로 또렷하다
    painter.line_segment(
        [
            egui::pos2(rect.left(), rect.top() + DIVIDER / 2.0),
            egui::pos2(rect.right(), rect.top() + DIVIDER / 2.0),
        ],
        line,
    );
    for slot in slots.iter().skip(1) {
        painter.line_segment(
            [
                egui::pos2(slot.left() + DIVIDER / 2.0, slot.top()),
                egui::pos2(slot.left() + DIVIDER / 2.0, slot.bottom()),
            ],
            line,
        );
    }

    // 글꼴은 앱 전역 버튼 글꼴을 그대로 쓴다 — 여기서 크기를 따로 정하면 대화 버튼만
    // 다른 화면의 버튼과 달라진다(`widgets::design_button`도 이 값을 쓴다)
    let font = egui::TextStyle::Button.resolve(ui.style());
    for (slot, spec) in slots.iter().zip(buttons) {
        // 라벨이 칸보다 길면 잘라 옆 칸을 침범하지 않게 한다
        let label = ui.painter_at(*slot);
        let color = if spec.enabled {
            theme::TEXT_BUTTON
        } else {
            theme::TEXT_DIM
        };
        if spec.emphasis {
            faux_bold_text(&label, slot.center(), spec.label, font.clone(), color);
        } else {
            label.text(
                slot.center(),
                egui::Align2::CENTER_CENTER,
                spec.label,
                font.clone(),
                color,
            );
        }
    }
    clicked
}

/// 굵은 글꼴 없이 굵게 — 같은 글자를 좌우로 아주 조금 벌려 두 번 그린다.
///
/// 이 앱은 글꼴을 한 벌만 등록하므로(`ui::app::install_fonts`) `RichText::strong()`은 색만
/// 바꾸고 획이 굵어지지 않는다. 사용자가 고른 글꼴의 굵은 짝을 찾는 길도 없다 — 글꼴 목록은
/// 가족 이름으로만 색인해 `맑은 고딕`과 그 굵은 짝이 같은 자리에 묻힌다(`app::fonts`).
/// 겹쳐 그리면 어떤 글꼴이든 그 글꼴 그대로 굵어지고 메모리도 더 쓰지 않는다
pub(crate) fn faux_bold_text(
    painter: &egui::Painter,
    center: egui::Pos2,
    text: &str,
    font: egui::FontId,
    color: egui::Color32,
) {
    for offset in [-FAUX_BOLD_OFFSET / 2.0, FAUX_BOLD_OFFSET / 2.0] {
        painter.text(
            egui::pos2(center.x + offset, center.y),
            egui::Align2::CENTER_CENTER,
            text,
            font.clone(),
            color,
        );
    }
}
