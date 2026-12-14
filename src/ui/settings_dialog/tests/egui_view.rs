use super::*;
use eframe::egui;

#[test]
pub(super) fn 닫힌_대화는_아무것도_그리지_않는다() {
    let ctx = egui::Context::default();
    let mut dialog = SettingsDialog::new();
    let mut settings = AppSettings::default();
    assert!(!dialog.is_open());
    let _ = ctx.run_ui(Default::default(), |_ui| {});
    assert_eq!(
        dialog.show(&ctx, &mut settings, no_fonts()),
        SettingsOutcome::default(),
        "닫혀 있는데 결과가 나왔다"
    );
}

#[test]
pub(super) fn 그룹_사이에만_구분선을_긋는다() {
    // Acceptance — "구분선과 그룹 제목으로 나뉘어". 첫 그룹 위에는 헤더가 있어 긋지 않는다.
    // 그린 도형을 세어 확인한다: 구분선은 `hline`(=`Shape::LineSegment`)으로 그려진다
    fn line_count(divider: Divider) -> usize {
        let ctx = egui::Context::default();
        let mut lines = 0;
        let output = ctx.run_ui(Default::default(), |ui| {
            group_title(ui, "묶음", divider);
        });
        for shape in output.shapes {
            if matches!(shape.shape, egui::Shape::LineSegment { .. }) {
                lines += 1;
            }
        }
        lines
    }
    assert_eq!(line_count(Divider::Skip), 0, "첫 그룹 위에 선을 그었다");
    assert_eq!(line_count(Divider::Draw), 1, "그룹 사이 구분선이 없다");
}

#[test]
pub(super) fn 본문이_바닥_버튼_자리를_넘지_않는다() {
    // 2026-08-14 화면 확인 — 처음 잡은 420×400에서는 `언어` 그룹이 잘리고
    // 바닥의 `닫기`와 겹쳤다. **여섯 그룹이 스크롤 없이** 들어가는지 재 둔다
    // (2026-08-27에 `원격` 그룹이 늘어 `DIALOG_HEIGHT`를 660으로 올렸다)
    let ctx = egui::Context::default();
    let mut settings = AppSettings::default();
    let 자리 = egui::Rect::from_min_size(
        egui::pos2(0.0, 0.0),
        egui::vec2(DIALOG_WIDTH - BODY_PAD_X * 2.0, 10_000.0),
    );
    let output = ctx.run_ui(Default::default(), |ui| {
        show_body(ui, 자리, &mut settings, no_fonts());
    });
    // 그린 것 중 가장 아래가 본문이 실제로 쓴 높이다
    let 쓴_높이 = output
        .shapes
        .iter()
        .map(|clipped| clipped.shape.visual_bounding_rect().max.y)
        .filter(|y| y.is_finite())
        .fold(0.0_f32, f32::max);
    // 셸이 버튼 줄 위로 `BODY_GAP_BOTTOM`을 더 띄우므로 본문이 쓸 수 있는 자리도 그만큼 줄었다
    let 남은_자리 = DIALOG_HEIGHT - HEADER_HEIGHT - dialog::FOOTER_HEIGHT - dialog::BODY_GAP_BOTTOM;
    assert!(
        쓴_높이 <= 남은_자리,
        "본문이 {쓴_높이}px를 써 남은 자리 {남은_자리}px를 넘는다 — 바닥 버튼과 겹친다"
    );
}

#[test]
pub(super) fn 본문이_넘치면_스크롤할_수_있다() {
    // 2026-08-14 리뷰 지적 — `show_body`가 부모의 `min_rect`를 넓히지 않으면
    // `ScrollArea`는 내용 높이를 0으로 재고, 넘친 부분이 스크롤 없이 잘리기만 한다.
    // 위 `본문이_바닥_버튼_자리를_넘지_않는다`는 고정 배치만 재므로 이 결함을 잡지 못한다
    let ctx = egui::Context::default();
    let mut settings = AppSettings::default();
    let mut 내용_높이 = 0.0;
    let _ = ctx.run_ui(Default::default(), |ui| {
        내용_높이 = egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let inner = ui.max_rect();
                show_body(ui, inner, &mut settings, no_fonts());
            })
            .content_size
            .y;
    });
    assert!(
        내용_높이 > 0.0,
        "스크롤 영역이 본문 높이를 {내용_높이}px로 재고 있다 — 넘쳐도 스크롤되지 않는다"
    );
}

#[test]
pub(super) fn 본문은_여섯_그룹을_쌓고_구분선_다섯을_긋는다() {
    // 그룹이 여섯이므로 그 사이 구분선은 다섯이다 — 그룹이 늘거나 줄면 여기서 드러난다
    let ctx = egui::Context::default();
    let mut settings = AppSettings::default();
    let output = ctx.run_ui(Default::default(), |ui| {
        let rect = ui.max_rect();
        show_body(ui, rect, &mut settings, no_fonts());
    });
    let lines = output
        .shapes
        .iter()
        .filter(|shape| matches!(shape.shape, egui::Shape::LineSegment { .. }))
        .count();
    assert_eq!(lines, 5, "여섯 그룹 사이 구분선은 다섯이어야 한다");
}

#[test]
pub(super) fn 원격_그룹은_세_줄이다() {
    // 자동 갱신 토글 · 갱신 주기 · **전송 재시도 횟수**(FR-37이 더한 줄)
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let ctx = egui::Context::default();
    let mut settings = AppSettings::default();
    let output = ctx.run_ui(Default::default(), |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            show_remote_group(ui, &mut settings);
        });
    });
    let 글 = 그린_글자(&output.shapes);
    for 문구 in ["원격 목록 자동 갱신", "갱신 주기", "전송 재시도 횟수"] {
        assert!(
            글.iter().any(|t| t.contains(문구)),
            "`{문구}` 줄이 없다: {글:?}"
        );
    }
    // 기본값 3이 지금 값으로 보여야 한다
    assert!(
        글.iter().any(|t| t == "3"),
        "고른 값이 보이지 않는다: {글:?}"
    );
}

#[test]
pub(super) fn 재시도_횟수는_자동_갱신을_꺼도_활성이다() {
    // 자동 갱신과 무관한 값이라 그 토글에 매이지 않는다 — `갱신 주기`와 다른 점이다
    let ctx = egui::Context::default();
    let mut 켬 = AppSettings::default();
    let mut 끔 = AppSettings {
        remote_auto_refresh: false,
        ..AppSettings::default()
    };
    let 글자수 = |settings: &mut AppSettings| {
        let output = ctx.run_ui(Default::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                show_remote_group(ui, settings);
            });
        });
        그린_글자(&output.shapes).len()
    };
    // 줄 수는 토글과 무관하게 같다(흐려질 뿐 사라지지 않는다)
    assert_eq!(글자수(&mut 켬), 글자수(&mut 끔));
}

#[test]
pub(super) fn 원격_그룹은_고르기_전까지_아무것도_바꾸지_않는다() {
    // 그리기만 하고 값을 건드리면 설정을 열어 보는 것만으로 저장이 돈다.
    // 팝업 항목까지 눌러 보는 시험은 이 레포의 다른 드롭다운에도 없다
    // (`Popup::menu`는 두 단계 상호작용이라 좌표 흉내가 성립하지 않는다 —
    //  `언어_그룹은_고르기_전까지_아무것도_바꾸지_않는다`와 같은 제약)
    let ctx = egui::Context::default();
    let mut settings = AppSettings::default();
    let mut outcome = SettingsOutcome::default();
    let _ = ctx.run_ui(Default::default(), |ui| {
        outcome = show_remote_group(ui, &mut settings);
    });
    assert!(!outcome.changed, "고르지도 않았는데 바뀌었다고 한다");
    assert_eq!(
        settings.transfer_retry_count,
        crate::app::settings::TRANSFER_RETRY_DEFAULT,
        "그리기만 했는데 재시도 횟수가 바뀌었다"
    );
    assert_eq!(
        settings.remote_refresh_secs,
        crate::app::settings::REMOTE_REFRESH_DEFAULT_SECS,
        "옆 줄의 값까지 흔들렸다"
    );
}

#[test]
pub(super) fn 범위_밖_값이_담겨_있어도_드롭다운이_그것을_보인다() {
    // Edge Case — 손으로 고친 설정 파일이 0이나 99를 담고 있으면 지금 값을 찾지 못해
    // 첫 항목으로 보인다. 죄어서 찾으므로 그 일이 없어야 한다
    let _guard = i18n::LanguageGuard::lock(LanguageSetting::Korean);
    let ctx = egui::Context::default();
    for (담긴_값, 보일_값) in [(0u32, "1"), (99, "10"), (7, "7")] {
        let mut settings = AppSettings {
            transfer_retry_count: 담긴_값,
            ..AppSettings::default()
        };
        let output = ctx.run_ui(Default::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                show_remote_group(ui, &mut settings);
            });
        });
        let 글 = 그린_글자(&output.shapes);
        assert!(
            글.iter().any(|t| t == 보일_값),
            "{담긴_값}이 담겼는데 `{보일_값}`이 보이지 않는다: {글:?}"
        );
    }
}

/// 그린 셰이프에서 글자만 거둔다
pub(super) fn 그린_글자(shapes: &[egui::epaint::ClippedShape]) -> Vec<String> {
    fn 모은다(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(text) => out.push(text.galley.text().to_owned()),
            egui::Shape::Vec(list) => {
                for inner in list {
                    모은다(inner, out);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in shapes {
        모은다(&clipped.shape, &mut out);
    }
    out
}

#[test]
pub(super) fn 파일_보기_토글을_누르면_값이_뒤집히고_저장을_알린다() {
    // 즉시 반영이 이 화면의 계약이다 — 누른 그 프레임에 값이 바뀌고 저장 신호가 서야 한다
    fn press(pos: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    // **그룹 하나만 떼어 그린다** — `show_body` 전체를 그리면 앞 그룹 셋의 높이에
    // 좌표가 딸려, 그 그룹의 줄 수가 바뀔 때마다 이 시험이 엉뚱한 자리를 누르게 된다
    let ctx = egui::Context::default();
    let mut settings = AppSettings::default();
    assert!(settings.show_extensions, "기본값이 바뀌었다");

    let mut outcome = SettingsOutcome::default();
    let _ = ctx.run_ui(Default::default(), |ui| {
        outcome = show_file_group(ui, &mut settings);
    });
    assert!(!outcome.changed, "누르지도 않았는데 바뀌었다고 한다");

    // 그룹의 첫 줄이 `파일 확장명` 토글이다
    let spot = egui::pos2(40.0, widgets::FORM_FIELD_HEIGHT / 2.0);
    for (time, event) in [(0.05, press(spot, true)), (0.10, press(spot, false))] {
        let input = egui::RawInput {
            time: Some(time),
            events: vec![event],
            ..Default::default()
        };
        let _ = ctx.run_ui(input, |ui| {
            outcome = show_file_group(ui, &mut settings);
        });
    }
    assert!(outcome.changed, "토글을 눌렀는데 저장 신호가 서지 않았다");
    assert!(
        !settings.show_extensions,
        "토글을 눌렀는데 값이 뒤집히지 않았다"
    );
    assert!(settings.show_hidden, "누르지 않은 토글까지 바뀌었다");
    assert!(!settings.show_system, "누르지 않은 토글까지 바뀌었다");

    // 셋째 줄이 `시스템 파일 표시` 토글이다 — 줄 사이 간격을 빼고 세면 줄 틈을 눌러
    // 아무 일도 일어나지 않는다(그때 이 시험은 "값이 안 바뀐다"로 실패한다)
    let mut 셋째줄 = egui::pos2(40.0, 0.0);
    let _ = ctx.run_ui(Default::default(), |ui| {
        let 줄높이 = widgets::FORM_FIELD_HEIGHT + ui.spacing().item_spacing.y;
        셋째줄.y = 2.0 * 줄높이 + widgets::FORM_FIELD_HEIGHT / 2.0;
        outcome = show_file_group(ui, &mut settings);
    });
    for (time, event) in [(0.15, press(셋째줄, true)), (0.20, press(셋째줄, false))] {
        let input = egui::RawInput {
            time: Some(time),
            events: vec![event],
            ..Default::default()
        };
        let _ = ctx.run_ui(input, |ui| {
            outcome = show_file_group(ui, &mut settings);
        });
    }
    assert!(settings.show_system, "시스템 토글을 눌렀는데 켜지지 않았다");
    assert!(settings.show_hidden, "숨김 토글까지 함께 바뀌었다");
    assert!(!settings.show_extensions, "확장명 토글까지 함께 바뀌었다");
}

#[test]
pub(super) fn 언어_그룹은_고르기_전까지_아무것도_바꾸지_않는다() {
    // 그리기만 하고 값을 건드리면 설정을 열어 보는 것만으로 저장이 돈다.
    // 팝업 항목까지 눌러 보는 시험은 이 레포의 다른 드롭다운에도 없다
    // (`Popup::menu`는 두 단계 상호작용이라 좌표 흉내가 성립하지 않는다)
    let _guard = i18n::LanguageGuard::lock(LanguageSetting::Korean);
    let ctx = egui::Context::default();
    let mut settings = AppSettings::default();
    let mut outcome = SettingsOutcome::default();
    let _ = ctx.run_ui(Default::default(), |ui| {
        outcome = show_language_group(ui, &mut settings);
    });
    assert!(!outcome.changed, "고르지도 않았는데 바뀌었다고 한다");
    assert!(!outcome.language_changed, "언어 반영 신호가 먼저 섰다");
    assert_eq!(settings.language, LanguageSetting::System, "값이 바뀌었다");
}

#[test]
pub(super) fn 트레이_토글을_누르면_값이_뒤집힌다() {
    // FR-50 — 이 토글이 없으면 트레이 기능을 켤 방법이 없다
    fn press(pos: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    let ctx = egui::Context::default();
    let mut settings = AppSettings::default();
    assert!(!settings.tray_on_close, "기본값이 바뀌었다");

    // 첫 프레임에 토글을 등록해 둔다 — egui는 지난 프레임의 배치로 눌린 곳을 가린다
    let mut outcome = SettingsOutcome::default();
    let _ = ctx.run_ui(Default::default(), |ui| {
        outcome = show_exit_group(ui, &mut settings);
    });
    assert!(!outcome.changed, "누르지도 않았는데 바뀌었다고 한다");

    let spot = egui::pos2(40.0, widgets::FORM_FIELD_HEIGHT / 2.0);
    for (time, event) in [(0.05, press(spot, true)), (0.10, press(spot, false))] {
        let input = egui::RawInput {
            time: Some(time),
            events: vec![event],
            ..Default::default()
        };
        let _ = ctx.run_ui(input, |ui| {
            outcome = show_exit_group(ui, &mut settings);
        });
    }
    assert!(outcome.changed, "토글을 눌렀는데 저장 신호가 서지 않았다");
    assert!(
        settings.tray_on_close,
        "토글을 눌렀는데 값이 뒤집히지 않았다"
    );
}
