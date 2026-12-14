use super::*;
use eframe::egui;

#[test]
pub(super) fn 편집기_밖을_누르면_이름이_확정된다() {
    // 포커스를 매 프레임 청하면 `lost_focus()`가 영영 거짓이 되어(egui `Memory::lost_focus`)
    // 다른 곳을 눌러 편집을 마치는 길이 막힌다. 두 프레임을 그려 그 길을 지킨다
    let (mut manager, mut store, id) = manager_with_site();
    manager.apply_list_action(ListAction::StartRename, &mut store);
    manager.renaming = Some("스테이징".to_owned());

    // 첫 프레임 — 편집기가 뜨며 포커스를 청한다. 아직 확정하지 않는다
    let ctx = egui::Context::default();
    let _ = ctx.run_ui(Default::default(), |ui| {
        manager.show(ui.ctx(), &mut store, &[]);
    });
    assert_eq!(
        store.get(id).expect("사이트").name,
        "배포 서버",
        "편집기가 막 떴을 뿐인데 확정됐다"
    );
    assert!(manager.renaming.is_some(), "편집이 이어져야 한다");

    // 둘째 프레임 — 사용자가 편집기 밖을 누른다. 포커스는 **프레임 도중**에 옮겨가고,
    // egui는 그 이전을 두 프레임 창(`id_two_frames_ago`)으로 알아챈다
    let _ = ctx.run_ui(Default::default(), |ui| {
        manager.show(ui.ctx(), &mut store, &[]);
        ui.ctx()
            .memory_mut(|memory| memory.request_focus(egui::Id::new("편집기 밖")));
    });
    // 셋째 프레임 — 편집기가 포커스를 잃은 것을 알아채고 이름을 확정한다
    let _ = ctx.run_ui(Default::default(), |ui| {
        manager.show(ui.ctx(), &mut store, &[]);
    });

    assert_eq!(
        store.get(id).expect("사이트").name,
        "스테이징",
        "포커스를 잃으면 이름이 확정된다"
    );
    assert_eq!(manager.renaming, None, "확정한 뒤에는 편집이 남지 않는다");
}

#[test]
pub(super) fn 삽입_자리는_줄_가운데를_기준으로_갈린다() {
    // 줄 셋을 20px 높이로 세운다 (`ui::tree`의 즐겨찾기 정렬과 같은 셈)
    let rows: Vec<egui::Rect> = (0..3)
        .map(|i| {
            egui::Rect::from_min_size(
                egui::pos2(0.0, 100.0 + i as f32 * 20.0),
                egui::vec2(200.0, 20.0),
            )
        })
        .collect();

    assert_eq!(insert_index_at(105.0, &rows), 0, "첫 줄 위쪽 절반 → 맨 앞");
    assert_eq!(
        insert_index_at(115.0, &rows),
        1,
        "첫 줄 가운데를 지나면 그 아래"
    );
    assert_eq!(insert_index_at(135.0, &rows), 2, "가운데 줄 아래쪽 절반");
    assert_eq!(insert_index_at(9999.0, &rows), 3, "마지막 줄 아래 → 맨 끝");
    assert_eq!(
        insert_index_at(0.0, &rows),
        0,
        "웰 위로 벗어나도 맨 앞으로 잘린다"
    );
    // 줄이 없으면 그을 선도 없다
    assert_eq!(insert_index_at(100.0, &[]), 0);
    assert_eq!(insert_line_y(0, &[]), None);
    // 선은 그 자리 앞줄의 아래끝(또는 첫 줄의 위끝)에 그어진다
    assert_eq!(insert_line_y(0, &rows), Some(100.0));
    assert_eq!(insert_line_y(3, &rows), Some(160.0));
}

#[test]
pub(super) fn 임계를_못_넘은_끌기는_차례를_바꾸지_않는다() {
    // 그 전에는 클릭이라 선택만 일어난다. 임계 값은 `ui::widgets`가 하나로 갖는다
    let mut manager = SiteManager::new();
    manager.drag = Some(SiteDrag {
        from: 0,
        start: egui::pos2(10.0, 10.0),
        active: false,
    });
    let ctx = egui::Context::default();
    let rows = vec![egui::Rect::from_min_size(
        egui::pos2(0.0, 100.0),
        egui::vec2(200.0, 20.0),
    )];
    let mut action = None;
    let _ = ctx.run_ui(Default::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let well = egui::Rect::from_min_size(egui::pos2(0.0, 90.0), egui::vec2(200.0, 100.0));
            action = manager.finish_site_drag(ui, well, &rows);
        });
    });
    assert_eq!(action, None, "임계를 못 넘었으면 조작이 없다");
}

#[test]
pub(super) fn 버튼_두_줄은_목록_웰과_좌우가_같다() {
    // 요구 ④ — 원본의 좌우 여백 30px을 걷어냈다. 화면 없이 사각형 값으로 잰다
    let manager = SiteManager::new();
    let column = egui::Rect::from_min_size(
        egui::pos2(18.0, 46.0),
        egui::vec2(LEFT_WIDTH, 574.0 - BODY_PAD_TOP),
    );
    let well = manager.well_rect(column);
    for (이름, grid) in [
        (
            "윗줄",
            manager.button_grid(column, manager.buttons_top(column)),
        ),
        (
            "아랫줄",
            manager.button_grid(column, manager.bottom_buttons_top(column)),
        ),
    ] {
        assert_eq!(grid.left(), well.left(), "{이름} 왼쪽이 웰과 어긋난다");
        assert_eq!(grid.right(), well.right(), "{이름} 오른쪽이 웰과 어긋난다");
    }
    // 세 칸이 간격 둘을 빼고 균등하게 나눠 갖는다
    let grid = manager.button_grid(column, manager.buttons_top(column));
    let width = SiteManager::button_width(grid);
    assert!((width * 3.0 + GRID_GAP * 2.0 - grid.width()).abs() < 0.01);
}

#[test]
pub(super) fn 연결된_서버의_전송_모드를_바꾸면_안내가_뜬다() {
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    // plan Edge Case — 지금 연결에 바로 듣지 않는다는 것을 알리지 않으면
    // 사용자는 바꾼 설정이 곧바로 듣는 줄 알고 같은 실패를 다시 겪는다
    assert_eq!(
        crate::i18n::site_transfer_mode_notice(),
        "이미 연결된 서버입니다. 바꾼 전송 모드는 다음 연결부터 적용됩니다."
    );
    let (mut manager, mut store, id) = manager_with_site();
    manager.tab = ManagerTab::Transfer;
    manager.draft.transfer_mode = TransferMode::Passive;

    // 연결이 없으면 알릴 것이 없다 — 다음 연결이 곧 첫 연결이다
    let ctx = egui::Context::default();
    let _ = ctx.run_ui(Default::default(), |ui| {
        manager.show(ui.ctx(), &mut store, &[]);
    });
    // 연결이 있으면 안내가 그려진다(그리기 경로가 패닉 없이 도는지까지 함께 본다)
    let _ = ctx.run_ui(Default::default(), |ui| {
        manager.show(ui.ctx(), &mut store, &[id]);
    });
    assert!(manager.is_open());
}

#[test]
pub(super) fn 웰을_넘치는_사이트도_전부_자리를_갖는다() {
    // 목록에 스크롤을 넣으면서 「레코드마다 한 칸」이 깨질 수 있었다 — `ScrollArea::show`는
    // 모든 줄을 레이아웃한 뒤 잘라 보이므로 화면 밖 줄의 사각형도 그대로 잡힌다.
    // 그 전제가 무너지면 끌어 옮길 때 인덱스가 밀려 엉뚱한 자리로 간다.
    //
    // 웰 높이는 본문 574px에서 버튼 두 줄 몫을 뺀 자리라 24px 줄로 20개면 확실히 넘친다
    let mut store = SiteStore::new();
    for i in 0..20 {
        let id = store.add(&format!("사이트 {i}"));
        if let Some(site) = store.get_mut(id) {
            site.host = "example.test".to_owned();
        }
    }
    let 마지막 = store.sites()[19].id;
    let mut manager = SiteManager::new();
    manager.open(&store, Some(마지막));

    let ctx = egui::Context::default();
    let _ = ctx.run_ui(Default::default(), |ui| {
        manager.show(ui.ctx(), &mut store, &[]);
    });

    // 맨 끝 사이트를 맨 앞으로 옮겨도 자리가 밀리지 않는다
    let to = widgets::reorder_target(19, 0).expect("자리가 바뀐다");
    manager.apply_list_action(ListAction::Reorder(19, to), &mut store);
    assert_eq!(store.sites()[0].name, "사이트 19");
    assert_eq!(store.sites()[1].name, "사이트 0");
    assert_eq!(manager.selected, Some(마지막), "고른 사이트는 그대로다");
}

#[test]
pub(super) fn 대화가_한_프레임을_그린다() {
    // 그리기 경로 전체(헤더·목록·버튼·탭·폼·바닥)가 패닉 없이 도는지 본다 —
    // 치수 단언만으로는 자리 계산의 뒤집힌 사각형을 잡지 못한다
    let (mut manager, mut store, id) = manager_with_site();
    manager.renaming = None;
    let ctx = egui::Context::default();
    let mut outcome = SiteManagerOutcome::Register(id);
    let _ = ctx.run_ui(Default::default(), |ui| {
        outcome = manager.show(ui.ctx(), &mut store, &[id]);
    });
    assert_eq!(outcome, SiteManagerOutcome::None, "아무도 누르지 않았다");
    assert!(manager.is_open(), "저절로 닫혔다");

    // 다른 두 탭(T16이 채운다)으로 옮겨도 그리기가 선다
    for tab in [ManagerTab::Transfer, ManagerTab::Charset] {
        manager.tab = tab;
        let _ = ctx.run_ui(Default::default(), |ui| {
            manager.show(ui.ctx(), &mut store, &[]);
        });
    }
}
