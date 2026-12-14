use super::*;
use eframe::egui;

impl SettingsDialog {
    /// 대화를 그린다. 닫혀 있으면 아무것도 그리지 않는다
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        settings: &mut AppSettings,
        fonts: FontChoices<'_>,
    ) -> SettingsOutcome {
        if !self.open {
            return SettingsOutcome::default();
        }
        let mut outcome = SettingsOutcome::default();
        // 바닥 버튼이 하나뿐이라 그것이 곧 이 대화의 주 동작이다
        let buttons = [dialog::ButtonSpec::strong(i18n::close())];
        let shell = dialog::show_fixed(
            ctx,
            egui::Id::new("앱 설정"),
            egui::vec2(DIALOG_WIDTH, DIALOG_HEIGHT),
            &buttons,
            |ui, rect| {
                // `rect`는 바닥 버튼 줄을 뺀 나머지다 — 헤더와 본문이 그 안을 나눠 쓴다
                let header =
                    egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), HEADER_HEIGHT));
                let body = egui::Rect::from_min_max(
                    egui::pos2(rect.left() + BODY_PAD_X, header.bottom()),
                    egui::pos2(rect.right() - BODY_PAD_X, rect.bottom()),
                );
                show_header(ui, header);
                // **본문만 스크롤한다** — 제목과 `닫기`는 늘 제자리에 있어야 한다.
                // 스크롤 영역이 자기 자리(`body`) 밖으로 그리지 않으므로 바닥 버튼과
                // 겹치지도 않는다(겹침이 바로 이 영역을 두지 않아 생겼다)
                let mut body_ui = ui.new_child(egui::UiBuilder::new().max_rect(body));
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(&mut body_ui, |ui| {
                        let inner = ui.max_rect();
                        outcome = show_body(ui, inner, settings, fonts);
                    });
            },
        );
        // 배경 클릭·`Esc`도 닫기다 — 셸이 그 판정을 해 준다
        if shell.clicked.is_some() || shell.should_close {
            self.close();
        }
        outcome
    }
}

/// 헤더 — 제목만 둔다. 닫기 버튼을 겹쳐 두지 않는 것은 바닥에 `닫기`가 이미 있어서다
pub(super) fn show_header(ui: &egui::Ui, rect: egui::Rect) {
    ui.painter().text(
        egui::pos2(rect.left() + HEADER_PAD_LEFT, rect.center().y),
        egui::Align2::LEFT_CENTER,
        i18n::settings_title(),
        egui::FontId::proportional(TITLE_FONT_PX),
        theme::TEXT,
    );
}

/// 본문 — 그룹을 세로로 쌓는다.
///
/// **항목을 배열+반복으로 묶지 않는다**(plan 비추상화 선언) — 그룹마다 컨트롤 종류와
/// 부수 효과(글꼴 재등록·레지스트리 쓰기·트레이 아이콘)가 달라, 묶으면 채우는 순간 다시 풀어야 한다
pub(super) fn show_body(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    settings: &mut AppSettings,
    fonts: FontChoices<'_>,
) -> SettingsOutcome {
    let mut body = ui.new_child(egui::UiBuilder::new().max_rect(rect));

    // 모양 — 글꼴
    group_title(&mut body, i18n::settings_group_appearance(), Divider::Skip);
    let font = show_font_group(&mut body, settings, fonts);

    // 시작 — 자동 실행
    group_title(&mut body, i18n::settings_group_startup(), Divider::Draw);
    let startup = show_startup_group(&mut body, settings);

    // 종료 — 트레이 전환
    group_title(&mut body, i18n::settings_group_exit(), Divider::Draw);
    let exit = show_exit_group(&mut body, settings);

    // 파일 보기 — 확장명·숨김·시스템 파일
    group_title(&mut body, i18n::settings_group_files(), Divider::Draw);
    let files = show_file_group(&mut body, settings);

    // 원격 — 목록 자동 갱신 (FR-67)
    group_title(&mut body, i18n::settings_group_remote(), Divider::Draw);
    let remote = show_remote_group(&mut body, settings);

    // 언어 — 앱 문구 전환
    group_title(&mut body, i18n::settings_group_language(), Divider::Draw);
    let language = show_language_group(&mut body, settings);

    // **쓴 자리를 부모에게 알린다** — `new_child`는 부모의 `min_rect`를 넓히지 않아,
    // 이 함수를 감싸는 `ScrollArea`가 내용 높이를 0으로 재고 만다. 그러면 스크롤바도 뜨지 않고
    // 휠도 먹지 않은 채 넘친 부분이 잘리기만 한다 (2026-08-14 리뷰 지적)
    ui.advance_cursor_after_rect(body.min_rect());

    SettingsOutcome {
        changed: font.changed
            || startup.changed
            || exit.changed
            || files.changed
            || remote.changed
            || language.changed,
        font_changed: font.font_changed,
        language_changed: language.language_changed,
        notice: startup.notice,
    }
}

/// `시작` 그룹 — 윈도우 시작 시 자동 실행 (FR-49).
///
/// **화면에 보이는 값은 레지스트리에서 읽는다**(설정 파일이 아니라) — 다른 도구가 그 등록을
/// 지웠을 수 있고, 그때 설정 파일만 믿으면 켜져 있다고 잘못 알린다
pub(super) fn show_startup_group(ui: &mut egui::Ui, settings: &mut AppSettings) -> SettingsOutcome {
    let mut outcome = SettingsOutcome::default();
    let enabled = autostart::is_enabled();
    if widgets::toggle_row(ui, i18n::settings_auto_start(), enabled) {
        match autostart::set_enabled(!enabled) {
            Ok(()) => {
                // 설정 파일의 값은 사본이다 — 정본(레지스트리)과 맞춰 둔다
                settings.auto_start = !enabled;
                outcome.changed = true;
            }
            // 실패를 조용히 삼키면 토글은 움직였는데 실제로는 안 바뀐 상태가 된다
            Err(_) => outcome.notice = Some(i18n::settings_auto_start_failed()),
        }
    }
    outcome
}

/// `모양` 그룹 — 글꼴 고르기 (FR-48).
///
/// 목록이 아직 준비되지 않았으면(워커가 읽는 중) 드롭다운 대신 안내를 보인다 —
/// 빈 목록을 열 수 있게 두면 고를 것이 없는 상자를 여닫게 된다
pub(super) fn show_font_group(
    ui: &mut egui::Ui,
    settings: &mut AppSettings,
    fonts: FontChoices<'_>,
) -> SettingsOutcome {
    let mut outcome = SettingsOutcome::default();
    // 표시할 현재 값을 먼저 복사해 둔다 — 아래 클로저가 `settings`를 통째로 빌려야 해서
    // 빌린 문자열을 그 안으로 들고 갈 수 없다
    let current = settings
        .selected_font()
        .unwrap_or(i18n::settings_font_default())
        .to_owned();

    let Some(names) = fonts.names else {
        widgets::form_label(ui, i18n::settings_font(), true);
        ui.painter().text(
            egui::pos2(ui.cursor().left(), ui.cursor().top()),
            egui::Align2::LEFT_TOP,
            i18n::settings_font_scanning(),
            egui::FontId::proportional(widgets::FORM_FONT_PX),
            theme::TEXT_MUTED,
        );
        ui.add_space(widgets::FORM_FIELD_HEIGHT);
        return outcome;
    };

    // 맨 앞에 기본 글꼴을 둔다 — 고른 글꼴을 되돌릴 길이 목록 안에 있어야 한다
    let mut options: Vec<&str> = Vec::with_capacity(names.len() + 1);
    options.push(i18n::settings_font_default());
    options.extend(names.iter().map(String::as_str));

    ui.horizontal(|ui| {
        widgets::form_label(ui, i18n::settings_font(), true);
        if let Some(index) =
            widgets::dropdown_field(ui, "설정 글꼴", &current, FONT_FIELD_WIDTH, true, &options)
        {
            let picked = (index > 0).then(|| options[index].to_owned());
            if picked.as_deref() != settings.selected_font() {
                settings.font_family = picked;
                outcome.changed = true;
                outcome.font_changed = true;
            }
        }
    });
    outcome
}

/// `종료` 그룹 — 닫기를 눌렀을 때 트레이로 보낼지 (FR-50).
///
/// 켜면 트레이 아이콘이 **창이 떠 있는 동안에도** 올라온다 — 닫기를 누르기 전에
/// "이 앱은 트레이로 간다"는 것을 알 수 있어야 한다
pub(super) fn show_exit_group(ui: &mut egui::Ui, settings: &mut AppSettings) -> SettingsOutcome {
    let mut outcome = SettingsOutcome::default();
    if widgets::toggle_row(ui, i18n::settings_tray_on_close(), settings.tray_on_close) {
        settings.tray_on_close = !settings.tray_on_close;
        outcome.changed = true;
    }
    outcome
}

/// `언어` 그룹 — 앱 문구를 한국어·영어로 바꾼다 (FR-53).
///
/// 항목 이름은 **지금 언어를 따른다** — 영어로 두면 `System default`·`Korean`·`English`가
/// 된다. `English`만 두 언어에서 같은 글자다
pub(super) fn show_language_group(
    ui: &mut egui::Ui,
    settings: &mut AppSettings,
) -> SettingsOutcome {
    let mut outcome = SettingsOutcome::default();
    let choices = LANGUAGE_CHOICES;
    let names = language_names();
    let current = names[choices
        .iter()
        .position(|choice| *choice == settings.language)
        .unwrap_or(0)];

    ui.horizontal(|ui| {
        widgets::form_label(ui, i18n::settings_language_label(), true);
        if let Some(index) =
            widgets::dropdown_field(ui, "설정 언어", current, LANGUAGE_FIELD_WIDTH, true, &names)
        {
            // 같은 항목을 다시 고르면 아무 일도 하지 않는다 — 저장·다시 그리기를 부를 이유가 없다
            if choices[index] != settings.language {
                settings.language = choices[index];
                outcome.changed = true;
                outcome.language_changed = true;
            }
        }
    });
    outcome
}

/// `원격` 그룹 — 목록 자동 갱신 on/off와 주기(FR-67), 전송 재시도 횟수(FR-37).
///
/// **끄면 주기 항목이 흐려진다** — 끈 채로 주기를 고르는 것은 뜻이 없다.
/// **재시도 횟수는 언제나 활성**이다 — 자동 갱신과 무관한 값이라 그 토글에 매이지 않는다
pub(super) fn show_remote_group(ui: &mut egui::Ui, settings: &mut AppSettings) -> SettingsOutcome {
    let mut outcome = SettingsOutcome::default();
    if widgets::toggle_row(
        ui,
        i18n::settings_remote_auto_refresh(),
        settings.remote_auto_refresh,
    ) {
        settings.remote_auto_refresh = !settings.remote_auto_refresh;
        outcome.changed = true;
    }

    let enabled = settings.remote_auto_refresh;
    let choices = REMOTE_REFRESH_CHOICES;
    let names = refresh_names();
    let current = names[choices
        .iter()
        .position(|secs| *secs == remote_refresh_secs(settings.remote_refresh_secs))
        .unwrap_or(0)];
    ui.horizontal(|ui| {
        widgets::form_label(ui, i18n::settings_remote_refresh_label(), enabled);
        if let Some(index) = widgets::dropdown_field(
            ui,
            "설정 원격 갱신 주기",
            current,
            REFRESH_FIELD_WIDTH,
            enabled,
            &names,
        ) && choices[index] != settings.remote_refresh_secs
        {
            settings.remote_refresh_secs = choices[index];
            outcome.changed = true;
        }
    });

    // 전송 재시도 횟수 (FR-37) — 자동 갱신 토글과 무관하므로 언제나 활성이다
    let retry_names = retry_names();
    let current = transfer_retry_count(settings.transfer_retry_count);
    let picked_index = usize::try_from(current.saturating_sub(*TRANSFER_RETRY_RANGE.start()))
        .unwrap_or_default()
        .min(retry_names.len().saturating_sub(1));
    ui.horizontal(|ui| {
        widgets::form_label(ui, i18n::settings_transfer_retry_label(), true);
        if let Some(index) = widgets::dropdown_field(
            ui,
            "설정 전송 재시도 횟수",
            retry_names[picked_index],
            REFRESH_FIELD_WIDTH,
            true,
            &retry_names,
        ) {
            let chosen = *TRANSFER_RETRY_RANGE.start() + index as u32;
            if chosen != settings.transfer_retry_count {
                settings.transfer_retry_count = chosen;
                outcome.changed = true;
            }
        }
    });
    outcome
}

/// `파일 보기` 그룹의 세 토글 — 값을 그대로 뒤집기만 하면 되는 자리라 여기서 배선한다
/// (`시작`·`모양` 그룹은 레지스트리·글꼴이라는 부수 효과가 있어 각자 따로 있다).
///
/// 그룹 하나를 따로 뗀 이유: 이 부분만 그려 시험할 수 있어야 **앞 그룹들의 줄 수가 바뀔 때**
/// 좌표가 밀려 시험이 엉뚱한 자리를 누르는 일이 없다
pub(super) fn show_file_group(ui: &mut egui::Ui, settings: &mut AppSettings) -> SettingsOutcome {
    let mut outcome = SettingsOutcome::default();
    if widgets::toggle_row(
        ui,
        i18n::settings_show_extensions(),
        settings.show_extensions,
    ) {
        settings.show_extensions = !settings.show_extensions;
        outcome.changed = true;
    }
    if widgets::toggle_row(ui, i18n::settings_show_hidden(), settings.show_hidden) {
        settings.show_hidden = !settings.show_hidden;
        outcome.changed = true;
    }
    if widgets::toggle_row(ui, i18n::settings_show_system(), settings.show_system) {
        settings.show_system = !settings.show_system;
        outcome.changed = true;
    }
    outcome
}

/// 그룹 제목 한 줄 — 앞 그룹과 구분선·여백으로 끊는다
pub(super) fn group_title(ui: &mut egui::Ui, text: &str, divider: Divider) {
    ui.add_space(GROUP_GAP_TOP);
    if divider == Divider::Draw {
        let y = ui.cursor().top();
        ui.painter().hline(
            ui.max_rect().x_range(),
            y,
            egui::Stroke::new(DIVIDER_THICKNESS, theme::BORDER_CONTROL),
        );
        ui.add_space(DIVIDER_THICKNESS + DIVIDER_GAP);
    }
    ui.painter().text(
        egui::pos2(ui.cursor().left(), ui.cursor().top()),
        egui::Align2::LEFT_TOP,
        text,
        egui::FontId::proportional(GROUP_FONT_PX),
        theme::TEXT_MUTED,
    );
    ui.add_space(GROUP_FONT_PX + GROUP_GAP_BOTTOM);
}
