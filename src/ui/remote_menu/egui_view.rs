use super::*;
use eframe::egui;

/// 원격 목록 우클릭 메뉴를 띄운다 (FR-39).
///
/// `selected`는 지금 고른 원격 항목 수다 — 0이면 **항목이 있어야 뜻이 있는 것**이 비활성이고,
/// 둘 이상이면 `이름 바꾸기`가 비활성이다(새 이름은 하나뿐이라 여럿에 줄 수 없다).
/// `connected`가 거짓이면 서버에 닿는 것이 전부 비활성이다 (plan Edge Case)
pub fn show_remote_menu(
    ui: &mut egui::Ui,
    selected: usize,
    connected: bool,
    targets: TransferTargets,
) -> Option<RemoteMenuAction> {
    ui.set_width(MENU_WIDTH);
    let mut chosen = None;
    for row in menu_rows(selected, connected, targets) {
        // 구분선 앞뒤로 "고른 것에 하는 일"과 "이 폴더에 하는 일"이 나뉜다
        if row.separator_before {
            ui.separator();
        }
        if widgets::menu_row(ui, row.label, row.enabled) {
            chosen = Some(row.action);
        }
    }
    chosen
}

/// 메뉴가 차지할 자리 — 화면 밖으로 나가지 않게 위치를 잡는 데 쓴다.
///
/// 테두리·구분선까지 정확히 재지 않는다 — 조금 넉넉하게 잡으면 안쪽으로 더 당겨질 뿐이라
/// 잘리는 것보다 낫다
pub fn menu_size(style: &egui::Style) -> egui::Vec2 {
    // 줄 **수**만 센다 — 비활성 줄도 그려지므로 대상 유무는 높이를 바꾸지 않는다
    let 줄 = menu_rows(0, false, TransferTargets::default());
    let rows = 줄.len();
    let 구분선 = 줄.iter().filter(|row| row.separator_before).count();
    // 줄 사이 간격까지 센다 — egui가 위젯마다 `item_spacing.y`를 더한다
    let gap = style.spacing.item_spacing.y;
    let inner = egui::vec2(
        MENU_WIDTH,
        theme::MENU_ITEM_HEIGHT * rows as f32
            + SEPARATOR_HEIGHT * 구분선 as f32
            + gap * (rows + 구분선).saturating_sub(1) as f32,
    );
    inner + crate::ui::menu::menu_frame_pad(style)
}

/// 이름 입력 대화 — 이름 바꾸기와 새 폴더가 같은 모양이라 함께 쓴다.
///
/// 확인을 누르면 `Confirmed(이름)`, 취소·Esc·바깥 클릭이면 `Cancelled`다
pub fn show_name_dialog(
    ctx: &egui::Context,
    title: &str,
    name: &mut String,
    error: &mut Option<String>,
) -> DialogOutcome<String> {
    let mut confirmed = None;
    let mut closed = false;
    let buttons = [
        dialog::ButtonSpec::strong(crate::i18n::remote_ok()),
        dialog::ButtonSpec::plain(crate::i18n::cancel()),
    ];
    let shell = dialog::show(
        ctx,
        egui::Id::new(("원격 이름 대화", title)),
        INPUT_BODY_WIDTH,
        &buttons,
        |ui| {
            ui.label(
                egui::RichText::new(title)
                    .size(TITLE_FONT_PX)
                    .color(theme::TEXT),
            );
            ui.add_space(10.0);
            // 앱 공통 입력 필드를 쓴다 — egui 기본 `TextEdit`은 포커스가 없을 때 테두리가
            // 없고 배경도 대화와 같아, 어디에 입력하는지 보이지 않았다(사용자 보고)
            widgets::text_field(
                ui,
                "remote_name",
                name,
                egui::vec2(ui.available_width(), widgets::FORM_FIELD_HEIGHT),
                true,
                false,
            );
            if let Some(message) = error.as_ref() {
                ui.add_space(6.0);
                ui.label(egui::RichText::new(message).color(theme::ERROR_TEXT));
            }
        },
    );
    match shell.clicked {
        Some(0) => match validate_name(name) {
            Ok(valid) => confirmed = Some(valid.to_owned()),
            Err(message) => *error = Some(message.to_owned()),
        },
        Some(_) => closed = true,
        None => {}
    }
    if shell.should_close {
        closed = true;
    }
    if closed {
        *error = None;
        return DialogOutcome::Cancelled;
    }
    match confirmed {
        Some(name) => DialogOutcome::Confirmed(name),
        None => DialogOutcome::Pending,
    }
}

/// 권한 변경 대화 — 8진 세 자리와 체크박스 아홉 개가 서로 따라간다 (Acceptance ③)
pub fn show_chmod_dialog(
    ctx: &egui::Context,
    permissions: &mut Permissions,
    octal: &mut String,
) -> DialogOutcome<u32> {
    // 문구가 언어를 따르므로 상수가 아니라 그때그때 만든다
    let groups = [
        crate::i18n::remote_owner(),
        crate::i18n::remote_group(),
        crate::i18n::remote_others(),
    ];
    let bits = [
        crate::i18n::remote_read(),
        crate::i18n::remote_write(),
        crate::i18n::remote_execute(),
    ];
    let mut confirmed = None;
    let mut closed = false;
    let buttons = [
        dialog::ButtonSpec::strong(crate::i18n::remote_apply()),
        dialog::ButtonSpec::plain(crate::i18n::cancel()),
    ];
    let shell = dialog::show(
        ctx,
        egui::Id::new("원격 권한 변경"),
        INPUT_BODY_WIDTH,
        &buttons,
        |ui| {
            ui.label(
                egui::RichText::new(crate::i18n::remote_chmod_title())
                    .size(TITLE_FONT_PX)
                    .color(theme::TEXT),
            );
            ui.add_space(10.0);
            for (group, label) in groups.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(*label).color(theme::HEADER_TEXT));
                    for (bit, name) in bits.iter().enumerate() {
                        if ui
                            .checkbox(&mut permissions.bits[group][bit], *name)
                            .changed()
                        {
                            // 체크를 바꾸면 숫자가 따라간다
                            *octal = permissions.to_octal_text();
                        }
                    }
                });
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(crate::i18n::remote_chmod_octal())
                        .color(theme::HEADER_TEXT),
                );
                // 이름 대화와 같은 앱 공통 입력 필드다 — 테두리가 있어 포커스가 없어도
                // 입력 자리가 보인다
                if widgets::text_field(
                    ui,
                    "remote_octal",
                    octal,
                    egui::vec2(OCTAL_FIELD_WIDTH, widgets::FORM_FIELD_HEIGHT),
                    true,
                    false,
                )
                .changed()
                    && let Some(parsed) = Permissions::from_octal_text(octal)
                {
                    // 숫자를 고치면 체크가 따라간다 — 잘못 적은 동안에는 그대로 둔다
                    *permissions = parsed;
                }
            });
        },
    );
    match shell.clicked {
        Some(0) => confirmed = Some(permissions.to_mode()),
        Some(_) => closed = true,
        None => {}
    }
    if shell.should_close {
        closed = true;
    }
    if closed {
        return DialogOutcome::Cancelled;
    }
    match confirmed {
        Some(mode) => DialogOutcome::Confirmed(mode),
        None => DialogOutcome::Pending,
    }
}

/// 같은 이름 확인 대화 (FR-55).
///
/// `names`는 대상에 이미 있는 최상위 항목들이다 — `(이름, 폴더인가)`. 세 버튼은 **목록
/// 전체에 한 번에** 적용된다: 항목마다 물으면 겹치는 것이 많을 때 대화가 반복해서 뜬다.
/// 취소·Esc·바깥 클릭은 `Cancelled`이며 그때는 **아무것도 전송하지 않는다**(D6).
///
/// 삭제 확인 대화와 같은 규격(여백·버튼 크기·목록 5개 미리보기)을 쓴다 — 같은 자리에서
/// 뜨는 확인 대화가 서로 달라 보이면 사용자가 매번 새로 읽어야 한다
pub fn show_conflict_dialog(
    ctx: &egui::Context,
    names: &[(String, bool)],
) -> DialogOutcome<ConflictChoice> {
    let mut chosen = None;
    let mut closed = false;
    // 왼쪽부터 덮어쓰기·건너뛰기·취소 — 종전 배치를 그대로 옮겼다
    let buttons = [
        dialog::ButtonSpec::strong(crate::i18n::conflict_overwrite()),
        dialog::ButtonSpec::plain(crate::i18n::conflict_skip()),
        dialog::ButtonSpec::plain(crate::i18n::cancel()),
    ];
    let shell = dialog::show(
        ctx,
        egui::Id::new("같은 이름 확인"),
        LIST_BODY_WIDTH,
        &buttons,
        |ui| {
            ui.label(
                egui::RichText::new(crate::i18n::conflict_title())
                    .size(TITLE_FONT_PX)
                    .color(theme::TEXT),
            );
            ui.add_space(8.0);
            ui.label(crate::i18n::dynamic::conflict_count(names.len()));
            for (name, is_dir) in names.iter().take(PREVIEW_LIMIT) {
                let line = if *is_dir {
                    format!("{name} {}", crate::i18n::conflict_folder_mark())
                } else {
                    name.clone()
                };
                ui.label(egui::RichText::new(line).color(theme::TEXT_MUTED));
            }
            if names.len() > PREVIEW_LIMIT {
                ui.label(egui::RichText::new("…").color(theme::TEXT_MUTED));
            }
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(crate::i18n::conflict_irreversible()).color(theme::ERROR_TEXT),
            );
        },
    );
    match shell.clicked {
        Some(0) => chosen = Some(ConflictChoice::Overwrite),
        Some(1) => chosen = Some(ConflictChoice::Skip),
        Some(_) => closed = true,
        None => {}
    }
    if shell.should_close {
        closed = true;
    }
    if closed {
        return DialogOutcome::Cancelled;
    }
    match chosen {
        Some(choice) => DialogOutcome::Confirmed(choice),
        None => DialogOutcome::Pending,
    }
}

/// 삭제 확인 대화 (Acceptance ①·Halt Forecast).
///
/// **자동으로 지우는 경로는 없다** — 메뉴에서 곧바로 삭제로 가는 길이 없고, 이 대화가
/// `Confirmed`를 돌려준 자리에서만 명령이 나간다.
///
/// **재귀 여부는 묻지 않는다** — 파일이냐 폴더냐는 목록이 이미 알고(`RemoteTarget::is_dir`)
/// 그에 맞는 명령은 앱이 고른다. 예전에는 `안에 든 것까지 지웁니다` 체크로 그것을
/// 사용자에게 물었는데, 켜도 나가는 것은 `RMD`/`rmdir`(빈 폴더 전용)이라 안에 든 것은
/// 어차피 지워지지 않았다 — 문구가 하는 일과 달랐다.
///
/// 돌려주는 값: `Confirmed(())`면 지운다. 다른 대화들과 같은 결론 타입을 쓴다
pub fn show_delete_confirm(ctx: &egui::Context, targets: &[RemoteTarget]) -> DialogOutcome<()> {
    let mut confirmed = None;
    let mut closed = false;
    let buttons = [
        dialog::ButtonSpec::strong(crate::i18n::delete()),
        dialog::ButtonSpec::plain(crate::i18n::cancel()),
    ];
    let shell = dialog::show(
        ctx,
        egui::Id::new("원격 삭제 확인"),
        LIST_BODY_WIDTH,
        &buttons,
        |ui| {
            ui.label(
                egui::RichText::new(crate::i18n::remote_delete_title())
                    .size(TITLE_FONT_PX)
                    .color(theme::TEXT),
            );
            ui.add_space(8.0);
            ui.label(crate::i18n::dynamic::remote_delete_count(targets.len()));
            for item in targets.iter().take(PREVIEW_LIMIT) {
                ui.label(egui::RichText::new(item.path.as_str()).color(theme::TEXT_MUTED));
            }
            if targets.len() > PREVIEW_LIMIT {
                ui.label(egui::RichText::new("…").color(theme::TEXT_MUTED));
            }
            ui.add_space(6.0);
            if has_folder(targets) {
                ui.label(
                    egui::RichText::new(crate::i18n::remote_delete_folder_contents())
                        .color(theme::ERROR_TEXT),
                );
            }
            ui.label(
                egui::RichText::new(crate::i18n::remote_delete_irreversible())
                    .color(theme::ERROR_TEXT),
            );
        },
    );
    match shell.clicked {
        Some(0) => confirmed = Some(()),
        Some(_) => closed = true,
        None => {}
    }
    if shell.should_close {
        closed = true;
    }
    if closed {
        return DialogOutcome::Cancelled;
    }
    match confirmed {
        Some(()) => DialogOutcome::Confirmed(()),
        None => DialogOutcome::Pending,
    }
}
