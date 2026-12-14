use super::*;
use eframe::egui;

#[test]
pub(super) fn 문구는_인벤토리_원문_그대로다() {
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    // 인벤토리 #53·#57
    assert_eq!(crate::i18n::status_queue(), "전송 큐");
    // 캐럿은 **아이콘 글꼴의 것**이어야 한다 — 원본 기호(U+25B2·U+25BC)를 그대로 쓰면
    // 이 앱 글꼴에 없어 두부가 된다 (프로젝트 규약)
    assert!(widgets::is_icon_font(CARET_OPEN) && widgets::is_icon_font(CARET_CLOSED));
    assert_ne!(CARET_OPEN, CARET_CLOSED, "여닫힘이 같은 글리프다");
    assert_eq!(crate::i18n::dynamic::status_failed_count(2), "실패 2건");
}

#[test]
pub(super) fn 지금_옮기는_파일은_하나만_보인다() {
    // 인벤토리 #56 — 한 줄에 여럿을 늘어놓으면 어느 것도 읽히지 않는다
    assert_eq!(format_current(&TransferQueue::new()), "");
    let queue = queue_with(&[
        TransferState::Active {
            sent: 620,
            speed: 100,
        },
        TransferState::Active {
            sent: 100,
            speed: 100,
        },
    ]);
    // 방향 표시는 아이콘 글꼴의 것이다 — 글리프를 적어 두면 규약이 바뀔 때 여기가 먼저 깨진다
    assert_eq!(
        format_current(&queue),
        format!("{} app.bundle0.js — 62%", egui_phosphor::regular::ARROW_UP)
    );
}

#[test]
pub(super) fn 캐럿이_도크_상태를_따라간다() {
    // Acceptance ③ — 닫힘 `▲`, 열림 `▼`
    let ctx = egui::Context::default();
    // 캐럿은 "아래 도크가 열려 있다"는 뜻이다 — 어느 화면을 보고 있든 같다(원본 `:1034`)
    for (panel, queue_caret) in [
        (None, CARET_CLOSED),
        (Some(crate::ui::dock::DockPanel::Queue), CARET_OPEN),
        (Some(crate::ui::dock::DockPanel::Log), CARET_OPEN),
    ] {
        let dock = DockState {
            panel,
            ..DockState::default()
        };
        // 그리기 자체가 도는지와 함께, 캐럿 판정 규칙을 그대로 확인한다
        let queue = TransferQueue::new();
        let view = StatusView {
            queue: &queue,
            expanding: 0,
            notice: None,
        };
        let _ = ctx.run_ui(Default::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let rect = egui::Rect::from_min_size(ui.max_rect().min, egui::vec2(1200.0, HEIGHT));
                show_status_bar(ui, rect, &dock, &view);
            });
        });
        assert_eq!(
            if dock.is_open() {
                CARET_OPEN
            } else {
                CARET_CLOSED
            },
            queue_caret
        );
    }
}

#[test]
pub(super) fn 실패가_있을_때만_알약이_자리를_차지한다() {
    // Acceptance ② — 그리기 경로가 도는지와 건수 판정을 함께 본다
    let clean = queue_with(&[TransferState::Done]);
    assert_eq!(clean.count(crate::remote::queue::QueueFilter::Error), 0);
    let failed = queue_with(&[TransferState::Error {
        message: "550 권한 거부".to_owned(),
    }]);
    assert_eq!(failed.count(crate::remote::queue::QueueFilter::Error), 1);

    let ctx = egui::Context::default();
    for queue in [clean, failed] {
        let view = StatusView {
            queue: &queue,
            expanding: 0,
            notice: None,
        };
        let _ = ctx.run_ui(Default::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let rect = egui::Rect::from_min_size(ui.max_rect().min, egui::vec2(900.0, HEIGHT));
                show_status_bar(ui, rect, &DockState::default(), &view);
            });
        });
    }
}

#[test]
pub(super) fn 실패_사유가_있으면_진행_문구_대신_그것이_보인다() {
    // Acceptance ④ — 파일 작업 실패 사유가 상태 줄에 남는다 (FR-39·D22)
    let queue = queue_with(&[TransferState::Active { sent: 50, speed: 0 }]);
    let plain = StatusView {
        queue: &queue,
        expanding: 0,
        notice: None,
    };
    let (text, color) = status_message(&plain);
    assert_eq!(color, theme::HEADER_TEXT);
    assert!(
        text.contains(egui_phosphor::regular::ARROW_UP)
            || text.contains(egui_phosphor::regular::ARROW_DOWN),
        "진행 문구: {text}"
    );

    let notice =
        "권한 바꾸기 실패 — 서버가 'SITE CHMOD'을(를) 지원하지 않습니다 — 500 Unknown command";
    let failed = StatusView {
        queue: &queue,
        expanding: 0,
        notice: Some(notice),
    };
    let (text, color) = status_message(&failed);
    assert_eq!(text, notice, "전송이 도는 중에도 실패 사유가 먼저다");
    assert_eq!(color, theme::ERROR, "실패인지 색으로도 구분돼야 한다");
}

#[test]
pub(super) fn 펼치는_중에는_그_사실을_먼저_알린다() {
    // F-7 리뷰 M1 (T22 Edge Case) — 큐가 채워지기 전까지 화면에 아무 표시가 없으면
    // 사용자는 아무 일도 안 일어난 줄 알고 다시 끈다
    let queue = TransferQueue::new();
    let view = StatusView {
        queue: &queue,
        expanding: 3,
        notice: None,
    };
    let (text, color) = status_message(&view);
    assert_eq!(text, "펼치는 중…", "건수는 묶음 수라 적지 않는다");
    assert_eq!(color, theme::TEXT_MUTED);

    // 다 펼치면 사라진다
    let done = StatusView {
        expanding: 0,
        ..view
    };
    assert_eq!(status_message(&done).0, "");

    // 실패 사유가 있으면 그것이 먼저다 — 급한 쪽이 앞선다
    let queue2 = TransferQueue::new();
    let failed = StatusView {
        queue: &queue2,
        expanding: 3,
        notice: Some("삭제 실패 — 550"),
    };
    assert_eq!(status_message(&failed).0, "삭제 실패 — 550");
}
