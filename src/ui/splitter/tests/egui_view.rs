use super::*;
use eframe::egui;

/// 패널 자리(배경 레이어)를 그리고, `덮개`가 있으면 그 위에 팝업 레이어를 띄운 뒤
/// `pressed_in_pane`의 판정을 돌려준다
pub(super) fn 패널_눌림(
    ctx: &egui::Context,
    events: Vec<egui::Event>,
    덮개: Option<egui::Rect>,
    pressed_at: Option<egui::Pos2>,
) -> bool {
    let 화면 = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 400.0));
    let pane = egui::Rect::from_min_size(egui::pos2(400.0, 0.0), egui::vec2(400.0, 400.0));
    let mut 눌림 = false;
    let _ = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(화면),
            events,
            ..Default::default()
        },
        |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                눌림 = pressed_in_pane(ui, pressed_at, pane);
            });
            if let Some(rect) = 덮개 {
                egui::Area::new(egui::Id::new("덮개"))
                    .order(egui::Order::Foreground)
                    .fixed_pos(rect.min)
                    .show(ui.ctx(), |ui| {
                        ui.allocate_exact_size(rect.size(), egui::Sense::click());
                    });
            }
        },
    );
    눌림
}

#[test]
pub(super) fn 팝업에_가린_누름은_아래_패널을_활성으로_만들지_않는다() {
    // 2026-10-19 사용자 보고: 분할 화면에서 셸 메뉴가 옆 패널 위로 뻗은 줄(`앱 확장` 하위
    // 항목·`열기`)을 누르면 아무 일도 없었다. 누른 프레임에 아래 패널이 활성이 되자
    // `show_shell_menu`가 「보고 있는 폴더가 바뀌었다」며 메뉴를 닫아, 떼는 프레임의
    // 클릭이 갈 곳이 없었다
    let ctx = egui::Context::default();
    let 덮개 = egui::Rect::from_min_size(egui::pos2(380.0, 50.0), egui::vec2(200.0, 200.0));
    let at = egui::pos2(500.0, 100.0);
    // 앞의 두 프레임 — 팝업을 띄워 누르는 프레임의 가림 판정이 그 레이어를 알게 한다.
    // **두 번인 것은 egui `Area`의 첫 프레임이 크기만 재고 보이지 않아서다**
    for _ in 0..2 {
        let _ = 패널_눌림(&ctx, vec![egui::Event::PointerMoved(at)], Some(덮개), None);
    }
    let 눌림 = 패널_눌림(
        &ctx,
        vec![egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }],
        Some(덮개),
        Some(at),
    );
    assert!(!눌림, "팝업 위의 누름이 아래 패널의 누름으로 세어졌다");
}

#[test]
pub(super) fn 가리지_않은_누름은_그_패널을_활성으로_만든다() {
    let ctx = egui::Context::default();
    let at = egui::pos2(500.0, 100.0);
    let _ = 패널_눌림(&ctx, vec![egui::Event::PointerMoved(at)], None, None);
    let 눌림 = 패널_눌림(
        &ctx,
        vec![egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }],
        None,
        Some(at),
    );
    assert!(눌림, "패널을 직접 눌렀는데 세어지지 않았다");
}

#[test]
pub(super) fn 사각형_변환은_왕복해도_같다() {
    let r = LayoutRect {
        x: 10,
        y: 20,
        w: 300,
        h: 400,
    };
    assert_eq!(to_layout_rect(to_egui_rect(r)), r);
}

#[test]
pub(super) fn 음수_크기는_0으로_잘린다() {
    let r = LayoutRect {
        x: 0,
        y: 0,
        w: -5,
        h: -5,
    };
    let e = to_egui_rect(r);
    assert_eq!(e.width(), 0.0);
    assert_eq!(e.height(), 0.0);
}

#[test]
pub(super) fn 두_패널이_열어_본_드라이브가_모두_모인다() {
    // T6 Acceptance — 한 프레임에 두 패널이 서로 다른 드라이브를 열어 볼 수 있다.
    // first-wins로 하나만 남기면 한쪽 관측이 버려져 그 드라이브의 배지가 어긋난다
    let mut outcome = LayoutOutcome::default();
    for (id, path, reachable) in [(PanelId(1), r"Z:\", false), (PanelId(2), r"Y:\", true)] {
        merge_panel_outcome(
            &mut outcome,
            id,
            PanelOutcome {
                rename: None,
                menu: None,
                command: None,
                remote: None,
                remote_url: None,
                closed_conn: None,
                drop: None,
                remote_menu: None,
                favorite: None,
                tree_requests: Vec::new(),
                drive_observed: Some((PathBuf::from(path), reachable)),
                created: None,
            },
        );
    }
    assert_eq!(
        outcome.drive_observed,
        vec![
            (PathBuf::from(r"Z:\"), false),
            (PathBuf::from(r"Y:\"), true)
        ],
        "두 패널의 관측 중 하나가 버려졌다"
    );
}

#[test]
pub(super) fn 열어_본_것이_없으면_관측도_비어_있다() {
    // 폴더를 열지 않은 프레임에 빈 관측이 쌓이면 앱이 매 프레임 헛일을 한다
    let mut outcome = LayoutOutcome::default();
    merge_panel_outcome(
        &mut outcome,
        PanelId(1),
        PanelOutcome {
            rename: None,
            menu: None,
            command: None,
            remote: None,
            remote_url: None,
            closed_conn: None,
            drop: None,
            remote_menu: None,
            favorite: None,
            tree_requests: Vec::new(),
            drive_observed: None,
            created: None,
        },
    );
    assert!(outcome.drive_observed.is_empty());
}

#[test]
pub(super) fn 여러_패널의_서로_다른_결과가_함께_살아남는다() {
    // A패널이 메뉴를, B패널이 명령을 낸 프레임에서 한쪽이 통째로 버려지면 안 된다.
    // relay를 통째로 올리도록 바꾸면서 필드별 first-wins를 유지하는지 고정한다 (plan T9 ⑦)
    let mut outcome = LayoutOutcome::default();
    merge_panel_outcome(
        &mut outcome,
        PanelId(1),
        PanelOutcome {
            rename: None,
            menu: Some(MenuRequest {
                folder: std::path::PathBuf::from(r"C:\A"),
                items: Vec::new(),
                dirs: Vec::new(),
                pos: crate::ui::egui_view::point(egui::pos2(0.0, 0.0)),
            }),
            command: None,
            remote: None,
            remote_url: None,
            closed_conn: None,
            drop: None,
            remote_menu: None,
            favorite: None,
            tree_requests: Vec::new(),
            drive_observed: None,
            created: None,
        },
    );
    merge_panel_outcome(
        &mut outcome,
        PanelId(2),
        PanelOutcome {
            rename: None,
            menu: None,
            command: Some(Command::NewFolder),
            remote: None,
            remote_url: None,
            closed_conn: None,
            drop: None,
            remote_menu: None,
            favorite: None,
            tree_requests: Vec::new(),
            drive_observed: None,
            created: None,
        },
    );

    assert!(outcome.menu.is_some(), "A패널의 메뉴가 버려졌다");
    assert_eq!(
        outcome.command,
        Some((PanelId(2), Command::NewFolder)),
        "B패널의 명령이 버려졌다"
    );
    assert_eq!(
        outcome.menu.as_ref().map(|m| m.folder.clone()),
        Some(std::path::PathBuf::from(r"C:\A"))
    );
}

#[test]
pub(super) fn 같은_종류의_결과는_먼저_낸_패널_것을_쓴다() {
    // 한 프레임에 메뉴는 하나만 뜬다
    let mut outcome = LayoutOutcome::default();
    for (id, folder) in [(PanelId(1), r"C:\먼저"), (PanelId(2), r"C:\나중")] {
        merge_panel_outcome(
            &mut outcome,
            id,
            PanelOutcome {
                rename: None,
                menu: Some(MenuRequest {
                    folder: std::path::PathBuf::from(folder),
                    items: Vec::new(),
                    dirs: Vec::new(),
                    pos: crate::ui::egui_view::point(egui::pos2(0.0, 0.0)),
                }),
                command: Some(Command::NewFolder),
                remote: None,
                remote_url: None,
                closed_conn: None,
                drop: None,
                remote_menu: None,
                favorite: None,
                tree_requests: Vec::new(),
                drive_observed: None,
                created: None,
            },
        );
    }
    assert_eq!(
        outcome.menu.as_ref().map(|m| m.folder.clone()),
        Some(std::path::PathBuf::from(r"C:\먼저"))
    );
    assert_eq!(outcome.command.map(|(id, _)| id), Some(PanelId(1)));
}

#[test]
pub(super) fn 닫힌_연결은_하나도_버리지_않고_모은다() {
    // 두 패널이 같은 프레임에 각자의 마지막 원격 탭을 닫으면 연결도 둘 다 접혀야 한다 —
    // first-wins로 하나만 남기면 나머지 워커·소켓이 그대로 남는다 (FR-32)
    let mut outcome = LayoutOutcome::default();
    for (id, conn) in [(PanelId(1), ConnectionId(7)), (PanelId(2), ConnectionId(9))] {
        merge_panel_outcome(
            &mut outcome,
            id,
            PanelOutcome {
                rename: None,
                menu: None,
                command: None,
                remote: Some(RemoteAction::Retry),
                remote_url: None,
                closed_conn: Some(conn),
                drop: None,
                remote_menu: None,
                favorite: None,
                tree_requests: Vec::new(),
                drive_observed: None,
                created: None,
            },
        );
    }
    assert_eq!(
        outcome.closed_conns,
        vec![ConnectionId(7), ConnectionId(9)],
        "닫힌 연결이 버려졌다"
    );
    // 조치는 한 프레임에 하나만 — 먼저 낸 패널 것을 쓴다
    assert_eq!(outcome.remote, Some((PanelId(1), RemoteAction::Retry)));
}

#[test]
pub(super) fn 한_패널이_낸_트리_요청은_전부_올라간다() {
    // quality 리뷰 M1 — first-wins로 하나만 남기면 나머지 노드가 그 프레임을 헛돈다
    let mut outcome = LayoutOutcome::default();
    let id = PanelId(1);
    let requests = vec![
        TreeRequest::Remote {
            conn: ConnectionId(1),
            path: crate::remote::types::RemotePath::new("/var"),
        },
        TreeRequest::Remote {
            conn: ConnectionId(1),
            path: crate::remote::types::RemotePath::new("/etc"),
        },
    ];
    merge_panel_outcome(
        &mut outcome,
        id,
        PanelOutcome {
            rename: None,
            menu: None,
            command: None,
            remote: None,
            remote_url: None,
            closed_conn: None,
            drop: None,
            remote_menu: None,
            favorite: None,
            tree_requests: requests.clone(),
            drive_observed: None,
            created: None,
        },
    );
    assert_eq!(
        outcome.tree_requests,
        requests.into_iter().map(|r| (id, r)).collect::<Vec<_>>()
    );
}

#[test]
pub(super) fn 즐겨찾기_조작은_어느_패널에서_왔는지와_함께_한_건만_올라간다() {
    // 이 홉은 **컴파일러가 잡아 주지 않는다**(`LayoutOutcome`은 `default()`로 만들어져
    // 필드별로 대입된다 — plan 전제 4-b). 한 줄을 빠뜨려도 빌드가 통과하므로 시험이 지킨다.
    // 메뉴는 한 프레임에 하나만 떠 있으니 다른 필드와 같은 first-wins다
    let mut outcome = LayoutOutcome::default();
    merge_panel_outcome(
        &mut outcome,
        PanelId(1),
        PanelOutcome {
            rename: None,
            menu: None,
            command: None,
            remote: None,
            remote_url: None,
            closed_conn: None,
            drop: None,
            remote_menu: None,
            favorite: Some(FavoriteAction::Add(std::path::PathBuf::from(r"D:\작업"))),
            tree_requests: Vec::new(),
            drive_observed: None,
            created: None,
        },
    );
    merge_panel_outcome(
        &mut outcome,
        PanelId(2),
        PanelOutcome {
            rename: None,
            menu: None,
            command: None,
            remote: None,
            remote_url: None,
            closed_conn: None,
            drop: None,
            remote_menu: None,
            favorite: Some(FavoriteAction::Remove(std::path::PathBuf::from(
                r"C:\Users",
            ))),
            tree_requests: Vec::new(),
            drive_observed: None,
            created: None,
        },
    );

    assert_eq!(
        outcome.favorite,
        Some((
            PanelId(1),
            FavoriteAction::Add(std::path::PathBuf::from(r"D:\작업"))
        )),
        "먼저 올라온 조작이 어느 패널 것인지와 함께 남아야 한다"
    );
}
