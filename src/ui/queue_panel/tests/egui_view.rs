use super::*;
use eframe::egui;

/// 머리글에 실제로 그려진 문구를 차례대로 모은다 — 끌기 제스처를 재현하지 않고도
/// 「무엇이 어느 차례로 섰는가」는 이렇게 잴 수 있다 (plan T4 `[면제 ④]`)
#[cfg(test)]
pub(super) fn 머리글_문구들(columns: &mut QueueColumns, filter: QueueFilter) -> Vec<String> {
    let kinds = columns.visible(filter);
    let widths: Vec<f32> = kinds.iter().map(|k| k.default_width()).collect();
    let ctx = egui::Context::default();
    let output = ctx.run_ui(Default::default(), |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            let rect = egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(widths.iter().sum(), HEADER_HEIGHT),
            );
            show_header(ui, rect, &kinds, &widths, columns, filter);
        });
    });
    let mut 문구 = Vec::new();
    for clipped in &output.shapes {
        if let egui::Shape::Text(text) = &clipped.shape {
            문구.push((text.pos.x, text.galley.text().to_owned()));
        }
    }
    문구.sort_by(|a, b| a.0.total_cmp(&b.0));
    문구.into_iter().map(|(_, t)| t).collect()
}

#[test]
pub(super) fn 큐_화면이_끈_열을_그리지_않는다() {
    // **T4-4의 배선을 잡는 자리다** — `show_queue`가 `columns_for`가 아니라
    // `state.columns.visible(filter)`를 쓰는지를 잰다. 앞의 셰이프 시험 둘은
    // `show_header`를 **직접** 부르므로 이 배선을 지나지 않고, `show_queue`를 부르는
    // 다른 시험들은 전부 기본 배치로 돌아 두 함수의 결과가 같아 아무것도 가르지 못한다
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let (queue, sites, _first, _) = queue_with_two_sites();
    let view = DockView {
        connected: &[],
        queue: &queue,
        failed: &[],
    };
    let 머리글_문구 = |state: &mut DockState| {
        let ctx = egui::Context::default();
        let output = ctx.run_ui(Default::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let rect = egui::Rect::from_min_size(ui.max_rect().min, egui::vec2(1200.0, 300.0));
                show_queue(ui, rect, state, &view, &sites, None, 3);
            });
        });
        let mut 문구 = Vec::new();
        for clipped in &output.shapes {
            if let egui::Shape::Text(text) = &clipped.shape {
                문구.push(text.galley.text().to_owned());
            }
        }
        문구
    };

    let mut state = DockState {
        panel: Some(crate::ui::dock::DockPanel::Queue),
        ..DockState::default()
    };
    assert!(
        머리글_문구(&mut state).iter().any(|t| t == "서버"),
        "끄기 전에는 서버 머리글이 있어야 한다 — 이 시험이 아무것도 보지 않는다"
    );

    state
        .columns
        .toggle(QueueFilter::All, QueueColumnKind::Server);
    assert!(
        !머리글_문구(&mut state).iter().any(|t| t == "서버"),
        "끈 열이 큐 화면에 그대로 그려진다 — `show_queue`가 `visible`을 쓰지 않는다"
    );
}

#[test]
pub(super) fn 끈_열의_머리글은_그려지지_않는다() {
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let mut columns = QueueColumns::default();
    assert!(
        머리글_문구들(&mut columns, QueueFilter::All).contains(&"서버".to_owned()),
        "끄기 전에는 서버 열이 그려져야 한다 — 이 시험이 아무것도 보지 않는다"
    );
    columns.toggle(QueueFilter::All, QueueColumnKind::Server);
    assert!(
        !머리글_문구들(&mut columns, QueueFilter::All).contains(&"서버".to_owned()),
        "끈 열의 머리글이 그대로 그려진다 — `show_header`가 받은 목록을 그리지 않는다"
    );
}

#[test]
pub(super) fn 바꾼_차례대로_머리글이_선다() {
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let mut columns = QueueColumns::default();
    let 원래 = 머리글_문구들(&mut columns, QueueFilter::All);
    assert_eq!(원래[0], "방향");

    // `상태`(마지막)를 맨 앞으로 옮긴다
    let 마지막 = columns.visible(QueueFilter::All).len() - 1;
    columns.reorder(QueueFilter::All, 마지막, 0);
    let 바뀐 = 머리글_문구들(&mut columns, QueueFilter::All);
    assert_eq!(바뀐[0], "상태", "바꾼 차례가 머리글에 닿지 않았다");
    assert_eq!(바뀐.len(), 원래.len(), "열이 사라지거나 늘었다");
}

#[test]
pub(super) fn 머리글_열_경계마다_구분선이_선다() {
    // 2026-08-18 사용자 보고 — 선이 없어 어디를 끌어야 할지 알 수 없었다.
    // 파일 목록(`list_details`)과 같은 규칙이라 같은 방식으로 잰다
    let widths = [34.0f32, 280.0, 300.0, 120.0, 84.0, 118.0, 150.0];
    let mut columns = QueueColumns::default();
    let ctx = egui::Context::default();
    let output = ctx.run_ui(Default::default(), |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            let rect = egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(widths.iter().sum(), HEADER_HEIGHT),
            );
            show_header(
                ui,
                rect,
                columns_for(QueueFilter::All),
                &widths,
                &mut columns,
                QueueFilter::All,
            );
        });
    });
    let mut 세로선 = Vec::new();
    for clipped in &output.shapes {
        if let egui::Shape::LineSegment { points, stroke } = &clipped.shape
            && (points[0].x - points[1].x).abs() < 0.01
            && stroke.color == theme::BORDER_SUBTLE
        {
            세로선.push(points[0].x);
        }
    }
    // 일곱 열이면 선은 여섯이다 — **마지막 열의 오른쪽 끝에는 긋지 않는다**
    let mut 기대 = Vec::new();
    let mut acc = 0.0;
    for width in &widths[..widths.len() - 1] {
        acc += width;
        기대.push(acc);
    }
    assert_eq!(세로선, 기대);

    // 끌고 있지 않으면 강조선(가이드)은 없다 — 그 선은 행을 다 그린 뒤 호출부가 긋는다
    assert!(
        !output.shapes.iter().any(|clipped| matches!(
            &clipped.shape,
            egui::Shape::LineSegment { stroke, .. } if stroke.color == theme::ACCENT
        )),
        "끌지 않았는데 가이드가 그려졌다"
    );
}

#[test]
pub(super) fn 실패_탭의_이유_칸에_서버_사유가_그대로_적힌다() {
    // 종전에는 그 사유가 `상태` 열에 있었다 — 열이 옮겨져도 문구는 서버가 준 원문 그대로다
    let ctx = egui::Context::default();
    let mut sites = SiteStore::new();
    let site = sites.add("웹서버");
    let mut queue = TransferQueue::new();
    let id = queue.enqueue(
        site,
        TransferDirection::Upload,
        PathBuf::from(r"C:\보고서.txt"),
        RemotePath::new("/pub/보고서.txt"),
        100,
    );
    queue.update(
        id,
        TransferState::Error {
            message: "550 권한이 없습니다".to_owned(),
        },
    );
    let item = queue.get(id).expect("항목");

    let output = ctx.run_ui(Default::default(), |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            let at = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(400.0, 24.0));
            draw_cell(ui, QueueColumnKind::Reason, at, item, &sites, None, 3);
        });
    });
    let 글 = 셰이프_글자(&output.shapes);
    assert!(
        글.iter().any(|text| text.contains("550 권한이 없습니다")),
        "이유 칸에 서버 사유가 없다: {글:?}"
    );
}

/// 그린 셰이프에서 글자만 거둔다 (이 파일의 다른 시험과 같은 방식)
pub(super) fn 셰이프_글자(shapes: &[egui::epaint::ClippedShape]) -> Vec<String> {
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
pub(super) fn 상태_문구와_색이_상태별로_갈린다() {
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    // Acceptance ⑦ (인벤토리 #45~#48)
    let 항목 = |state| {
        let mut queue = TransferQueue::new();
        let mut sites = SiteStore::new();
        let site = sites.add("웹서버");
        let id = queue.enqueue(
            site,
            TransferDirection::Upload,
            PathBuf::from(r"C:.txt"),
            RemotePath::new("/a.txt"),
            100,
        );
        queue.update(id, state);
        (queue, id)
    };
    let 문구 = |state| {
        let (queue, id) = 항목(state);
        let item = queue.get(id).expect("항목").clone();
        state_text(&item, 3)
    };

    let (text, color) = 문구(TransferState::Wait);
    assert_eq!(text, "대기 중");
    assert_eq!(color, theme::TEXT_MUTED);

    let (text, color) = 문구(TransferState::Active {
        sent: 10,
        speed: 13_002_342,
    });
    assert_eq!(text, "전송 중 · 12.4 MB/s");
    assert_eq!(color, theme::ACCENT);

    // 속도를 아직 못 쟀으면 군더더기를 붙이지 않는다
    let (text, _) = 문구(TransferState::Active { sent: 0, speed: 0 });
    assert_eq!(text, "전송 중");

    let (text, color) = 문구(TransferState::Done);
    assert_eq!(text, "완료");
    assert_eq!(color, theme::OK_TEXT);

    // 실패는 서버가 준 사유를 그대로 보인다
    let (text, color) = 문구(TransferState::Error {
        message: "550 권한 거부".to_owned(),
    });
    assert_eq!(text, "550 권한 거부");
    assert_eq!(color, theme::ERROR);
}

#[test]
pub(super) fn 자동_재시도로_다시_도는_항목은_회차를_보인다() {
    // FR-37 — 붙이지 않으면 사용자는 같은 전송이 왜 두 번 도는지 알 수 없다
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let mut queue = TransferQueue::new();
    let mut sites = SiteStore::new();
    let site = sites.add("웹서버");
    let id = queue.enqueue(
        site,
        TransferDirection::Upload,
        PathBuf::from(r"C:.txt"),
        RemotePath::new("/a.txt"),
        100,
    );
    queue.update(
        id,
        TransferState::Error {
            message: "550 실패".to_owned(),
        },
    );
    // 자동으로 한 번 되걸렸다
    assert!(queue.retry_automatically(id, 3, 0.0));
    let item = queue.get(id).expect("항목").clone();
    let (text, _) = state_text(&item, 3);
    assert_eq!(text, "대기 중 · 재시도 1/3");

    // 다시 도는 중에도 회차가 남는다
    queue.update(id, TransferState::Active { sent: 0, speed: 0 });
    let item = queue.get(id).expect("항목").clone();
    let (text, _) = state_text(&item, 3);
    assert_eq!(text, "전송 중 · 재시도 1/3");

    // **끝나면 회차를 적지 않는다** — 완료·실패는 그 자체가 결과다
    queue.update(id, TransferState::Done);
    let item = queue.get(id).expect("항목").clone();
    assert_eq!(state_text(&item, 3).0, "완료");
}

#[test]
pub(super) fn 진행_막대_색이_상태별로_갈린다() {
    // Acceptance ⑦ (`:701`)
    assert_eq!(bar_color(&TransferState::Wait), theme::ACCENT);
    assert_eq!(bar_color(&TransferState::Done), theme::OK_BAR);
    assert_eq!(
        bar_color(&TransferState::Error {
            message: String::new()
        }),
        theme::ERROR
    );
}

#[test]
pub(super) fn 연결별_탭의_점은_실패한_사이트만_빨강이다() {
    // spec 리뷰 M1 — 연결 객체의 유무로 가르면 **실패한 사이트가 초록**으로 뒤집힌다.
    // 원본은 `phase === "error"`일 때만 빨강이고 그 밖은 전부 초록이다 (`:728`)
    assert_eq!(site_dot_color(&[SiteId(1)], SiteId(1)), theme::ERROR);
    assert_eq!(site_dot_color(&[SiteId(1)], SiteId(2)), theme::OK_DOT);
    assert_eq!(site_dot_color(&[], SiteId(1)), theme::OK_DOT);
}

/// 큐 표를 여러 프레임 그리며 입력을 먹인다 — 마지막 프레임의 **채운 사각형**을
/// `(자리, 색)`으로 모은다.
///
/// egui의 상호작용은 **직전 프레임의 위젯 자리**로 판정하므로 자리 잡기 프레임이 먼저
/// 필요하고, 클릭은 누름과 뗌이 갈라진 두 프레임으로 만들어야 `clicked()`가 선다
pub(super) fn draw_queue_frames(
    state: &mut DockState,
    view: &DockView<'_>,
    sites: &SiteStore,
    inputs: Vec<Vec<egui::Event>>,
) -> Vec<(egui::Rect, egui::Color32)> {
    let ctx = egui::Context::default();
    let mut shapes = Vec::new();
    let mut time = 0.0;
    for events in inputs {
        time += 0.1;
        let input = egui::RawInput {
            time: Some(time),
            events,
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let rect = egui::Rect::from_min_size(ui.max_rect().min, egui::vec2(1200.0, 300.0));
                show_queue(ui, rect, state, view, sites, None, 3);
            });
        });
        shapes.clear();
        for clipped in &output.shapes {
            if let egui::Shape::Rect(rect) = &clipped.shape {
                shapes.push((rect.rect, rect.fill));
            }
        }
    }
    shapes
}

/// 왼쪽 버튼 누름·뗌 — 자리 잡기 · 누름 · 뗌 세 프레임으로 나눈다
pub(super) fn 클릭(at: egui::Pos2, modifiers: egui::Modifiers) -> Vec<Vec<egui::Event>> {
    vec![
        vec![egui::Event::PointerMoved(at)],
        vec![egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers,
        }],
        vec![egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers,
        }],
    ]
}

/// 첫 행의 한가운데 — 연결별 탭 줄과 머리글 아래 첫 줄이다
pub(super) fn 첫_행_자리() -> egui::Pos2 {
    egui::pos2(40.0, SITE_ROW_HEIGHT + HEADER_HEIGHT + ROW_HEIGHT / 2.0)
}

pub(super) fn 선택색() -> egui::Color32 {
    egui::Context::default()
        .style_of(egui::Theme::Dark)
        .visuals
        .selection
        .bg_fill
}

pub(super) fn 선택색_사각형(shapes: &[(egui::Rect, egui::Color32)]) -> usize {
    let 색 = 선택색();
    shapes.iter().filter(|(_, fill)| *fill == 색).count()
}

#[test]
pub(super) fn 행을_클릭하면_선택_배경이_칠해진다() {
    // Acceptance ① — 클릭 전에는 그 색이 0개, 클릭 뒤 1개.
    // 색은 파일 목록과 같은 `visuals().selection.bg_fill`이며, 큐 표가 칠하는 다른 색
    // (얼룩 #252525·hover #2E2E2E·진행률 바)과 값이 겹치지 않는다
    let (queue, sites, first, _) = queue_with_two_sites();
    let view = DockView {
        connected: &[],
        queue: &queue,
        failed: &[first],
    };

    let mut state = 큐_상태();
    let 그대로 = draw_queue_frames(&mut state, &view, &sites, vec![vec![], vec![]]);
    assert_eq!(
        선택색_사각형(&그대로),
        0,
        "고르기 전인데 선택 배경이 그려졌다"
    );
    assert!(state.queue_selection.is_empty());

    let mut state = 큐_상태();
    let 누른뒤 = draw_queue_frames(
        &mut state,
        &view,
        &sites,
        [
            vec![vec![]],
            클릭(첫_행_자리(), egui::Modifiers::NONE),
            vec![vec![]],
        ]
        .concat(),
    );
    assert_eq!(
        state.queue_selection.len(),
        1,
        "클릭이 선택을 만들지 않았다"
    );
    assert_eq!(선택색_사각형(&누른뒤), 1, "고른 행에 선택 배경이 없다");
}

#[test]
pub(super) fn 선택이_hover를_이긴다() {
    // Acceptance ③ — 고른 행에 마우스를 올려도 칠해지는 것은 선택색이다
    // (파일 목록의 차례와 같다: 얼룩 → 선택 → hover)
    let (queue, sites, first, _) = queue_with_two_sites();
    let view = DockView {
        connected: &[],
        queue: &queue,
        failed: &[first],
    };
    let mut state = 큐_상태();
    let 자리 = 첫_행_자리();
    // 클릭한 자리에 마우스를 그대로 둔다 — hover와 선택이 같은 행에 겹친다
    let shapes = draw_queue_frames(
        &mut state,
        &view,
        &sites,
        [
            vec![vec![]],
            클릭(자리, egui::Modifiers::NONE),
            vec![vec![]],
        ]
        .concat(),
    );
    assert_eq!(
        state.queue_selection.len(),
        1,
        "시험 자체가 성립하지 않았다"
    );
    assert_eq!(선택색_사각형(&shapes), 1);
    assert!(
        !shapes
            .iter()
            .any(|(rect, fill)| *fill == theme::ROW_HOT && rect.contains(자리)),
        "고른 행이 hover 색으로 덮였다"
    );
}

#[test]
pub(super) fn 클릭은_단독_ctrl은_토글_shift는_범위다() {
    // Acceptance ② — 파일 목록(`ui::file_list`의 `select`)과 같은 규칙
    let (queue, _, _, _) = queue_with_two_sites();
    let items = visible_items(&queue, QueueFilter::All, None);
    let ids: Vec<TransferId> = items.iter().map(|item| item.id).collect();
    let 빈것 = HashSet::new();

    // 맨클릭 — 단독 선택, 기준점은 그 자리
    let (단독, 기준) = select_rows(&빈것, None, &items, 1, egui::Modifiers::NONE);
    assert_eq!(단독, std::iter::once(ids[1]).collect::<HashSet<_>>());
    assert_eq!(기준, Some(ids[1]));

    // Ctrl — 없으면 더한다
    let ctrl = egui::Modifiers {
        ctrl: true,
        ..Default::default()
    };
    let (더한것, _) = select_rows(&단독, 기준, &items, 3, ctrl);
    assert_eq!(더한것.len(), 2);
    assert!(더한것.contains(&ids[1]) && 더한것.contains(&ids[3]));
    // Ctrl — 있으면 뺀다
    let (뺀것, _) = select_rows(&더한것, Some(ids[3]), &items, 1, ctrl);
    assert_eq!(뺀것, std::iter::once(ids[3]).collect::<HashSet<_>>());

    // Shift — 기준점부터 범위
    let shift = egui::Modifiers {
        shift: true,
        ..Default::default()
    };
    let (범위, 기준그대로) = select_rows(&단독, Some(ids[1]), &items, 3, shift);
    assert_eq!(범위.len(), 3, "1~3 세 줄이 잡혀야 한다");
    assert!(범위.contains(&ids[1]) && 범위.contains(&ids[2]) && 범위.contains(&ids[3]));
    assert_eq!(
        기준그대로,
        Some(ids[1]),
        "범위 선택은 기준점을 옮기지 않는다"
    );

    // Shift — 기준점이 없으면 단독으로 떨어진다
    let (기준없음, _) = select_rows(&빈것, None, &items, 2, shift);
    assert_eq!(기준없음, std::iter::once(ids[2]).collect::<HashSet<_>>());
}

#[test]
pub(super) fn 연결별_탭을_바꾸면_선택이_빈다() {
    // Acceptance ④(연결별 탭) — 보이는 목록이 통째로 갈리므로 고른 것을 남기지 않는다
    let (queue, sites, first, second) = queue_with_two_sites();
    let view = DockView {
        connected: &[first, second],
        queue: &queue,
        failed: &[],
    };
    let 고른것: HashSet<TransferId> = visible_items(&queue, QueueFilter::All, Some(first))
        .iter()
        .map(|item| item.id)
        .collect();
    assert!(!고른것.is_empty(), "시험 자체가 성립하지 않았다");

    let mut state = DockState {
        panel: Some(crate::ui::dock::DockPanel::Queue),
        site: Some(first),
        queue_selection: 고른것.clone(),
        queue_anchor: 고른것.iter().next().copied(),
        ..DockState::default()
    };
    // 첫 연결별 탭(`전체`)을 누른다
    let 전체_탭 = egui::pos2(SITE_ROW_PAD_X + 20.0, SITE_ROW_HEIGHT / 2.0);
    let _ = draw_queue_frames(
        &mut state,
        &view,
        &sites,
        [
            vec![vec![]],
            클릭(전체_탭, egui::Modifiers::NONE),
            vec![vec![]],
        ]
        .concat(),
    );
    assert_eq!(state.site, None, "연결별 탭 클릭이 먹지 않았다");
    assert!(
        state.queue_selection.is_empty(),
        "연결별 탭을 바꿨는데 고른 것이 남았다"
    );
    assert_eq!(state.queue_anchor, None);
}

#[test]
pub(super) fn 메뉴_조작은_고른_것_전부를_싣는다() {
    // Acceptance ① — 여러 줄을 골라 놓고 `다시 시도`를 누르면 고른 것 전부가 대상이다.
    // 메뉴를 실제로 열어 항목을 누르고, 돌아온 `QueueAction`이 무엇을 실었는지 본다
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let (mut queue, sites, first, _) = queue_with_two_sites();
    // 앞의 셋을 실패로 만든다 — `다시 시도`가 서려면 다시 걸 것이어야 한다
    let 실패한것: Vec<TransferId> = visible_items(&queue, QueueFilter::All, None)
        .iter()
        .take(3)
        .map(|item| item.id)
        .collect();
    for id in &실패한것 {
        queue.update(
            *id,
            TransferState::Error {
                message: "550".to_owned(),
            },
        );
    }
    let view = DockView {
        connected: &[],
        queue: &queue,
        failed: &[first],
    };
    let 고른것: HashSet<TransferId> = 실패한것.iter().copied().collect();
    let mut state = DockState {
        panel: Some(crate::ui::dock::DockPanel::Queue),
        queue_selection: 고른것.clone(),
        queue_anchor: Some(실패한것[0]),
        ..DockState::default()
    };
    let 골라진것 = 메뉴에서_고른다(&mut state, &view, &sites, crate::i18n::queue_retry());
    assert_eq!(
        골라진것,
        Some(QueueAction::Retry(실패한것.clone())),
        "고른 것 전부가 아니라 다른 것이 실렸다"
    );
}

/// 첫 행을 우클릭해 메뉴를 띄우고 그 문구의 항목을 누른다 — 돌아온 조작을 준다.
///
/// 메뉴는 우클릭한 **그 프레임에 바로** 뜨므로, 항목 자리는 그려진 글자에서 찾는다
pub(super) fn 메뉴에서_고른다(
    state: &mut DockState,
    view: &DockView<'_>,
    sites: &SiteStore,
    문구: &str,
) -> Option<QueueAction> {
    let ctx = egui::Context::default();
    let mut time = 0.0;
    let mut 골라진것 = None;
    let mut 항목_자리 = None;
    let 첫행 = 첫_행_자리();
    // 자리 잡기 → 우클릭(누름·뗌) → 메뉴가 뜬 프레임에서 항목 자리를 잰다 →
    // 그 자리로 옮겨 왼쪽 버튼 누름·뗌
    let mut frames: Vec<Vec<egui::Event>> = vec![vec![]];
    frames.extend(우클릭(첫행));
    frames.push(vec![]);
    for events in frames {
        time += 0.1;
        let output = 한_프레임(&ctx, state, view, sites, time, events, &mut 골라진것);
        if 항목_자리.is_none() {
            항목_자리 = 글자_자리(&output, 문구);
        }
    }
    let at = 항목_자리.unwrap_or_else(|| panic!("메뉴에서 `{문구}`를 찾지 못했다"));
    let mut frames: Vec<Vec<egui::Event>> = vec![vec![egui::Event::PointerMoved(at)]];
    frames.extend([
        vec![egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }],
        vec![egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    ]);
    for events in frames {
        time += 0.1;
        let _ = 한_프레임(&ctx, state, view, sites, time, events, &mut 골라진것);
    }
    골라진것
}

pub(super) fn 한_프레임(
    ctx: &egui::Context,
    state: &mut DockState,
    view: &DockView<'_>,
    sites: &SiteStore,
    time: f64,
    events: Vec<egui::Event>,
    골라진것: &mut Option<QueueAction>,
) -> egui::FullOutput {
    let input = egui::RawInput {
        time: Some(time),
        events,
        ..Default::default()
    };
    ctx.run_ui(input, |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            let rect = egui::Rect::from_min_size(ui.max_rect().min, egui::vec2(1200.0, 300.0));
            if let Some(picked) = show_queue(ui, rect, state, view, sites, None, 3) {
                *골라진것 = Some(picked);
            }
        });
    })
}

/// 그 문구로 그려진 글자의 한가운데 — 메뉴 항목을 누를 자리다
pub(super) fn 글자_자리(output: &egui::FullOutput, 문구: &str) -> Option<egui::Pos2> {
    for clipped in &output.shapes {
        if let egui::Shape::Text(text) = &clipped.shape
            && text.galley.text() == 문구
        {
            return Some(egui::pos2(
                text.pos.x + text.galley.size().x / 2.0,
                text.pos.y + text.galley.size().y / 2.0,
            ));
        }
    }
    None
}

/// 오른쪽 버튼 누름·뗌 — 자리 잡기 · 누름 · 뗌 세 프레임
pub(super) fn 우클릭(at: egui::Pos2) -> Vec<Vec<egui::Event>> {
    vec![
        vec![egui::Event::PointerMoved(at)],
        vec![egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Secondary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }],
        vec![egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Secondary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    ]
}

#[test]
pub(super) fn 선택_밖의_행을_우클릭하면_그_행만_고른다() {
    // 파일 목록과 같은 규칙 (`ui::list_details` — 선택 밖 행 우클릭은 단독 선택 후 메뉴).
    // **선택 안의 행을 우클릭하면 고른 것을 건드리지 않는다** — 여럿을 골라 놓고 메뉴를
    // 여는 길이 막히면 안 된다
    let (queue, sites, first, _) = queue_with_two_sites();
    let view = DockView {
        connected: &[],
        queue: &queue,
        failed: &[first],
    };
    let items = visible_items(&queue, QueueFilter::All, None);
    let ids: Vec<TransferId> = items.iter().map(|item| item.id).collect();

    // 둘째·셋째 행을 골라 둔 채 **첫 행**(선택 밖)을 우클릭한다
    let mut state = DockState {
        panel: Some(crate::ui::dock::DockPanel::Queue),
        queue_selection: [ids[1], ids[2]].into_iter().collect(),
        queue_anchor: Some(ids[1]),
        ..DockState::default()
    };
    let _ = draw_queue_frames(
        &mut state,
        &view,
        &sites,
        [vec![vec![]], 우클릭(첫_행_자리()), vec![vec![]]].concat(),
    );
    assert_eq!(
        state.queue_selection,
        std::iter::once(ids[0]).collect::<HashSet<_>>(),
        "선택 밖 행을 우클릭했는데 그 행이 단독으로 잡히지 않았다"
    );
    assert_eq!(state.queue_anchor, Some(ids[0]));

    // 이미 고른 행을 우클릭하면 그대로다
    let 고른것: HashSet<TransferId> = [ids[0], ids[1]].into_iter().collect();
    let mut state = DockState {
        panel: Some(crate::ui::dock::DockPanel::Queue),
        queue_selection: 고른것.clone(),
        queue_anchor: Some(ids[1]),
        ..DockState::default()
    };
    let _ = draw_queue_frames(
        &mut state,
        &view,
        &sites,
        [vec![vec![]], 우클릭(첫_행_자리()), vec![vec![]]].concat(),
    );
    assert_eq!(
        state.queue_selection, 고른것,
        "이미 고른 행을 우클릭했는데 선택이 줄었다"
    );
    assert_eq!(state.queue_anchor, Some(ids[1]), "기준점이 함께 옮겨졌다");
}

#[test]
pub(super) fn 같은_연결별_탭을_다시_눌러도_선택은_남는다() {
    // Acceptance ④의 짝 — 대입이 「누를 때」가 아니라 「바뀔 때」임을 못 박는다.
    // 견주지 않으면 같은 탭 재클릭만으로 고른 것이 사라진다
    let (queue, sites, first, second) = queue_with_two_sites();
    let view = DockView {
        connected: &[first, second],
        queue: &queue,
        failed: &[],
    };
    let 고른것: HashSet<TransferId> = visible_items(&queue, QueueFilter::All, None)
        .iter()
        .map(|item| item.id)
        .collect();
    let mut state = DockState {
        panel: Some(crate::ui::dock::DockPanel::Queue),
        site: None,
        queue_selection: 고른것.clone(),
        queue_anchor: 고른것.iter().next().copied(),
        ..DockState::default()
    };
    // 이미 활성인 `전체` 탭을 다시 누른다
    let 전체_탭 = egui::pos2(SITE_ROW_PAD_X + 20.0, SITE_ROW_HEIGHT / 2.0);
    let _ = draw_queue_frames(
        &mut state,
        &view,
        &sites,
        [
            vec![vec![]],
            클릭(전체_탭, egui::Modifiers::NONE),
            vec![vec![]],
        ]
        .concat(),
    );
    assert_eq!(state.site, None);
    assert_eq!(
        state.queue_selection, 고른것,
        "같은 탭을 다시 눌렀는데 고른 것이 사라졌다"
    );
}

#[test]
pub(super) fn 표가_한_프레임을_그린다() {
    // 자리 계산이 뒤집힌 사각형·id 충돌 없이 도는지 본다 (Acceptance ⑧)
    let (queue, sites, first, _) = queue_with_two_sites();
    let ctx = egui::Context::default();
    let mut state = DockState {
        panel: Some(crate::ui::dock::DockPanel::Queue),
        ..DockState::default()
    };
    let view = DockView {
        connected: &[],
        queue: &queue,
        failed: &[first],
    };
    let _ = ctx.run_ui(Default::default(), |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            let rect = egui::Rect::from_min_size(ui.max_rect().min, egui::vec2(1200.0, 200.0));
            show_queue(ui, rect, &mut state, &view, &sites, None, 3);
        });
    });
    // 연결별 탭을 고르지 않았으면 `전체`가 그대로다
    assert_eq!(state.site, None);
}

#[test]
pub(super) fn 연결된_서버는_큐가_비어도_탭에_선다() {
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    // 사용자 보고(2026-08-05): 연결한 서버가 탭 줄에 없어 고를 수 없었다 —
    // 원본대로 **큐에 든 항목**에서만 이름을 모았기 때문이다
    let mut sites = SiteStore::new();
    let 연결된 = sites.add("web-prod");
    let 연결_없는 = sites.add("legacy");
    let queue = TransferQueue::new();
    let view = DockView {
        queue: &queue,
        failed: &[],
        connected: &[연결된],
    };
    let mut state = DockState::default();
    let ctx = egui::Context::default();
    let mut texts = Vec::new();
    let output = ctx.run_ui(Default::default(), |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            let rect =
                egui::Rect::from_min_size(ui.max_rect().min, egui::vec2(900.0, SITE_ROW_HEIGHT));
            show_site_tabs(ui, rect, &mut state, &view, &sites, true);
        });
    });
    for clipped in &output.shapes {
        if let egui::Shape::Text(text) = &clipped.shape {
            texts.push(text.galley.text().to_owned());
        }
    }
    assert!(
        texts.iter().any(|text| text.starts_with("web-prod")),
        "연결된 서버가 탭에 없다: {texts:?}"
    );
    assert!(
        texts
            .iter()
            .any(|text| text.starts_with(crate::i18n::queue_filter_all())),
        "`전체` 탭이 없다: {texts:?}"
    );
    // 연결도 없고 큐에도 없는 사이트는 서지 않는다 — 목록이 등록한 사이트 전부로 늘어나면
    // 지금 무엇에 붙어 있는지가 오히려 안 보인다
    let _ = 연결_없는;
    assert!(
        !texts.iter().any(|text| text.starts_with("legacy")),
        "연결도 전송도 없는 사이트가 탭에 섰다: {texts:?}"
    );
}

/// `이유` 열은 취소를 서버 사유와 갈라 적는다 — 취소는 서버가 준 문자열이 없다
#[test]
pub(super) fn 이유_열은_취소를_사용자_취소로_적는다() {
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let (취소, 취소색) = reason_text(&TransferState::Cancelled);
    assert_eq!(취소, "사용자 취소");

    let (실패, 실패색) = reason_text(&TransferState::Error {
        message: "550 권한 거부".to_owned(),
    });
    assert_eq!(실패, "550 권한 거부", "서버가 준 사유는 그대로 적는다");
    assert_ne!(취소색, 실패색, "같은 탭에 섞이므로 색으로 갈린다");

    assert_eq!(
        reason_text(&TransferState::Done).0,
        "",
        "사유가 없는 상태는 빈칸이다"
    );
}

/// 상태 열도 취소를 적는다 — T2가 컴파일 때문에 먼저 넣은 자리를 여기서 고정한다
#[test]
pub(super) fn 상태_열은_취소를_취소됨으로_적는다() {
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let item = 취소된_항목();
    assert_eq!(state_text(&item, 3).0, "취소됨");
}

#[test]
pub(super) fn 연결별_탭_건수가_거르개를_따르고_로그에서는_사라진다() {
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    // 사용자 보고(2026-08-18): `성공` 탭인데 아래 줄이 `전체 (1) · LG (1)`이었다
    let mut sites = SiteStore::new();
    let lg = sites.add("LG");
    let mut queue = TransferQueue::new();
    let 실패 = queue.enqueue(
        lg,
        TransferDirection::Upload,
        PathBuf::from(r"C:\a"),
        RemotePath::new("/a"),
        1,
    );
    queue.update(
        실패,
        TransferState::Error {
            message: "550".to_owned(),
        },
    );
    // 연결은 없다 — 그래도 큐에 항목이 있으니 탭 자리는 남아야 한다
    let view = DockView {
        queue: &queue,
        failed: &[],
        connected: &[],
    };

    let 그린다 = |filter: QueueFilter, show_counts: bool| {
        let mut state = DockState {
            filter,
            ..DockState::default()
        };
        let ctx = egui::Context::default();
        let mut texts = Vec::new();
        let output = ctx.run_ui(Default::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let rect = egui::Rect::from_min_size(
                    ui.max_rect().min,
                    egui::vec2(900.0, SITE_ROW_HEIGHT),
                );
                show_site_tabs(ui, rect, &mut state, &view, &sites, show_counts);
            });
        });
        for clipped in &output.shapes {
            if let egui::Shape::Text(text) = &clipped.shape {
                texts.push(text.galley.text().to_owned());
            }
        }
        texts
    };

    let 실패_탭 = 그린다(QueueFilter::Error, true);
    assert!(실패_탭.contains(&"전체 (1)".to_owned()), "{실패_탭:?}");
    assert!(실패_탭.contains(&"LG (1)".to_owned()), "{실패_탭:?}");

    let 성공_탭 = 그린다(QueueFilter::Done, true);
    assert!(성공_탭.contains(&"전체 (0)".to_owned()), "{성공_탭:?}");
    assert!(
        성공_탭.contains(&"LG (0)".to_owned()),
        "성공 0건이어도 LG 탭은 남고 건수만 0이어야 한다: {성공_탭:?}"
    );

    // 로그 화면 — 셀 대상이 없어 건수를 적지 않는다
    let 로그 = 그린다(QueueFilter::All, false);
    assert!(로그.contains(&"전체".to_owned()), "{로그:?}");
    assert!(로그.contains(&"LG".to_owned()), "{로그:?}");
    assert!(
        !로그.iter().any(|text| text.contains('(')),
        "로그 화면에 건수가 남았다: {로그:?}"
    );
}
