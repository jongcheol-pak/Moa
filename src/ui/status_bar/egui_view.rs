use super::*;
use eframe::egui;

// ── 문구 (인벤토리 #53~#59) ──

/// 접힘·열림 캐럿 (인벤토리 #53) — **아이콘은 아이콘 글꼴(phosphor)에서만 가져온다**
/// (프로젝트 규약, AGENTS 참조). 원본 HTML의 문자를 그대로 쓰면 글꼴에 없을 때 두부가 된다
pub(super) const CARET_CLOSED: &str = egui_phosphor::regular::CARET_UP;
pub(super) const CARET_OPEN: &str = egui_phosphor::regular::CARET_DOWN;

/// 지금 옮기는 파일 (인벤토리 #56) — `↑ app.bundle.js — 62%`.
///
/// 여럿이 동시에 갈 때는 **가장 앞선 것 하나**만 보인다 — 한 줄에 여럿을 늘어놓으면
/// 어느 것도 읽히지 않는다
pub fn format_current(queue: &TransferQueue) -> String {
    let active = queue.items().iter().find(|item| item.state.is_active());
    let Some(item) = active else {
        return String::new();
    };
    let name = item
        .local
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| item.remote.as_str().to_owned());
    let arrow = match item.direction {
        crate::remote::connection::TransferDirection::Upload => egui_phosphor::regular::ARROW_UP,
        crate::remote::connection::TransferDirection::Download => {
            egui_phosphor::regular::ARROW_DOWN
        }
    };
    match item.progress() {
        Some(ratio) => format!("{arrow} {name} — {}%", (ratio * 100.0).round() as u32),
        // 크기를 모르면 옮긴 양으로 적는다 — 백분율은 셀 수 없다
        None => match &item.state {
            crate::remote::queue::TransferState::Active { sent, .. } => {
                format!("{arrow} {name} — {}", format_size(*sent))
            }
            _ => format!("{arrow} {name}"),
        },
    }
}

/// 이 줄 가운데에 보일 것 — 실패 사유가 있으면 **그것이 먼저**다 (FR-39·인벤토리 #56).
///
/// 실패는 잠깐 떴다 사라지고 전송 진행은 큐 화면에도 있다 — 둘이 겹칠 때 급한 쪽은 실패다
pub fn status_message(view: &StatusView<'_>) -> (String, egui::Color32) {
    if let Some(notice) = view.notice {
        return (notice.to_owned(), theme::ERROR);
    }
    // 펼치는 동안에는 그 사실을 먼저 알린다 — 큐에 들어가기 전이라 진행 문구로는 드러나지
    // 않는 구간이다(이미 도는 전송이 있으면 그 문구를 잠깐 가린다).
    // **건수를 적지 않는다** — 셀 수 있는 것은 끌어다 놓은 묶음 수이지 파일 수가 아니라,
    // `1건`이 1만 개를 뜻할 수 있어 오해를 부른다 (F-7 2라운드 m1)
    if view.expanding > 0 {
        return (
            crate::i18n::status_expanding().to_owned(),
            theme::TEXT_MUTED,
        );
    }
    (format_current(view.queue), theme::HEADER_TEXT)
}

/// 상태 표시줄을 그린다 (인벤토리 #53~#59)
pub fn show_status_bar(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    dock: &DockState,
    view: &StatusView<'_>,
) -> Option<StatusAction> {
    ui.painter().rect_filled(rect, 0.0, theme::SURFACE_BG);
    ui.painter().line_segment(
        [
            egui::pos2(rect.left(), rect.top() + 0.5),
            egui::pos2(rect.right(), rect.top() + 0.5),
        ],
        egui::Stroke::new(1.0, theme::BORDER_SUBTLE),
    );
    let font = egui::FontId::proportional(FONT_PX);
    let mut action = None;

    // ── 왼쪽부터 ──
    let mut left = rect.left() + PAD_X;
    // 큐 캐럿은 **도크가 열려 있으면** 아래를 가리킨다 — 로그를 보고 있어도 마찬가지다.
    // 원본이 그렇게 정했다(`:1034` `queueCaret: isQueue || isLog ? "▼" : "▲"`) — 이 캐럿은
    // "큐를 보고 있다"가 아니라 "아래 도크가 열려 있다"는 뜻이다
    let queue_caret = if dock.is_open() {
        CARET_OPEN
    } else {
        CARET_CLOSED
    };
    let toggle = format!("{queue_caret} {}", crate::i18n::status_queue());
    let width = text_width(ui, &toggle, &font);
    if toggle_text(
        ui,
        rect,
        left,
        width,
        (&toggle, "queue"),
        &font,
        theme::HEADER_TEXT,
    ) {
        action = Some(StatusAction::ToggleQueue);
    }
    left += width + GAP;

    let summary = format_queue_summary(view.queue);
    if !summary.is_empty() {
        let width = text_width(ui, &summary, &font);
        ui.painter().text(
            egui::pos2(left, rect.center().y),
            egui::Align2::LEFT_CENTER,
            &summary,
            font.clone(),
            theme::TEXT_MUTED,
        );
        left += width + GAP;
    }

    // 전체 진행 막대 — 전송이 없으면 빈 트랙만 (plan Edge Case)
    let bar = egui::Rect::from_min_size(
        egui::pos2(left, rect.center().y - BAR_HEIGHT / 2.0),
        egui::vec2(BAR_WIDTH, BAR_HEIGHT),
    );
    let mut bar_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(bar)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    widgets::progress_bar(
        &mut bar_ui,
        bar.size(),
        view.queue.overall_progress(),
        theme::ACCENT,
    );
    left += BAR_WIDTH + GAP;

    // ── 오른쪽부터 (거꾸로 놓는다) ──
    let mut right = rect.right() - PAD_X;

    // 실패 알약 — **실패가 있을 때만** (인벤토리 #57)
    // **거르개로 세지 않는다** — `실패` 탭은 취소분까지 담지만, 사용자가 스스로 그만둔 것을
    // 「실패 N건」으로 알리면 거짓말이 된다
    let failures = view.queue.failure_count();
    if failures > 0 {
        let text = crate::i18n::dynamic::status_failed_count(failures);
        let width = PILL_PAD_X * 2.0 + DOT + PILL_GAP + text_width(ui, &text, &font);
        right -= width;
        let pill = egui::Rect::from_min_size(
            egui::pos2(right, rect.center().y - PILL_HEIGHT / 2.0),
            egui::vec2(width, PILL_HEIGHT),
        );
        ui.painter().rect(
            pill,
            0.0,
            theme::ERROR_FILL,
            egui::Stroke::new(1.0, theme::ERROR_BORDER),
            egui::StrokeKind::Inside,
        );
        ui.painter().circle_filled(
            egui::pos2(pill.left() + PILL_PAD_X + DOT / 2.0, pill.center().y),
            DOT / 2.0,
            theme::ERROR,
        );
        ui.painter().text(
            egui::pos2(pill.left() + PILL_PAD_X + DOT + PILL_GAP, pill.center().y),
            egui::Align2::LEFT_CENTER,
            &text,
            font.clone(),
            theme::ERROR,
        );
        right -= GAP;
    }

    // 지금 옮기는 파일 — **남는 자리만 쓴다**. 창이 좁으면 이것부터 줄어들고
    // 실패 알약·연결 상태는 밀리지 않는다 (plan Edge Case)
    let (message, color) = status_message(view);
    if !message.is_empty() {
        let available = (right - left).max(0.0);
        let galley = crate::ui::list_common::elided_galley_colored(
            ui.painter(),
            message,
            font,
            available,
            color,
        );
        ui.painter().galley(
            egui::pos2(left, rect.center().y - galley.size().y / 2.0),
            galley,
            color,
        );
    }
    action
}

/// 누를 수 있는 글자 — 눌렸으면 `true`.
///
/// `key`는 **문구와 따로** 받는다 — 문구에는 캐럿(`▲`/`▼`)이 들어 있어 도크를 여닫는 순간
/// 바뀌는데, 그것을 id로 쓰면 누르는 사이에 id가 달라져 클릭이 씹힌다 (T19 리뷰가 같은 것을 짚었다)
pub(super) fn toggle_text(
    ui: &mut egui::Ui,
    row: egui::Rect,
    left: f32,
    width: f32,
    (text, key): (&str, &'static str),
    font: &egui::FontId,
    color: egui::Color32,
) -> bool {
    let rect =
        egui::Rect::from_min_size(egui::pos2(left, row.top()), egui::vec2(width, row.height()));
    let response = ui
        .interact(
            rect,
            ui.id().with(("status_toggle", key)),
            egui::Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    ui.painter().text(
        egui::pos2(left, row.center().y),
        egui::Align2::LEFT_CENTER,
        text,
        font.clone(),
        if response.hovered() {
            theme::TEXT
        } else {
            color
        },
    );
    response.clicked()
}

pub(super) fn text_width(ui: &egui::Ui, text: &str, font: &egui::FontId) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_owned(), font.clone(), theme::TEXT)
        .size()
        .x
}
