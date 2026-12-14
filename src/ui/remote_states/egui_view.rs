use super::*;
use eframe::egui;
/// 막대 색
pub(crate) const SKELETON_FILL: egui::Color32 = egui::Color32::from_rgb(0x26, 0x26, 0x26);

/// 배지의 점·글자·테두리·채움 색.
///
/// **점과 글자를 따로 두는 이유**: 디자인은 연결됨 상태에서 점을 `#4ADE80`, 글자를 `#7FD6A2`로
/// 나눈다(README `### Colors`) — 하나로 합치면 점이 흐려져 상태가 눈에 덜 띈다
pub(super) fn badge_colors(
    phase: &TabPhase,
) -> (egui::Color32, egui::Color32, egui::Color32, egui::Color32) {
    match phase {
        TabPhase::Ok => (
            theme::OK_DOT,
            theme::OK_TEXT,
            theme::OK_BORDER,
            theme::OK_FILL,
        ),
        // 연결 중은 점과 글자가 같은 색이다 (README `### Colors`)
        TabPhase::Connecting => (
            theme::WARN,
            theme::WARN,
            theme::WARN_BORDER,
            theme::WARN_FILL,
        ),
        TabPhase::Error { .. } => (
            theme::ERROR,
            theme::ERROR_TEXT,
            theme::ERROR_BORDER,
            theme::ERROR_FILL,
        ),
        TabPhase::New => (
            theme::TEXT_MUTED,
            theme::TEXT_MUTED,
            theme::BORDER_CONTROL,
            theme::HEADER_BG,
        ),
    }
}

/// 탭 아이콘과 이름 사이에 놓이는 배지 — 차지할 폭을 돌려준다 (원본 `:99`의 배치).
///
/// **이름을 밀어내지 않는다** — 탭이 좁아지면 이름이 먼저 줄고 배지는 제 폭을 지킨다
/// (plan Edge Case). 그래서 호출부는 이 폭을 먼저 떼어 두고 남은 자리에 이름을 그린다.
pub fn badge_width(ui: &egui::Ui, phase: &TabPhase, protocol: Protocol) -> f32 {
    let label = badge_label(phase, protocol);
    let font = egui::FontId::proportional(BADGE_TEXT_PX);
    let text_width = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, theme::TEXT)
        .size()
        .x;
    BADGE_PAD_X * 2.0 + BADGE_DOT + BADGE_GAP + text_width
}

/// 배지를 그린다 (인벤토리 #11~13)
pub fn show_badge(ui: &egui::Ui, rect: egui::Rect, phase: &TabPhase, protocol: Protocol) {
    let (dot, text_color, border, fill) = badge_colors(phase);
    let painter = ui.painter();
    let badge = egui::Rect::from_center_size(
        rect.center(),
        egui::vec2(rect.width(), BADGE_HEIGHT.min(rect.height())),
    );
    // 모서리 반경 0 — 디자인 전역 규칙이다
    painter.rect_filled(badge, 0.0, fill);
    painter.rect_stroke(
        badge,
        0.0,
        egui::Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );

    let dot_center = egui::pos2(
        badge.left() + BADGE_PAD_X + BADGE_DOT / 2.0,
        badge.center().y,
    );
    painter.circle_filled(dot_center, BADGE_DOT / 2.0, dot);
    painter.text(
        egui::pos2(dot_center.x + BADGE_DOT / 2.0 + BADGE_GAP, badge.center().y),
        egui::Align2::LEFT_CENTER,
        badge_label(phase, protocol),
        egui::FontId::proportional(BADGE_TEXT_PX),
        text_color,
    );
}

/// 목록을 기다리는 동안의 자리 표시 — 막대 8개 (README §4).
///
/// 진짜 목록이 오기 전까지 **자리만 잡아 둔다** — 빈 화면을 보이면 멈춘 것처럼 보이고,
/// 회전 표시만 두면 곧 무엇이 올지 알 수 없다.
///
/// 원격 연결 중(`TabPhase::Connecting`)과 로컬 폴더를 처음 읽는 중이 같은 처지라
/// 둘이 함께 쓴다
pub fn show_skeleton(ui: &mut egui::Ui) {
    let width = ui.available_width();
    ui.add_space(SKELETON_TOP);
    for index in 0..SKELETON_BARS {
        // 폭을 조금씩 달리해 진짜 목록처럼 보이게 한다
        let ratio = 0.55 + ((index % 4) as f32) * 0.12;
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(width, SKELETON_BAR_HEIGHT), egui::Sense::hover());
        let bar = egui::Rect::from_min_size(
            rect.min,
            egui::vec2(rect.width() * ratio, SKELETON_BAR_HEIGHT),
        );
        ui.painter().rect_filled(bar, 0.0, SKELETON_FILL);
        if index + 1 < SKELETON_BARS {
            ui.add_space(SKELETON_GAP);
        }
    }
}

/// 연결 중 취소 버튼 — 눌렸으면 `true` (인벤토리 #21).
///
/// 버튼 자체는 `widgets::design_button`이 그린다 — 사이트 관리자의 좌측·바닥 버튼도 같은
/// 디자인 값을 써서, 여기 두면 색·여백의 정본이 둘로 갈린다
pub fn show_cancel(ui: &mut egui::Ui) -> bool {
    widgets::design_button(
        ui,
        crate::i18n::cancel(),
        theme::HEADER_TEXT,
        CANCEL_PAD_X,
        egui::vec2(0.0, CANCEL_BUTTON_HEIGHT),
    )
    .clicked()
}

/// 아직 어디에도 연결하지 않은 탭의 안내 (인벤토리 #14·#15).
///
/// 문구는 디자인 원문 그대로다 — 여기서 다듬으면 화면과 명세가 갈린다
pub fn show_empty(ui: &mut egui::Ui) {
    ui.vertical_centered(|ui| {
        ui.add_space(FAIL_GAP * 2.0);
        // `sftp://` 부분만 초록으로 — 사용자가 무엇을 적어야 하는지 눈에 들어오게
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.label(egui::RichText::new(crate::i18n::remote_hint_head()).color(theme::TEXT_MUTED));
            ui.label(egui::RichText::new(EMPTY_HINT_SCHEME).color(theme::OK_TEXT));
            ui.label(egui::RichText::new(crate::i18n::remote_hint_tail()).color(theme::TEXT_MUTED));
        });
        ui.add_space(6.0);
        ui.label(egui::RichText::new(crate::i18n::remote_hint_drag()).color(theme::TEXT_MUTED));
    });
}

/// 어느 사이트인지 아는데 연결만 없는 탭의 화면 — `다시 연결` 버튼 하나. 눌렀으면 `true`.
///
/// 재시작하면 원격 탭은 사이트·경로를 되찾지만 **서버에 자동으로 붙지는 않는다**(README §3).
/// 그 탭에 주소를 적으라는 안내(#14·#15)를 띄우는 것은 이미 아는 것을 다시 묻는 셈이라,
/// 곧바로 누를 수 있는 버튼으로 바꿨다 (사용자 보고 2026-08-13).
/// 사이트를 찾을 수 없는 탭(사이트가 지워진 뒤 남은 탭)에는 여전히 `show_empty`가 맞다 —
/// 붙을 곳을 모르니 다시 알려 주어야 한다
pub fn show_reconnect(ui: &mut egui::Ui) -> bool {
    let mut clicked = false;
    ui.vertical_centered(|ui| {
        ui.add_space(FAIL_GAP * 2.0);
        clicked = widgets::design_button(
            ui,
            crate::i18n::remote_reconnect(),
            theme::TEXT_BUTTON,
            FAIL_BUTTON_PAD_X,
            egui::vec2(0.0, FAIL_BUTTON_HEIGHT),
        )
        .clicked();
    });
    clicked
}

/// 실패 화면의 주 버튼 — `재시도`다 (2026-08-16 검토).
///
/// 열에 아홉은 이것을 누르는데 종전에는 옆의 `설정 열기`와 생김새가 같아 위계가 없었다.
/// 굵게 그리는 방식은 **하단 버튼 줄과 같은 것**을 쓴다 — 이 앱에는 굵은 글꼴이 없다.
/// 라벨을 빈 채로 버튼을 그리고 그 위에 겹쳐 그린다: 버튼이 제 라벨까지 그리면 획이
/// 세 겹이 되어 대화 버튼과 다른 굵기가 된다
pub(super) fn show_retry(ui: &mut egui::Ui) -> egui::Response {
    let label = crate::i18n::remote_fail_retry();
    let width = widgets::design_button_width(ui, label, FAIL_BUTTON_PAD_X);
    let response = widgets::design_button(
        ui,
        "",
        theme::TEXT,
        0.0,
        egui::vec2(width, FAIL_BUTTON_HEIGHT),
    );
    dialog::faux_bold_text(
        ui.painter(),
        response.rect.center(),
        label,
        egui::TextStyle::Button.resolve(ui.style()),
        theme::TEXT,
    );
    response
}

/// `서버 로그 보기` (인벤토리 #20) — 눌리는 글자다.
///
/// 종전에는 흐린 글자에 클릭 감지만 붙어 있어 **누를 수 있다는 신호가 하나도 없었다**
/// (2026-08-16 검토). 마우스를 올리면 밝아지고 밑줄이 서며 커서가 손가락으로 바뀐다
pub(super) fn show_view_log(ui: &mut egui::Ui) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(
        crate::i18n::remote_fail_view_log().to_owned(),
        egui::FontId::proportional(VIEW_LOG_FONT_PX),
        theme::TEXT_MUTED,
    );
    let (rect, response) = ui.allocate_exact_size(galley.size(), egui::Sense::click());
    let hovered = response.hovered();
    let color = if hovered {
        theme::TEXT
    } else {
        theme::TEXT_MUTED
    };
    ui.painter().galley(rect.min, galley, color);
    if hovered {
        ui.painter().hline(
            rect.x_range(),
            rect.bottom() - 0.5,
            egui::Stroke::new(1.0, color),
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// 연결 실패 화면 (인벤토리 #16~20). 사용자가 고른 조치를 돌려준다
pub fn show_failed(ui: &mut egui::Ui, detail: &str, kind: FailureKind) -> Option<FailedAction> {
    let mut action = None;
    ui.vertical_centered(|ui| {
        ui.add_space(FAIL_GAP * 2.0);

        // 느낌표 원 — 글리프가 아니라 직접 그린다(글꼴에 없는 모양에 기대지 않는다)
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(FAIL_ICON_SIZE, FAIL_ICON_SIZE),
            egui::Sense::hover(),
        );
        let painter = ui.painter();
        painter.circle_stroke(
            rect.center(),
            FAIL_ICON_SIZE / 2.0,
            egui::Stroke::new(2.0, theme::ERROR),
        );
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "!",
            egui::FontId::proportional(19.0),
            theme::ERROR,
        );

        ui.add_space(FAIL_GAP);
        ui.label(
            egui::RichText::new(crate::i18n::remote_fail_title())
                .size(14.0)
                .color(theme::TEXT),
        );

        ui.add_space(FAIL_GAP / 2.0);
        let available = (ui.available_width() - FAIL_PAD_X * 2.0).max(0.0);
        let reason = ui.painter().layout(
            failure_reason(detail, kind),
            egui::FontId::proportional(13.0),
            theme::TEXT_MUTED,
            available,
        );
        // 아주 긴 사유는 세 줄까지만 보인다 — 화면을 사유가 통째로 덮으면 조치 버튼이 밀린다
        let rows = reason.rows.len().min(FAIL_REASON_MAX_ROWS);
        let height = reason.rows[..rows].iter().map(|row| row.height()).sum();
        let (rect, _) = ui.allocate_exact_size(egui::vec2(available, height), egui::Sense::hover());
        ui.painter()
            .with_clip_rect(rect)
            .galley(rect.min, reason, theme::TEXT_MUTED);

        ui.add_space(FAIL_GAP);
        ui.horizontal(|ui| {
            // 가운데 정렬 — `vertical_centered` 안이라도 가로 묶음은 스스로 맞춰야 한다.
            // 버튼 폭이 글자에 맞춰지므로 미리 재어 둔다
            let buttons: f32 = [
                crate::i18n::remote_fail_retry(),
                crate::i18n::remote_fail_settings(),
            ]
            .iter()
            .map(|label| widgets::design_button_width(ui, label, FAIL_BUTTON_PAD_X))
            .sum::<f32>()
                + ui.spacing().item_spacing.x;
            ui.add_space(((ui.available_width() - buttons) / 2.0).max(0.0));
            if show_retry(ui).clicked() {
                action = Some(FailedAction::Retry);
            }
            if widgets::design_button(
                ui,
                crate::i18n::remote_fail_settings(),
                theme::TEXT_BUTTON,
                FAIL_BUTTON_PAD_X,
                egui::vec2(0.0, FAIL_BUTTON_HEIGHT),
            )
            .clicked()
            {
                action = Some(FailedAction::OpenSettings);
            }
        });

        ui.add_space(6.0);
        if show_view_log(ui).clicked() {
            action = Some(FailedAction::ViewLog);
        }
    });
    action
}

/// 호스트 키 확인 대화 (D15·인벤토리 #96).
///
/// **문구는 디자인에 없어 이 계획이 새로 정했다** — 서버 로그의 `호스트 키를 확인했습니다
/// (SHA256:…)` 줄에서 표기를 따왔다.
///
/// 사용자가 고르기 전에는 `None`이다 — 그동안 SFTP 연결은 진행되지 않는다.
pub fn show_hostkey_dialog(
    ctx: &egui::Context,
    host: &str,
    check: &HostKeyCheck,
) -> Option<HostKeyDecision> {
    let (title, fingerprint, warning) = match check {
        // 물어볼 것이 없다 — 호출부가 이 경우엔 대화를 띄우지 않는다
        HostKeyCheck::Match => return Some(HostKeyDecision::Accept),
        HostKeyCheck::Unknown { fingerprint } => (
            crate::i18n::remote_hostkey_first(),
            fingerprint.as_str(),
            None,
        ),
        HostKeyCheck::Changed { old, new } => (
            crate::i18n::remote_hostkey_changed(),
            new.as_str(),
            Some(crate::i18n::dynamic::hostkey_changed_detail(old.as_str())),
        ),
    };

    let mut decision = None;
    let buttons = [
        dialog::ButtonSpec::strong(crate::i18n::remote_hostkey_accept()),
        dialog::ButtonSpec::plain(crate::i18n::cancel()),
    ];
    let shell = dialog::show(
        ctx,
        egui::Id::new("원격 호스트 키 확인"),
        HOSTKEY_BODY_WIDTH,
        &buttons,
        |ui| {
            ui.label(
                egui::RichText::new(title)
                    .size(HOSTKEY_TITLE_FONT_PX)
                    .color(theme::TEXT),
            );
            ui.add_space(10.0);
            ui.label(egui::RichText::new(host).color(theme::HEADER_TEXT));
            ui.add_space(6.0);
            // 지문은 사용자가 서버에서 뽑은 값과 눈으로 대조한다 — 고정폭으로 보여야 자릿수가 맞는다
            ui.label(
                egui::RichText::new(fingerprint)
                    .monospace()
                    .color(theme::OK_TEXT),
            );
            if let Some(warning) = &warning {
                ui.add_space(10.0);
                ui.label(egui::RichText::new(warning).color(theme::ERROR_TEXT));
            }
        },
    );
    match shell.clicked {
        Some(0) => decision = Some(HostKeyDecision::Accept),
        Some(_) => decision = Some(HostKeyDecision::Reject),
        None => {}
    }
    // **`shell.should_close`는 쓰지 않는다** — 배경을 잘못 눌러 연결이 거절되면 사용자는
    // 무엇 때문에 끊겼는지 알기 어렵다. 종전처럼 버튼을 눌러야만 결정이 나간다
    decision
}

impl HostKeyGate {
    /// 대기 중인 요청이 있으면 대화를 띄우고, 사용자가 고르면 워커에 돌려준다.
    ///
    /// 매 프레임 호출한다. 요청이 없으면 아무것도 그리지 않는다
    pub fn show(&mut self, ctx: &egui::Context) -> Option<HostKeyDecision> {
        self.resolve(|host, check| show_hostkey_dialog(ctx, host, check))
    }
}
