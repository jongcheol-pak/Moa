use super::*;
use eframe::egui;

#[test]
pub(crate) fn 놓은_자리에_있는_패널을_고른다() {
    // Acceptance ⓐⓑ (FR-61)
    let rects = vec![
        (
            PanelId(1),
            egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(100.0, 100.0)),
        ),
        (
            PanelId(2),
            egui::Rect::from_min_size(egui::pos2(100.0, 0.0), egui::vec2(100.0, 100.0)),
        ),
    ];
    assert_eq!(panel_at(&rects, egui::pos2(50.0, 50.0)), Some(PanelId(1)));
    assert_eq!(panel_at(&rects, egui::pos2(150.0, 50.0)), Some(PanelId(2)));
    // 사이드바·전송 큐 위에 놓은 경우 — 어느 패널도 아니다
    assert_eq!(panel_at(&rects, egui::pos2(50.0, 500.0)), None);
    assert_eq!(panel_at(&[], egui::pos2(50.0, 50.0)), None);
}

#[test]
pub(crate) fn 끌고_있을_때만_그_패널을_강조한다() {
    // Acceptance ⓐ~ⓓ (FR-61)
    let rects = vec![(
        PanelId(1),
        egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(100.0, 100.0)),
    )];
    let 안 = Some(egui::pos2(50.0, 50.0));

    // ⓐ 끌고 있지 않으면 강조하지 않는다 — 앱 안의 드래그는 대상이 아니다
    assert_eq!(drop_highlight(false, 안, &rects), None);
    // ⓑ 끌고 있고 커서가 패널 안이면 그 패널
    assert_eq!(drop_highlight(true, 안, &rects), Some(PanelId(1)));
    // ⓒ 끌고 있어도 패널 밖이면 강조하지 않는다 (사이드바·전송 큐 위)
    assert_eq!(
        drop_highlight(true, Some(egui::pos2(50.0, 500.0)), &rects),
        None
    );
    // ⓓ 커서를 읽지 못하면 강조하지 않는다
    assert_eq!(drop_highlight(true, None, &rects), None);
}

#[test]
pub(crate) fn 사각형이_겹치면_나중에_그린_것이_이긴다() {
    // Acceptance ⓒ — `pane_rects`는 그리기 순서라 뒤엣것이 위에 보인다
    let 겹침 = vec![
        (
            PanelId(1),
            egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(100.0, 100.0)),
        ),
        (
            PanelId(2),
            egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(100.0, 100.0)),
        ),
    ];
    assert_eq!(panel_at(&겹침, egui::pos2(50.0, 50.0)), Some(PanelId(2)));
}

#[test]
pub(crate) fn focus_tab_은_그_패널을_활성으로_하고_탭을_바꾼다() {
    // FR-75 — 팔레트에서 고른 탭은 그 패널의 그 자리다
    let ctx = egui::Context::default();
    let area = rect(0, 0, 1200, 800);
    let mut view = WorkspaceView::new(PathBuf::from(r"C:\"));
    let left = view.active;
    let right = view
        .layout
        .split(left, SplitDir::Horizontal, SplitPlace::After, area)
        .unwrap();
    let mut panel = PanelState::new(PathBuf::from(r"D:\"));
    panel.open_local_tab(
        PathBuf::from(r"D:\둘째"),
        &crate::ui::egui_view::repaint_of(&ctx),
    );
    view.panels.insert(right, panel);
    view.active = left;

    assert!(view.focus_tab(right, 0, &crate::ui::egui_view::repaint_of(&ctx)));
    assert_eq!(view.active, right, "그 패널이 활성이 되지 않았다");
    assert_eq!(
        view.panels[&right].active_tab(),
        0,
        "그 탭으로 바뀌지 않았다"
    );
}

#[test]
pub(crate) fn 없는_패널이나_자리면_focus_tab_은_아무것도_하지_않는다() {
    let ctx = egui::Context::default();
    let mut view = WorkspaceView::new(PathBuf::from(r"C:\"));
    let active = view.active;
    assert!(!view.focus_tab(PanelId(99), 0, &crate::ui::egui_view::repaint_of(&ctx)));
    assert!(!view.focus_tab(active, 5, &crate::ui::egui_view::repaint_of(&ctx)));
    assert_eq!(view.active, active);
}

#[test]
pub(crate) fn open_path_는_로컬_탭이면_그_자리에서_옮긴다() {
    // 실제로 읽히는 폴더(임시 폴더)로 보내 열거가 끝나 커밋되는 것까지 본다
    let ctx = egui::Context::default();
    let target = std::env::temp_dir();
    let mut view = WorkspaceView::new(PathBuf::from(r"C:\"));
    let active = view.active;
    let mut icons = crate::fs::icons::IconCache::new();
    let mut cache = crate::panel::dir_cache::DirCache::new();
    // 첫 poll 이 미뤄 둔 시작 폴더 열거를 건다 — 그 뒤에 고른 경로가 그것을 대신한다
    view.panels.get_mut(&active).expect("패널").poll(
        &crate::ui::egui_view::repaint_of(&ctx),
        &mut icons,
        &mut cache,
    );
    view.open_path(target.clone(), &crate::ui::egui_view::repaint_of(&ctx));
    let panel = view.panels.get_mut(&active).expect("패널");
    for _ in 0..500 {
        panel.poll(
            &crate::ui::egui_view::repaint_of(&ctx),
            &mut icons,
            &mut cache,
        );
        if panel.dir() == target {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(panel.dir(), target, "그 탭에서 옮겨 가지 않았다");
    assert_eq!(panel.tabs().len(), 1, "새 탭을 열었다");
}

#[test]
pub(crate) fn open_path_는_원격_탭이면_새_로컬_탭을_연다() {
    let ctx = egui::Context::default();
    let mut view = WorkspaceView::new(PathBuf::from(r"C:\"));
    let active = view.active;
    view.panels
        .get_mut(&active)
        .expect("패널")
        .open_remote_tab(SiteId(1), RemotePath::new("/pub"));
    view.open_path(
        PathBuf::from(r"C:\고른곳"),
        &crate::ui::egui_view::repaint_of(&ctx),
    );
    let panel = &view.panels[&active];
    assert_eq!(
        panel.tabs().len(),
        3,
        "원격 탭을 덮었거나 새 탭을 열지 않았다"
    );
    assert!(!panel.is_remote(), "새 로컬 탭이 활성이 아니다");
    assert_eq!(
        panel.tabs()[2].source.local_path(),
        Some(std::path::Path::new(r"C:\고른곳"))
    );
}
