use super::*;
use eframe::egui;
use egui::text_selection::LabelSelectionState;

/// 종류별 글자색과 배경 (인벤토리 #49~#52, `:734-743`).
///
/// **오류 줄만 배경이 깔린다** — 서버가 거부한 줄은 스크롤 속에서 눈에 띄어야 한다
pub fn kind_colors(kind: LogKind) -> (egui::Color32, Option<egui::Color32>) {
    match kind {
        LogKind::Status => (theme::HEADER_TEXT, None),
        // 명령은 파랑 계열이지만 강조 파랑(`#4A9EFF`)보다 한 단계 밝다 (`:737`)
        LogKind::Command => (COMMAND_COLOR, None),
        LogKind::Response => (theme::TEXT_MUTED, None),
        LogKind::Error => (theme::ERROR, Some(theme::ERROR_FILL)),
    }
}

/// 명령 줄 색 (`:737` `#6FA8FF`) — 팔레트의 강조 파랑과 다른 값이라 여기 둔다
pub(super) const COMMAND_COLOR: egui::Color32 = egui::Color32::from_rgb(0x6F, 0xA8, 0xFF);

/// 이번 프레임에 라벨이 포인터를 보면 안 되는가.
///
/// 오른쪽 버튼이 눌려 있는 동안과 **메뉴가 떠 있는 동안** 참이다. 뒤쪽이 필요한 이유:
/// 메뉴 항목을 누르는 프레임에 로그 라벨이 hover가 아니면 egui가 `any_pressed && !any_hovered`
/// 로 보고 선택을 통째로 버린다(`on_end_pass`)
pub(super) fn suppress_pointer(ctx: &egui::Context, state: &MenuState) -> bool {
    state.menu_open
        || ctx.input(|i| {
            i.pointer.button_down(egui::PointerButton::Secondary)
                || i.pointer.button_released(egui::PointerButton::Secondary)
        })
}

/// 라벨이 포인터를 못 보게 가린 사본.
///
/// `CONTAINS_POINTER`를 지우면 `pointer_interaction`이 아예 불리지 않고,
/// `IS_POINTER_BUTTON_DOWN_ON`을 지우면 끌기로 오인해 범위를 옮기는 갈래도 멈춘다.
/// **`HOVERED`는 세운다** — egui가 그것으로 「어느 라벨엔가 마우스가 있다」를 세어
/// 선택을 통째로 버릴지 정하기 때문이다. 대가는 메뉴가 떠 있는 동안 커서가 I빔이 되는 것뿐이고,
/// 그 대신 얻는 것은 고른 글자가 사라지지 않는 것이다.
///
/// **`Response.flags`는 egui가 `#[doc(hidden)]`으로 둔 자리다** — 안정 계약이 아니라서
/// 판올림 때 사라질 수 있다. 그때는 **컴파일이 막혀** 조용히 새지 않는다
pub(super) fn doctor(response: &egui::Response) -> egui::Response {
    use egui::response::Flags;
    let mut doctored = response.clone();
    doctored.flags.remove(Flags::CONTAINS_POINTER);
    doctored.flags.remove(Flags::IS_POINTER_BUTTON_DOWN_ON);
    doctored.flags.insert(Flags::HOVERED);
    doctored
}

/// 고른 글자가 있는가 — `복사`를 흐리게 할지 가른다.
///
/// **egui가 주는 것은 「선택 상태가 살아 있는가」다**(범위가 아니다) — 한 번 클릭만 해도
/// 참이 되며, 그 상태로 복사하면 egui가 그 칸 전문을 담는다. 범위를 물을 길이 없어
/// 이 경계는 더 좁힐 수 없다.
///
/// **그 상태는 창 전체에 하나다** — 어느 화면의 라벨을 골랐든 같은 값을 본다. 지금은
/// 고를 수 있는 라벨이 이 화면뿐이라(`selectable(true)`를 쓰는 곳이 여기 하나다) 로그 밖의
/// 선택이 있을 수 없지만, 다른 화면에 그런 라벨이 생기면 이 메뉴가 **그쪽 선택**을 복사하게
/// 된다 — 그때 이 자리를 다시 봐야 한다
pub(super) fn copy_enabled(ctx: &egui::Context) -> bool {
    ctx.plugin_opt::<LabelSelectionState>()
        .map(|plugin| plugin.lock().has_selection())
        .unwrap_or(false)
}

/// 로그 본문을 그린다. 새 줄이 오면 **맨 아래에 붙는다** (Acceptance ④).
///
/// 사용자가 위로 올려 둔 상태면 따라가지 않는다 — egui의 `stick_to_bottom`이 그 규칙을
/// 그대로 구현한다(바닥에 있을 때만 붙는다).
///
/// **프레임 안 차례가 정해져 있다**: ① 첫머리에서 `pending_copy`를 소비한다 ② 줄을 그린다
/// ③ 끝에서 `menu_open`을 갱신한다. 소비 지점이 하나뿐이라 순서가 뒤바뀔 여지가 없다
pub fn show_log(ui: &mut egui::Ui, rect: egui::Rect, log: &LogBuffer, state: &mut MenuState) {
    // ① 예약된 복사를 소비한다 — **줄을 그리기 전에** 밀어야 라벨이 그것을 본다.
    // 그 사이에 선택이 죽었으면(메뉴를 고른 프레임과 여기가 한 프레임 떨어져 있다) 밀지
    // 않는다 — 그대로 밀면 포커스를 쥔 입력칸의 복사만 남아 엉뚱한 값이 클립보드에 간다
    if std::mem::take(&mut state.pending_copy) && copy_enabled(ui.ctx()) {
        ui.ctx().input_mut(|i| i.events.push(egui::Event::Copy));
    }
    let suppress = suppress_pointer(ui.ctx(), state);

    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    child.set_clip_rect(rect);
    let lines: Vec<&crate::remote::log::LogLine> = log.iter().collect();
    let row_height = LINE_HEIGHT + LINE_GAP;
    let mut menu_open = false;
    let mut pending_copy = false;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .stick_to_bottom(true)
        .show_rows(&mut child, row_height, lines.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = LINE_GAP;
            for index in range {
                if let Some(line) = lines.get(index) {
                    let outcome = show_line(ui, line, suppress);
                    menu_open |= outcome.menu_open;
                    pending_copy |= outcome.copy_picked;
                }
            }
        });
    // ③ 다음 프레임이 볼 값을 남긴다
    state.menu_open = menu_open;
    state.pending_copy |= pending_copy;
}

/// 한 줄 — 시각 · 종류 · 본문.
///
/// 세 열을 **라벨로 놓는다** — `painter`로 그리면 위젯이 아니라 마우스로 끌어 고를 수 없다
/// (2026-08-18 사용자 요청). egui는 여러 라벨에 걸친 선택을 스스로 이어 주므로, 한 줄의 세
/// 열은 공백으로 다음 줄은 개행으로 이어져 복사된다
pub(super) fn show_line(
    ui: &mut egui::Ui,
    line: &crate::remote::log::LogLine,
    suppress: bool,
) -> LineOutcome {
    let (color, background) = kind_colors(line.kind);
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), LINE_HEIGHT),
        egui::Sense::hover(),
    );
    if let Some(background) = background {
        ui.painter().rect_filled(rect, 0.0, background);
    }
    // 열 자리는 **절대 좌표로 잡는다** — 커서 배치(`add_sized`·`allocate_ui_with_layout`)는
    // 위젯을 셀 가운데에 놓거나 내용 크기만큼만 차지해 열 x가 밀린다
    // (2026-08-18 실측: 시각 10 → 41 / 10, 종류 82 → 104 / 20). 원본 치수는
    // 시각 10 · 종류 82 · 본문 136이며 이 계산이 그것을 그대로 낸다
    let time_left = rect.left() + PAD_X;
    let kind_left = time_left + TIME_WIDTH + COLUMN_GAP;
    let text_left = kind_left + KIND_WIDTH + COLUMN_GAP;
    let mut outcome = LineOutcome::default();
    // 세 칸 모두에 메뉴를 단다 — 사용자가 어느 칸을 우클릭하든 떠야 한다
    for (at, width, text, color) in [
        (time_left, TIME_WIDTH, line.time.as_str(), theme::TEXT_MUTED),
        (kind_left, KIND_WIDTH, line.kind.label(), color),
        // **본문 색은 종류와 무관하게 하나다** — 원본이 본문 span에 고정색을 준다(`:313`).
        // 종류별 색은 앞의 종류 열에만 붙는다
        (
            text_left,
            rect.right() - PAD_X - text_left,
            line.text.as_str(),
            theme::TEXT_LOG,
        ),
    ] {
        let response =
            selectable_cell(ui, egui::pos2(at, rect.top()), width, text, color, suppress);
        let picked = attach_copy_menu(ui, &response);
        outcome.menu_open |= picked.menu_open;
        outcome.copy_picked |= picked.copy_picked;
    }
    outcome
}

/// 그 칸에 `복사` 한 줄짜리 메뉴를 단다 — **팝업을 여는 구문을 적는 유일한 자리다**.
///
/// 칸마다 인라인으로 적으면 팝업 규약 시험(`ui::theme`의 소스 훑기)이 「팝업을 여는 구문 수」와
/// 「공통 스타일 호출 수」를 견주다 어긋난다. 여기 한 번만 적으면 셋이 같은 길을 쓴다.
///
/// **메뉴는 라벨 응답에 단다** — 줄 전체를 잡은 응답은 `Sense::hover()`라 우클릭이 서지 않고,
/// 누름을 세게 해도 라벨이 먼저 포인터를 가져간다(그쪽이 나중에 할당돼 히트 테스트에 이긴다)
pub(super) fn attach_copy_menu(ui: &egui::Ui, response: &egui::Response) -> LineOutcome {
    let enabled = copy_enabled(ui.ctx());
    let mut copy_picked = false;
    let inner = response.context_menu(|ui| {
        theme::menu_style(ui);
        if ui
            .add_enabled(enabled, egui::Button::new(crate::i18n::menu_copy()))
            .clicked()
        {
            copy_picked = true;
            ui.close();
        }
    });
    LineOutcome {
        menu_open: inner.is_some(),
        copy_picked,
    }
}

/// 열 한 칸 — 그 자리에 **고를 수 있는 라벨** 하나를 놓는다.
///
/// 길어도 줄바꿈하지 않는다(행 높이가 고정이라 두 줄이 되면 아래 줄과 겹친다).
/// 잘려 보여도 **전체를 고르면 원문이 복사된다** — egui가 갤리의 원문을 준다.
///
/// **`ui.add`로 놓지 않고 `Label::ui`가 하는 일을 손으로 편다** — 그 사이에서 응답을 가려야
/// 우클릭이 선택을 접지 않는다. `Label::ui`가 더 하는 일은 접근성 정보와 잘렸을 때의 툴팁인데,
/// **툴팁은 여기서 되살린다**(없으면 긴 줄의 원문을 마우스로 볼 길이 사라진다)
pub(super) fn selectable_cell(
    ui: &mut egui::Ui,
    at: egui::Pos2,
    width: f32,
    text: &str,
    color: egui::Color32,
    suppress: bool,
) -> egui::Response {
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(egui::Rect::from_min_size(
                at,
                egui::vec2(width.max(0.0), LINE_HEIGHT),
            ))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let label = egui::Label::new(
        egui::RichText::new(text)
            .font(egui::FontId::monospace(FONT_PX))
            .color(color),
    )
    .selectable(true)
    .truncate();
    let (galley_pos, galley, mut response) = label.layout_in_ui(&mut child);
    // 접근성 트리에 이 칸이 무엇인지 알린다 — `Label::ui`가 하던 일이며, `accesskit`이
    // egui의 필수 의존성이라 직접 그리기로 바꾸면 이 정보만 조용히 빠진다
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Label, child.is_enabled(), galley.text())
    });
    // 그리기와 툴팁은 **보이는 자리에서만** — `Label::ui`와 같은 가드다. `show_rows`가 이미
    // 보이는 줄만 넘기므로 지금 걸리는 프레임은 거의 없지만, 원본과 자리를 맞춰 두면
    // 스크롤 경계에서 예상 밖 동작이 생기지 않는다
    if child.is_rect_visible(response.rect) {
        let seen = if suppress {
            doctor(&response)
        } else {
            response.clone()
        };
        LabelSelectionState::label_text_selection(
            &child,
            &seen,
            galley_pos,
            galley.clone(),
            color,
            egui::Stroke::NONE,
        );
        // 잘린 칸은 마우스를 올리면 원문을 보인다 — `Label::ui`의 `show_tooltip_when_elided`가
        // 기본으로 하던 일이다
        if galley.elided {
            let job = egui::text::LayoutJob {
                sections: galley.job.sections.clone(),
                text: galley.job.text.clone(),
                ..egui::text::LayoutJob::default()
            };
            response = response.on_hover_text(job);
        }
    }
    response
}
