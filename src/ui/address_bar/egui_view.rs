use super::*;
use eframe::egui;

pub type WidgetId = egui::Id;

impl AddressBar {
    /// 스트립을 그리고 이번 프레임의 탐색 요청·필터 변경을 반환한다.
    ///
    /// `filter`는 지금 걸려 있는 이름 필터다 — **정본은 목록이 갖고** 여기서는 그것을 그대로
    /// 보이기만 한다. 자체 버퍼를 두지 않는 이유: 폴더를 옮겨 목록이 필터를 비웠는데(D2)
    /// 입력란만 옛 글자를 들고 있으면 화면과 목록이 어긋난다
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        target: AddressTarget<'_>,
        can_back: bool,
        can_forward: bool,
        filter: &str,
    ) -> AddressBarOutcome {
        let mut action = None;
        let mut filter_changed = None;
        let mut filter_submitted = false;
        if !self.editing {
            let shown = target.display_text();
            if self.buffer != shown {
                self.buffer = shown.into_owned();
            }
        }
        // 이 줄의 바탕은 **활성 탭과 같은 색**이다 — 고른 탭이 아래 내용과 이어져 보여야 한다
        // (Windows 11 탐색기). 자리를 먼저 잡아 두고 줄 높이가 정해진 뒤에 채운다:
        // 내용보다 나중에 그리면 버튼·입력칸을 덮고, 먼저 그리려면 높이를 알 수 없다
        let background = ui.painter().add(egui::Shape::Noop);
        let row = ui
            .horizontal(|ui| {
                if nav_button(
                    ui,
                    egui_phosphor::regular::ARROW_LEFT,
                    can_back,
                    crate::i18n::address_back(),
                ) {
                    action = Some(NavAction::Back);
                }
                if nav_button(
                    ui,
                    egui_phosphor::regular::ARROW_RIGHT,
                    can_forward,
                    crate::i18n::address_forward(),
                ) {
                    action = Some(NavAction::Forward);
                }
                if nav_button(
                    ui,
                    egui_phosphor::regular::ARROW_UP,
                    target.can_go_up(),
                    crate::i18n::address_up(),
                ) {
                    action = Some(NavAction::Up);
                }

                // 남은 폭을 주소창과 필터란이 나눠 갖는다 — 주소창이 최소 폭을 먼저 챙기므로
                // 패널이 좁아지면 필터란이 먼저 줄어든다 (D8)
                let gap = ui.spacing().item_spacing.x;
                let (address_width, filter_width) = split_width(ui.available_width(), gap);

                let edit = egui::TextEdit::singleline(&mut self.buffer)
                    .desired_width(address_width)
                    .text_color(theme::TEXT);
                let resp = ui.add(edit);
                if resp.changed() {
                    self.editing = true;
                }
                if resp.lost_focus() {
                    // 포커스를 잃으면 편집을 접고 현재 경로로 되돌린다(엔터로 확정하지 않은 입력은 버린다)
                    if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        action = target.resolve_input(&self.buffer);
                    }
                    self.editing = false;
                }
                if resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    self.editing = false;
                    resp.surrender_focus();
                }

                // 이름 필터 (FR-65) — 목록이 준 값을 그대로 싣고, 고쳐지면 새 값을 돌려준다.
                // `widgets::text_field`가 아니라 인라인 `TextEdit`을 쓰는 이유: 그쪽은 폼 행
                // 배치(라벨 96px + 우물 배경)를 전제해 이 줄의 버튼·주소창과 벌이 맞지 않는다
                let mut text = filter.to_owned();
                let filter_edit = egui::TextEdit::singleline(&mut text)
                    .desired_width(filter_width)
                    .hint_text(crate::i18n::address_filter_hint())
                    .text_color(theme::TEXT);
                let filter_resp = ui.add(filter_edit);
                if filter_resp.changed() {
                    filter_changed = Some(text);
                }
                // Enter 는 한 줄 입력칸의 포커스를 거두므로 그 프레임에 함께 본다 — 주소칸과 같은 판정
                if filter_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    filter_submitted = true;
                }
                #[cfg(test)]
                {
                    self.filter_id = Some(filter_resp.id);
                }
            })
            .response
            .rect;
        // 바탕은 **패널 폭 전체**를 채운다 — 내용 폭에만 칠하면 오른쪽 끝이 잘려 탭과 이어지지 않는다
        let strip = egui::Rect::from_min_max(
            egui::pos2(ui.max_rect().left(), row.top()),
            egui::pos2(ui.max_rect().right(), row.bottom()),
        );
        ui.painter().set(
            background,
            egui::Shape::rect_filled(strip, 0.0, theme::CONTROL_BG),
        );
        AddressBarOutcome {
            nav: action,
            filter: filter_changed,
            filter_submitted,
        }
    }
}

/// 탐색 버튼 하나 — 프레임 없이 아이콘만 그리고, 눌렸으면 참을 돌려준다.
///
/// 갈 수 없는 방향은 흐린 글자색으로 그리고 hover 배경·툴팁·클릭을 모두 막는다.
/// `add_enabled`를 쓰지 않는 이유: 그것은 버튼 프레임까지 함께 그려 사각 배경이 남는다.
/// 대신 그 함수가 주던 비활성 표현(흐린 색·클릭 차단·툴팁 억제)을 여기서 직접 재현한다
pub(super) fn nav_button(ui: &mut egui::Ui, icon: &str, enabled: bool, hint: &str) -> bool {
    let size = egui::vec2(NAV_BUTTON_SIZE, NAV_BUTTON_SIZE);
    if !enabled {
        widgets::icon_button_styled(
            ui,
            icon,
            size,
            egui::Color32::TRANSPARENT,
            theme::TEXT_DIM,
            NAV_ICON_PX,
        );
        return false;
    }
    widgets::icon_button_styled(ui, icon, size, theme::CONTROL_HOT, theme::TEXT, NAV_ICON_PX)
        .on_hover_text(hint)
        .clicked()
}
