use super::*;
use crate::ui::panel::egui_view::{TREE_TOGGLE_ICON, VIEW_MODE_ICON};
use eframe::egui;

/// 한 프레임에 그려진 글자를 전부 모은다 — 화면에 실제로 무엇이 보이는지 판정한다
pub(super) fn drawn_texts(output: &eframe::egui::FullOutput) -> Vec<String> {
    fn collect(shape: &egui::Shape, found: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(text) => found.push(text.galley.text().to_owned()),
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    collect(shape, found);
                }
            }
            _ => {}
        }
    }
    let mut found = Vec::new();
    for clipped in &output.shapes {
        collect(&clipped.shape, &mut found);
    }
    found
}

/// 한 프레임에 그려진 글과 그 왼쪽 위 자리 — 배치를 견주는 시험이 쓴다
pub(super) fn drawn_text_positions(output: &eframe::egui::FullOutput) -> Vec<(String, egui::Pos2)> {
    fn collect(shape: &egui::Shape, found: &mut Vec<(String, egui::Pos2)>) {
        match shape {
            egui::Shape::Text(text) => found.push((text.galley.text().to_owned(), text.pos)),
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    collect(shape, found);
                }
            }
            _ => {}
        }
    }
    let mut found = Vec::new();
    for clipped in &output.shapes {
        collect(&clipped.shape, &mut found);
    }
    found
}

/// 한 프레임에 그려진 가로 구분선 수 — 구분선은 글이 아니라 얇은 사각형이라 글 목록에 없다.
/// 절대 개수가 아니라 **늘고 주는 것**을 보는 데 쓴다(패널에는 원래 상태 줄 아래 구분선이 있다)
pub(super) fn separator_count(output: &eframe::egui::FullOutput) -> usize {
    fn count(shape: &egui::Shape, found: &mut usize) {
        match shape {
            // egui `separator()`는 얇은 사각형으로도, 선분으로도 그려진다 — 둘 다 센다
            egui::Shape::Rect(rect) => {
                let size = rect.rect.size();
                if size.y <= 2.0 && size.x > size.y * 4.0 {
                    *found += 1;
                }
            }
            egui::Shape::LineSegment { points, .. } => {
                let (a, b) = (points[0], points[1]);
                if (a.y - b.y).abs() <= 1.0 && (a.x - b.x).abs() > 4.0 {
                    *found += 1;
                }
            }
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    count(shape, found);
                }
            }
            _ => {}
        }
    }
    let mut found = 0;
    for clipped in &output.shapes {
        count(&clipped.shape, &mut found);
    }
    found
}

/// **트리 구역**(x < `TREE_WIDTH`)에 그려진 아이콘 수.
///
/// 목록도 같은 프레임에 아이콘을 그리므로 구역으로 좁혀 센다. 아이콘은 텍스처를 입힌
/// 사각형이라 `egui::Shape::Mesh`로 나온다(글자·선은 다른 종류라 섞이지 않는다)
pub(super) fn tree_icon_count(output: &eframe::egui::FullOutput) -> usize {
    fn count(shape: &egui::Shape, found: &mut usize) {
        match shape {
            egui::Shape::Mesh(mesh) => {
                let bounds = mesh.calc_bounds();
                if bounds.max.x < crate::ui::tree::TREE_WIDTH {
                    *found += 1;
                }
            }
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    count(shape, found);
                }
            }
            _ => {}
        }
    }
    let mut found = 0;
    for clipped in &output.shapes {
        count(&clipped.shape, &mut found);
    }
    found
}

/// 트리 구역에 그려진 **연결 끊김 배지** 수 (T5).
///
/// 배지는 글자가 아니라 채워진 원이라 `drawn_texts`로는 보이지 않는다 — 색으로 가려낸다
pub(super) fn offline_badges(output: &eframe::egui::FullOutput) -> usize {
    fn count(shape: &egui::Shape, found: &mut usize) {
        match shape {
            egui::Shape::Circle(circle) if circle.fill == crate::ui::theme::OFFLINE_BADGE => {
                *found += 1;
            }
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    count(shape, found);
                }
            }
            _ => {}
        }
    }
    let mut found = 0;
    for clipped in &output.shapes {
        count(&clipped.shape, &mut found);
    }
    found
}

/// 한 프레임에 그려진 자리표시 막대 수 — 목록 자리에 자리표시가 섰는지 판정한다.
/// 막대는 글자가 아니라 사각형이라 `drawn_texts`로는 보이지 않는다
pub(super) fn skeleton_bars(output: &eframe::egui::FullOutput) -> usize {
    fn count(shape: &egui::Shape, found: &mut usize) {
        match shape {
            egui::Shape::Rect(rect) if rect.fill == crate::ui::remote_states::SKELETON_FILL => {
                *found += 1;
            }
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    count(shape, found);
                }
            }
            _ => {}
        }
    }
    let mut found = 0;
    for clipped in &output.shapes {
        count(&clipped.shape, &mut found);
    }
    found
}

/// egui는 같은 ID가 한 프레임에 두 번 쓰이면 화면에 경고 텍스트를 그린다.
/// 그 텍스트를 그려진 글자에서 찾아 ID 충돌 여부를 판정한다
pub(super) fn id_clash_warnings(output: &eframe::egui::FullOutput) -> Vec<String> {
    drawn_texts(output)
        .into_iter()
        .filter(|body| body.contains("use of"))
        .collect()
}

/// 패널을 한 프레임 그린다 — 사이트 목록은 호출부가 준다
pub(super) fn draw_once(panel: &mut PanelState, sites: &SiteStore) -> eframe::egui::FullOutput {
    draw_once_with_favorites(panel, sites, &[])
}

/// 그 자리를 누르거나 떼는 이벤트
pub(super) fn press_at(pos: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

/// 즐겨찾기를 든 채 한 프레임 그린다 — 트리 위쪽 구역을 보는 시험이 쓴다
pub(super) fn draw_once_with_favorites(
    panel: &mut PanelState,
    sites: &SiteStore,
    favorites: &[FavoriteEntry],
) -> eframe::egui::FullOutput {
    draw_once_with(panel, sites, favorites, drive_rows())
}

/// 즐겨찾기와 **드라이브 줄**을 손으로 지정해 한 프레임 그린다 — 연결 끊김 배지를 보는
/// 시험이 쓴다(실제 PC에 끊긴 네트워크 드라이브가 있어야 하면 시험이 환경에 매인다)
pub(super) fn draw_once_with(
    panel: &mut PanelState,
    sites: &SiteStore,
    favorites: &[FavoriteEntry],
    drives: &[crate::fs::drives::DriveRow],
) -> eframe::egui::FullOutput {
    let ctx = egui::Context::default();
    let mut textures = crate::ui::icon_tex::IconTextures::inline();
    draw_frame_with(panel, sites, favorites, drives, &ctx, &mut textures)
}

/// 이어지는 한 프레임 — **Context와 텍스처를 부르는 쪽이 쥔다.**
///
/// 텍스처는 프레임당 개수·시간 예산 안에서만 만들어지므로(`icon_tex`) 여러 프레임에 걸쳐
/// 채워진다. 프레임마다 새로 만들면 그 전 프레임이 만든 것이 버려져 쌓이지 않고, 한 프레임
/// 안에 다 만들어져야만 통과하는 시험이 된다 — 병렬 실행으로 변환이 느려지면 간헐 실패한다
pub(super) fn draw_frame_with(
    panel: &mut PanelState,
    sites: &SiteStore,
    favorites: &[FavoriteEntry],
    drives: &[crate::fs::drives::DriveRow],
    ctx: &egui::Context,
    textures: &mut crate::ui::icon_tex::IconTextures,
) -> eframe::egui::FullOutput {
    let tree = crate::remote::tree_cache::TreeCache::new();
    let remote = RemoteView {
        sites,
        connected: &[],
        tree: &tree,
    };
    let mut icons = crate::fs::icons::IconCache::new();
    ctx.run_ui(Default::default(), |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            let ctx = ui.ctx().clone();
            // 앱은 프레임마다 이것을 부른다(`ui::app`) — 하네스가 빠뜨리면 텍스처 생성
            // 상한(프레임당 8개)이 통틀어 8개로 굳어 아이콘이 많은 PC에서 시험이 어긋난다
            textures.begin_frame();
            panel.show(
                ui,
                &ctx,
                &mut icons,
                textures,
                remote,
                PanelMenuState::for_panes(1),
                // 전송 대상이 없는 상태 — 이 시험들은 탭 아이콘이 아니라 배치·상태를 본다
                crate::ui::tabs::TransferTargets::default(),
                favorites,
                drives,
            );
        });
    })
}

/// 패널을 한 프레임 그리고 ID 충돌 경고를 모은다
pub(super) fn draw_panel(tree_visible: bool) -> Vec<String> {
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\"));
    panel.tree_visible = tree_visible;
    id_clash_warnings(&draw_once(&mut panel, &SiteStore::new()))
}

/// 그 단계의 원격 패널을 한 프레임 그리고 화면 글자를 모은다
pub(super) fn remote_screen_texts(phase: TabPhase) -> Vec<String> {
    let (mut panel, sites) = remote_panel_in(phase);
    drawn_texts(&draw_once(&mut panel, &sites))
}

/// 열거 결과가 도착한 상황을 만들어 `poll_load`를 실제로 지나게 한다.
/// **헬퍼만 직접 부르면 안 된다** — 호출부가 죽어 있어도 통과하기 때문이다(F-7 B1)
pub(super) fn commit_dir(panel: &mut PanelState, dir: &str, icons: &mut IconCache) {
    panel.pending_dir = std::path::PathBuf::from(dir);
    panel.pending_nav = PendingNav::None;
    panel.apply_enumerated(
        EnumOutcome::Ok(Vec::new()),
        icons,
        &mut crate::panel::dir_cache::DirCache::new(),
        &crate::ui::egui_view::repaint_of(&egui::Context::default()),
    );
}

#[test]
pub(super) fn 첫_배치가_커밋하고_완료_조각이_빈_경로를_덮어쓰지_않는다() {
    // FR-69 + 계획 D6 — 이른 커밋은 `pending_dir`을 **비우지 않고 clone**해 넘긴다.
    // 비우면 뒤이어 오는 `Done`의 `mem::take`가 빈 경로를 커밋해 탭 경로가 망가진다
    let mut icons = IconCache::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    panel.pending_dir = std::path::PathBuf::from(r"C:\Docs");
    panel.pending_nav = PendingNav::Push;

    panel.apply_partial(batch(&["a.txt"]), &mut icons);
    assert_eq!(
        panel.dir(),
        std::path::Path::new(r"C:\Docs"),
        "첫 배치가 커밋하지 않았다"
    );
    // `..` 줄이 함께 서므로 항목은 2개다
    assert_eq!(panel.list.len(), 2, "첫 배치가 그려지지 않았다");

    panel.apply_enumerated(
        EnumOutcome::Ok(batch(&["b.txt"])),
        &mut icons,
        &mut crate::panel::dir_cache::DirCache::new(),
        &crate::ui::egui_view::repaint_of(&egui::Context::default()),
    );
    assert_eq!(
        panel.dir(),
        std::path::Path::new(r"C:\Docs"),
        "완료 조각이 빈 경로를 커밋했다"
    );
    // 잔여분만 이어 붙는다 — 갈아 끼우면 `..`+b 둘만 남는다
    assert_eq!(panel.list.len(), 3, "완료 조각이 앞선 배치를 지웠다");
}

#[test]
pub(super) fn 배치를_흘리던_중_끊기면_그린_것을_지우지_않는다() {
    // FR-69 — `block_list`는 목록을 `..` 한 줄만 남기고 갈아 끼운다. 그 길로 가면 안 된다
    let mut icons = IconCache::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    panel.pending_dir = std::path::PathBuf::from(r"C:\Docs");
    panel.pending_nav = PendingNav::None;

    panel.apply_partial(batch(&["a.txt", "b.txt"]), &mut icons);
    assert_eq!(panel.list.len(), 3);

    panel.apply_enumerated(
        EnumOutcome::Error { network: true },
        &mut icons,
        &mut crate::panel::dir_cache::DirCache::new(),
        &crate::ui::egui_view::repaint_of(&egui::Context::default()),
    );
    assert_eq!(panel.list.len(), 3, "부분 목록이 지워졌다");
    assert!(!panel.status.is_empty(), "사유가 상태 줄에 적히지 않았다");
    assert!(
        panel.pending_dir.as_os_str().is_empty(),
        "끝난 요청의 경로가 남았다"
    );
}

#[test]
pub(super) fn 조각이_없었으면_완료_조각이_종전대로_목록을_갈아_끼운다() {
    // 임계 아래 폴더의 길 — `streamed`가 거짓이라 `set_entries` 전량 교체다
    let mut icons = IconCache::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    panel.pending_dir = std::path::PathBuf::from(r"C:\Docs");
    panel.pending_nav = PendingNav::None;
    panel.apply_enumerated(
        EnumOutcome::Ok(batch(&["a.txt", "b.txt"])),
        &mut icons,
        &mut crate::panel::dir_cache::DirCache::new(),
        &crate::ui::egui_view::repaint_of(&egui::Context::default()),
    );
    assert_eq!(panel.dir(), std::path::Path::new(r"C:\Docs"));
    assert_eq!(panel.list.len(), 3, "`..` + 항목 둘이어야 한다");
}

/// `C:\Docs`를 `a.txt`·`b.txt`·`z.txt`로 다 읽어 그려 둔 패널 — 같은 폴더 재열거 시험의 출발점
pub(super) fn docs_panel(icons: &mut IconCache) -> PanelState {
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    panel.pending_dir = std::path::PathBuf::from(r"C:\Docs");
    panel.pending_nav = PendingNav::None;
    panel.apply_enumerated(
        EnumOutcome::Ok(batch(&["a.txt", "b.txt", "z.txt"])),
        icons,
        &mut crate::panel::dir_cache::DirCache::new(),
        &crate::ui::egui_view::repaint_of(&egui::Context::default()),
    );
    assert_eq!(panel.list.len(), 4, "`..` + 항목 셋이어야 한다");
    panel
}

#[test]
pub(super) fn 같은_폴더를_다시_읽으면_첫_조각이_목록을_줄이지_않는다() {
    // 감시 갱신·F5로 같은 폴더를 다시 읽을 때 첫 조각으로 갈아 끼우면 목록이 2000개로
    // 줄었다가 다시 늘고 스크롤이 위로 튄다 — 다 읽을 때까지 그려 둔 것을 지킨다
    let mut icons = IconCache::new();
    let mut panel = docs_panel(&mut icons);
    panel.pending_dir = std::path::PathBuf::from(r"C:\Docs");

    panel.apply_partial(batch(&["a.txt"]), &mut icons);
    assert_eq!(panel.list.len(), 4, "첫 조각이 그려 둔 목록을 줄였다");
}

#[test]
pub(super) fn 같은_폴더를_다시_읽어도_뒤쪽_조각의_선택이_남는다() {
    // 첫 조각만으로 선택을 되살리면 그 조각에 없는 항목의 선택이 영영 풀린다
    let mut icons = IconCache::new();
    let mut panel = docs_panel(&mut icons);
    // 정렬 뒤 차례는 `..`, a, b, z — z는 3번이다
    panel.list.toggle_select(3);
    assert_eq!(
        panel.list.selected_paths(),
        vec![std::path::PathBuf::from(r"C:\Docs\z.txt")]
    );

    panel.pending_dir = std::path::PathBuf::from(r"C:\Docs");
    panel.apply_partial(batch(&["a.txt"]), &mut icons);
    panel.apply_partial(batch(&["b.txt"]), &mut icons);
    panel.apply_enumerated(
        EnumOutcome::Ok(batch(&["z.txt"])),
        &mut icons,
        &mut crate::panel::dir_cache::DirCache::new(),
        &crate::ui::egui_view::repaint_of(&egui::Context::default()),
    );
    assert_eq!(panel.list.len(), 4, "다 읽은 뒤 항목이 모자라거나 겹쳤다");
    assert_eq!(
        panel.list.selected_paths(),
        vec![std::path::PathBuf::from(r"C:\Docs\z.txt")],
        "뒤쪽 조각에 든 항목의 선택이 사라졌다"
    );
}

#[test]
pub(super) fn 다른_폴더로_가는_열거는_첫_조각부터_그린다() {
    // 음성 짝 — 버퍼링은 같은 폴더 재열거에만 건다. 새 폴더는 종전대로 점진 표시다(FR-69)
    let mut icons = IconCache::new();
    let mut panel = docs_panel(&mut icons);
    panel.pending_dir = std::path::PathBuf::from(r"C:\Other");
    panel.pending_nav = PendingNav::Push;

    panel.apply_partial(batch(&["x.txt"]), &mut icons);
    assert_eq!(panel.dir(), std::path::Path::new(r"C:\Other"));
    assert_eq!(panel.list.len(), 2, "새 폴더의 첫 조각이 그려지지 않았다");
}

#[test]
pub(super) fn 폴더를_옮기면_썸네일을_놓는다() {
    // 이 해제는 `ThumbnailCache`의 세대를 올리는 유일한 지점이기도 하다 —
    // 죽으면 떠난 폴더의 썸네일이 계속 남고(NFR-9), 늦게 도착한 결과도 못 거른다.
    // 커밋을 먼저 하고 비교하면 항상 같아져 이 경로가 통째로 죽는다(F-7 B1)
    let mut icons = IconCache::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    commit_dir(&mut panel, r"C:\Users", &mut icons);

    panel.thumbs.accept_for_test(
        std::path::PathBuf::from(r"C:\Users\사진.jpg"),
        Some(sample_thumb()),
    );
    assert_eq!(panel.thumbs.len(), 1, "사전 준비 실패");

    commit_dir(&mut panel, r"C:\Windows", &mut icons);
    assert_eq!(
        panel.thumbs.len(),
        0,
        "폴더를 옮겼는데 이전 폴더의 썸네일이 남았다"
    );
}

#[test]
pub(super) fn 탭을_바꿔_폴더가_달라져도_썸네일을_놓는다() {
    // 탭 전환은 `tabs.switch`로 **활성 탭을 먼저 바꾼 뒤** 그 경로를 읽는다 —
    // 커밋 직전 경로와 비교하는 방식이면 이 경로만 빠져나간다(F-7 m1).
    // 그래서 판정을 캐시(`set_folder`)로 옮겼고, 이 테스트가 그것을 지킨다
    let mut icons = IconCache::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    commit_dir(&mut panel, r"C:\Users", &mut icons);
    panel.thumbs.accept_for_test(
        std::path::PathBuf::from(r"C:\Users\사진.jpg"),
        Some(sample_thumb()),
    );

    // 다른 폴더를 보는 탭을 더한다 — `add`가 그 탭을 곧바로 활성으로 만든다
    panel
        .tabs
        .add(crate::panel::tabs::TabState::new(std::path::PathBuf::from(
            r"C:\Windows",
        )));
    commit_dir(&mut panel, r"C:\Windows", &mut icons);
    assert_eq!(
        panel.thumbs.len(),
        0,
        "탭을 바꿔 폴더가 달라졌는데 이전 폴더의 썸네일이 남았다"
    );

    // 되돌아가는 전환도 같아야 한다 — 새 폴더 썸네일을 담아 두고 원래 탭으로 돌아간다
    panel.thumbs.accept_for_test(
        std::path::PathBuf::from(r"C:\Windows\그림.png"),
        Some(sample_thumb()),
    );
    assert!(panel.tabs.switch(0), "첫 탭으로 되돌아가지 못했다");
    commit_dir(&mut panel, r"C:\Users", &mut icons);
    assert_eq!(panel.thumbs.len(), 0, "되돌아가는 전환에서 남았다");
}

#[test]
pub(super) fn 같은_폴더를_다시_읽으면_썸네일을_지킨다() {
    // 감시 갱신(FR-10)은 같은 폴더를 다시 읽는다 — 그때마다 버리면
    // 다른 앱이 파일 하나만 만들어도 폴더 전체를 다시 만들게 된다
    let mut icons = IconCache::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    commit_dir(&mut panel, r"C:\Users", &mut icons);
    panel.thumbs.accept_for_test(
        std::path::PathBuf::from(r"C:\Users\사진.jpg"),
        Some(sample_thumb()),
    );

    commit_dir(&mut panel, r"C:\Users", &mut icons); // 감시 갱신
    assert_eq!(panel.thumbs.len(), 1, "같은 폴더인데 썸네일을 버렸다");
}

#[test]
pub(super) fn 썸네일을_올린_프레임은_곧바로_다시_그리라고_알린다() {
    // egui는 입력이 없으면 프레임을 돌리지 않는다 — 이 신호가 빠지면 워커가 늦게 준
    // 썸네일이 사용자가 마우스를 움직일 때까지 형식 아이콘에 머문다 (F-8에서 실제로 그랬다)
    let ctx = egui::Context::default();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    panel.thumbs.accept_for_test(
        std::path::PathBuf::from(r"C:\Users\사진.jpg"),
        Some(sample_thumb()),
    );

    panel.thumb_textures.sync(&ctx, &panel.thumbs);
    assert_eq!(panel.thumb_textures.len(), 1, "텍스처가 올라가지 않았다");
    assert_eq!(
        panel.poll_thumbnails(),
        None,
        "할 일이 없는데도 다시 그리라고 알렸다"
    );
}

#[test]
pub(super) fn 패널_안에서_같은_위젯_id가_두_번_쓰이지_않는다() {
    // 탭 스트립·폴더 트리·파일 목록이 각자 스크롤 영역을 갖는데, 이들이 같은 id를 쓰면
    // 스크롤 위치가 서로 섞인다(화면에는 빨간 경고로 드러난다)
    assert!(
        draw_panel(false).is_empty(),
        "위젯 ID 충돌(트리 숨김): {:?}",
        draw_panel(false)
    );
    assert!(
        draw_panel(true).is_empty(),
        "위젯 ID 충돌(트리 표시): {:?}",
        draw_panel(true)
    );
}

#[test]
pub(super) fn 로컬_상위_이동을_더블클릭하면_위_폴더로_간다() {
    let repaint = crate::ui::repaint::Repaint::noop();
    let mut icons = IconCache::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    // 열거 결과가 도착한 것처럼 커밋시킨다 — 목록을 채우는 실제 경로를 그대로 지난다
    panel.start_load(
        std::path::PathBuf::from(r"C:\Users\Public"),
        PendingNav::Push,
        &repaint,
    );
    panel.apply_enumerated(
        EnumOutcome::Ok(vec![local_entry("Documents", true)]),
        &mut icons,
        &mut crate::panel::dir_cache::DirCache::new(),
        &crate::ui::egui_view::repaint_of(&egui::Context::default()),
    );

    let names: Vec<String> = match panel.list.model() {
        crate::ui::file_list::ListModel::Local(rows) => {
            rows.iter().map(|e| e.name_string()).collect()
        }
        crate::ui::file_list::ListModel::Remote(_) | crate::ui::file_list::ListModel::Zip(_) => {
            Vec::new()
        }
    };
    assert_eq!(names, vec!["..", "Documents"], "첫 줄이 상위 이동이 아니다");
    assert_eq!(
        panel.list.counts(),
        (1, 0),
        "상위 이동 줄을 폴더로 세면 개수가 실제와 달라진다"
    );

    // 첫 줄을 더블클릭하면 위 폴더를 읽으러 간다 — `C:\Users\Public\..`이 아니다
    panel.handle_list_action(FileListAction::Open(0), &repaint);
    assert_eq!(panel.pending_dir, std::path::PathBuf::from(r"C:\Users"));
}

#[test]
pub(super) fn 원격_탭에서는_셸_메뉴를_요청하지_않는다() {
    // 셸은 로컬 PIDL만 다룬다 (D21)
    let repaint = crate::ui::repaint::Repaint::noop();
    let mut panel = panel_with_remote_tab("/var/www");
    let request = panel.handle_list_action(
        FileListAction::Context {
            index: None,
            pos: crate::ui::egui_view::point(egui::pos2(0.0, 0.0)),
        },
        &repaint,
    );
    assert!(request.is_none(), "원격 탭에서 셸 메뉴가 요청됐다");

    // 항목 열기도 로컬 경로를 만들지 않는다
    let opened = panel.handle_list_action(FileListAction::Open(0), &repaint);
    assert!(opened.is_none());
    assert!(!panel.load.is_loading());
}

#[test]
pub(super) fn 원격_탭에는_사이트_이름과_단계_배지가_함께_보인다() {
    // 인벤토리 #11~13 — 이름은 사이트 설정에서, 배지 문구는 단계에서 온다 (Acceptance ①).
    // 탭이 이름 사본을 들면 `이름 바꾸기(R)` 뒤에 탭만 옛 이름으로 남는다
    let 빈_탭 = remote_screen_texts(TabPhase::New);
    assert!(
        빈_탭.iter().any(|t| t == "배포 서버"),
        "사이트 이름이 탭에 없다: {빈_탭:?}"
    );
    assert!(
        빈_탭.iter().any(|t| t == "연결 없음"),
        "미연결 배지가 없다: {빈_탭:?}"
    );
    assert!(
        remote_screen_texts(TabPhase::Connecting)
            .iter()
            .any(|t| t == "연결 중…"),
        "연결 중 배지가 없다"
    );
    // 연결되면 배지가 프로토콜 이름으로 바뀐다 (새 사이트의 기본값은 FTP다)
    assert!(
        remote_screen_texts(TabPhase::Ok).iter().any(|t| t == "ftp"),
        "연결됨 배지가 프로토콜을 보이지 않는다"
    );
}

#[test]
pub(super) fn 사이트를_아는_미연결_탭은_안내_대신_다시_연결을_보인다() {
    // 사용자 보고(2026-08-13): 재시작하면 원격 탭이 사이트·경로를 되찾고도 "주소창에
    // sftp://호스트 를 입력해 연결하세요"를 보였다 — 이미 아는 것을 다시 묻는 화면이다
    let 화면 = remote_screen_texts(TabPhase::New);
    assert!(
        화면.iter().any(|t| t == "다시 연결"),
        "다시 연결 버튼이 없다: {화면:?}"
    );
    for 사라져야_할_문구 in ["sftp://호스트", "끌어다 놓아도 됩니다"] {
        assert!(
            !화면.iter().any(|t| t.contains(사라져야_할_문구)),
            "'{사라져야_할_문구}'가 남아 있다: {화면:?}"
        );
    }
    // 붙을 사이트를 화면 밖(앱)이 알아낼 수 있어야 버튼이 일을 한다
    let (panel, _) = remote_panel_in(TabPhase::New);
    assert!(panel.active_site().is_some(), "탭이 사이트를 잃었다");
}

#[test]
pub(super) fn 사이트를_찾을_수_없는_탭에는_주소_안내가_남는다() {
    // 사이트를 지운 뒤 남은 탭은 붙을 곳을 모른다 — 그 탭에는 다시 알려 주어야 한다
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\테스트"));
    panel.tabs.add(crate::panel::tabs::TabState::remote(
        SiteId(999),
        RemotePath::new("/var/www"),
    ));
    let 화면 = drawn_texts(&draw_once(&mut panel, &SiteStore::new()));
    assert!(
        화면.iter().any(|t| t.contains("sftp://호스트")),
        "주소 안내가 사라졌다: {화면:?}"
    );
    assert!(
        !화면.iter().any(|t| t == "다시 연결"),
        "붙을 곳을 모르는데 다시 연결을 보인다: {화면:?}"
    );
}

#[test]
pub(super) fn 단계마다_본문이_통째로_달라진다() {
    // README §4·§5 — 연결 전·중·실패에 목록 대신 그 단계의 화면이 보인다 (Acceptance ①③④)
    // 사이트를 아는 미연결 탭에는 `다시 연결` 버튼이 선다 (아래 두 테스트가 자세히 본다)
    let 미연결 = remote_screen_texts(TabPhase::New);
    assert!(
        미연결.iter().any(|t| t == "다시 연결"),
        "미연결 화면에 다시 연결이 없다: {미연결:?}"
    );

    let 연결_중 = remote_screen_texts(TabPhase::Connecting);
    assert!(
        연결_중.iter().any(|t| t == "취소"),
        "연결 중 취소 버튼이 없다: {연결_중:?}"
    );

    let 실패 = remote_screen_texts(TabPhase::Error {
        message: "530 Login incorrect".to_owned(),
        kind: crate::remote::types::FailureKind::Auth,
    });
    for 문구 in [
        "연결하지 못했습니다",
        "재시도",
        "설정 열기",
        "서버 로그 보기",
    ] {
        assert!(
            실패.iter().any(|t| t.contains(문구)),
            "실패 화면에 '{문구}'가 없다: {실패:?}"
        );
    }
    assert!(
        실패.iter().any(|t| t.contains("530 Login incorrect")),
        "서버가 준 사유가 보이지 않는다: {실패:?}"
    );
}

#[test]
pub(super) fn 연결되지_않은_원격_패널은_항목_수를_모른다고_보인다() {
    // 인벤토리 #95 — `폴더 0 파일 0`으로 보이면 "빈 폴더"라는 없는 말을 하게 된다
    for phase in [
        TabPhase::New,
        TabPhase::Connecting,
        TabPhase::Error {
            message: "530".to_owned(),
            kind: crate::remote::types::FailureKind::Auth,
        },
    ] {
        let texts = remote_screen_texts(phase.clone());
        assert!(
            texts
                .iter()
                .any(|t| t == crate::ui::remote_states::UNKNOWN_COUNT),
            "{phase:?}에서 `—`가 보이지 않는다: {texts:?}"
        );
        assert!(
            !texts.iter().any(|t| is_item_count(t)),
            "{phase:?}인데 항목 수를 세어 보였다: {texts:?}"
        );
    }
    // 연결되면 보통의 항목 수로 돌아온다
    let 연결됨 = remote_screen_texts(TabPhase::Ok);
    assert!(
        연결됨.iter().any(|t| is_item_count(t)),
        "연결됐는데 항목 수가 없다: {연결됨:?}"
    );
}

#[test]
pub(super) fn 원격_탭_화면에서도_위젯_id가_겹치지_않는다() {
    // Acceptance ⑧ — 단계별 화면이 목록 자리에 들어와도 id 공간이 섞이면 안 된다
    for phase in [
        TabPhase::New,
        TabPhase::Connecting,
        TabPhase::Error {
            message: "530".to_owned(),
            kind: crate::remote::types::FailureKind::Auth,
        },
        TabPhase::Ok,
    ] {
        let (mut panel, sites) = remote_panel_in(phase.clone());
        let clashes = id_clash_warnings(&draw_once(&mut panel, &sites));
        assert!(
            clashes.is_empty(),
            "{phase:?}에서 위젯 ID 충돌: {clashes:?}"
        );
    }
}

#[test]
pub(super) fn 우클릭_요청은_폴더_여부를_목록과_같은_차례로_싣는다() {
    // 메뉴의 `즐겨찾기에 추가`·`새 탭에서 열기`가 그 값으로 열릴지를 가린다 (FR-8 재개정).
    // **받는 쪽에서 `is_dir()`을 부르면 UI 스레드가 파일시스템을 묻게 되므로** 목록이
    // 이미 아는 값을 실어 보낸다 — 그 짝이 어긋나면 엉뚱한 항목을 폴더로 보게 된다
    let (mut panel, ctx) = panel_with_local_rows(
        r"C:\테스트",
        vec![local_entry("하위", true), local_entry("보고서.txt", false)],
    );
    let request = panel
        .handle_list_action(
            FileListAction::Context {
                index: Some(1),
                pos: crate::ui::egui_view::point(egui::pos2(0.0, 0.0)),
            },
            &crate::ui::egui_view::repaint_of(&ctx),
        )
        .expect("로컬 탭에서는 요청이 만들어져야 한다");
    // 목록이 주는 짝을 그대로 갈라 실은 것이다 — 길이도 차례도 같다
    let 고른것 = panel.selected_local();
    assert_eq!(request.items.len(), request.dirs.len(), "짝이 어긋났다");
    assert_eq!(
        request.items,
        고른것
            .iter()
            .map(|(path, _)| path.clone())
            .collect::<Vec<_>>()
    );
    assert_eq!(
        request.dirs,
        고른것.iter().map(|(_, is_dir)| *is_dir).collect::<Vec<_>>()
    );

    // 빈 곳 우클릭이면 둘 다 빈다 — 배경 메뉴라 대상이 없다
    let 배경 = panel
        .handle_list_action(
            FileListAction::Context {
                index: None,
                pos: crate::ui::egui_view::point(egui::pos2(0.0, 0.0)),
            },
            &crate::ui::egui_view::repaint_of(&ctx),
        )
        .expect("배경 메뉴도 요청은 만들어진다");
    assert!(배경.items.is_empty() && 배경.dirs.is_empty());
}

#[test]
pub(super) fn 원격_목록의_우클릭은_셸_메뉴를_띄우지_않는다() {
    // Acceptance ⑤ — 셸 메뉴는 로컬 경로가 있어야 뜬다(D21). 원격 탭에서는 자체 메뉴다
    let mut panel = PanelState::new(PathBuf::from(r"C:\"));
    let pos = egui::pos2(120.0, 80.0);

    let repaint = crate::ui::repaint::Repaint::noop();
    let request = panel.handle_list_action(
        FileListAction::Context {
            index: Some(0),
            pos: crate::ui::egui_view::point(pos),
        },
        &repaint,
    );
    assert!(request.is_some(), "로컬 탭에서는 셸 메뉴를 청해야 한다");
    assert!(panel.remote_menu_at.is_none(), "로컬 탭에 원격 메뉴가 떴다");

    panel.open_remote_tab(SiteId(1), RemotePath::new("/var/www"));
    let request = panel.handle_list_action(
        FileListAction::Context {
            index: Some(0),
            pos: crate::ui::egui_view::point(pos),
        },
        &repaint,
    );
    assert!(request.is_none(), "원격 탭에서 셸 메뉴를 청했다");
    assert_eq!(
        panel.remote_menu_at,
        Some(crate::ui::egui_view::point(pos)),
        "원격 메뉴가 뜨지 않았다"
    );
}

#[test]
pub(super) fn 권한이_없으면_그_폴더로_옮기고_목록_자리에_사유를_적는다() {
    // 2026-08-16 사용자 요청 — 종전에는 이전 목록을 그대로 둔 채 상태 줄에만 사유를 적어,
    // 주소창·트리가 가리키는 곳과 목록이 갈렸다
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let mut icons = IconCache::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    // 첫 프레임의 시작 열거를 걸지 않는다 — 그 결과가 오면 이 시험이 만든 상태를 덮는다
    panel.deferred_start = None;
    commit_dir(&mut panel, r"C:\Users", &mut icons);

    let denied = std::path::PathBuf::from(r"C:\Documents and Settings");
    panel.pending_dir = denied.clone();
    panel.pending_nav = PendingNav::Push;
    panel.apply_enumerated(
        EnumOutcome::AccessDenied,
        &mut icons,
        &mut crate::panel::dir_cache::DirCache::new(),
        &crate::ui::egui_view::repaint_of(&egui::Context::default()),
    );

    assert_eq!(
        panel.tabs.active().source.local_path(),
        Some(denied.as_path()),
        "권한이 막힌 폴더로 옮기지 않았다"
    );
    assert!(
        panel.status.is_empty(),
        "상태 줄에 사유가 남았다: {}",
        panel.status
    );
    assert_eq!(panel.list.counts(), (0, 0), "이전 목록이 남았다");
    assert_eq!(
        panel.blocked_hint(),
        Some("이 폴더를 열 권한이 없어 내용을 표시할 수 없습니다"),
        "사유를 적을 상태가 아니다"
    );
    assert!(panel.watch.is_none(), "읽지 못한 폴더를 감시하고 있다");

    // 그린 화면에도 그 말이 있다 — 판정 헬퍼만 보면 그리기가 죽어도 통과한다(F-7 B1)
    let texts = drawn_texts(&draw_once(&mut panel, &SiteStore::new()));
    assert!(
        texts
            .iter()
            .any(|text| text == "이 폴더를 열 권한이 없어 내용을 표시할 수 없습니다"),
        "목록 자리에 사유가 없다: {texts:?}"
    );
    assert!(
        !texts.iter().any(|text| text.contains("권한이 없습니다")),
        "상태 줄 문구가 남아 있다: {texts:?}"
    );

    // 안내는 `..` 줄과 겹치지 않는다 — 겹치면 두 글이 포개져 둘 다 읽히지 않는다
    // (2026-08-16 사용자 보고)
    let placed = drawn_text_positions(&draw_once(&mut panel, &SiteStore::new()));
    let 안내 = placed
        .iter()
        .find(|(text, _)| text.starts_with("이 폴더를 열 권한이"))
        .expect("권한 안내")
        .1;
    let 첫줄 = placed
        .iter()
        .find(|(text, _)| text == "..")
        .expect("`..` 줄")
        .1;
    assert!(
        안내.y > 첫줄.y + crate::ui::list_details::ROW_HEIGHT,
        "안내가 `..` 줄과 겹친다 (안내 {}, 첫 줄 {})",
        안내.y,
        첫줄.y
    );

    // 읽어 낸 폴더로 옮기면 안내는 사라진다
    commit_dir(&mut panel, r"C:\Users", &mut icons);
    assert!(panel.blocked_hint().is_none(), "안내가 그대로 남았다");
}

/// 열거 실패 하나를 겪은 패널을 돌려준다 — 사유별 시험이 같은 무대를 쓴다
pub(super) fn panel_after_failure(
    outcome: EnumOutcome,
    icons: &mut IconCache,
) -> (PanelState, std::path::PathBuf) {
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    // 첫 프레임의 시작 열거를 걸지 않는다 — 그 결과가 오면 이 시험이 만든 상태를 덮는다
    panel.deferred_start = None;
    commit_dir(&mut panel, r"C:\Users", icons);

    let target = std::path::PathBuf::from(r"Z:\");
    panel.pending_dir = target.clone();
    panel.pending_nav = PendingNav::Push;
    panel.apply_enumerated(
        outcome,
        icons,
        &mut crate::panel::dir_cache::DirCache::new(),
        &crate::ui::egui_view::repaint_of(&egui::Context::default()),
    );
    (panel, target)
}

#[test]
pub(super) fn 네트워크가_끊기면_그_경로로_옮기고_목록_자리에_사유를_적는다() {
    // T2 Acceptance — 종전에는 이전 폴더의 목록이 그대로 남아, 트리에서 끊긴 드라이브를
    // 눌러도 오른쪽에는 엉뚱한 폴더가 보였다 (2026-08-17 사용자 요청)
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let mut icons = IconCache::new();
    let (mut panel, target) = panel_after_failure(EnumOutcome::Error { network: true }, &mut icons);

    assert_eq!(
        panel.tabs.active().source.local_path(),
        Some(target.as_path()),
        "끊긴 드라이브로 옮기지 않았다"
    );
    assert!(
        panel.status.is_empty(),
        "상태 줄에 사유가 남았다: {}",
        panel.status
    );
    assert_eq!(panel.list.counts(), (0, 0), "이전 목록이 남았다");
    assert!(panel.watch.is_none(), "읽지 못한 폴더를 감시하고 있다");

    // 그린 화면에도 그 말이 있다 — 판정 헬퍼만 보면 그리기가 죽어도 통과한다(F-7 B1)
    let texts = drawn_texts(&draw_once(&mut panel, &SiteStore::new()));
    assert!(
        texts
            .iter()
            .any(|text| text == "네트워크 드라이브에 연결할 수 없어 내용을 표시할 수 없습니다"),
        "목록 자리에 네트워크 사유가 없다: {texts:?}"
    );
}

#[test]
pub(super) fn 그_밖의_열기_실패도_같은_자리에_사유를_적는다() {
    // T2 Acceptance — 네트워크가 아닌 실패는 문구만 다르고 처리는 같다
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let mut icons = IconCache::new();
    let (mut panel, target) =
        panel_after_failure(EnumOutcome::Error { network: false }, &mut icons);

    assert_eq!(
        panel.tabs.active().source.local_path(),
        Some(target.as_path()),
        "실패한 경로로 옮기지 않았다"
    );
    assert!(panel.status.is_empty(), "상태 줄에 사유가 남았다");
    let texts = drawn_texts(&draw_once(&mut panel, &SiteStore::new()));
    assert!(
        texts
            .iter()
            .any(|text| text == "이 폴더를 여는 중 문제가 생겨 내용을 표시할 수 없습니다"),
        "목록 자리에 일반 실패 사유가 없다: {texts:?}"
    );
}

#[test]
pub(super) fn 찾을_수_없는_폴더는_현_위치를_지킨다() {
    // T2 Acceptance — 실재하지 않는 곳에는 옮길 자리가 없어 종전 규칙을 지킨다.
    // 사유는 목록 자리가 아니라 상태 줄에 적힌다
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let mut icons = IconCache::new();
    let here = std::path::PathBuf::from(r"C:\Users");
    let (panel, _) = panel_after_failure(EnumOutcome::NotFound, &mut icons);

    assert_eq!(
        panel.tabs.active().source.local_path(),
        Some(here.as_path()),
        "없는 폴더로 옮겼다"
    );
    assert!(
        panel.status.contains("찾을 수 없습니다"),
        "상태 줄에 사유가 없다: {}",
        panel.status
    );
    assert!(
        panel.blocked_hint().is_none(),
        "목록 자리에 사유를 적을 상태가 됐다"
    );
}

#[test]
pub(super) fn 즐겨찾기는_드라이브_뿌리보다_위에_구분선과_함께_선다() {
    // FR-56 — 트리 맨 위가 바로가기 자리다. 구분선이 그 아래를 가른다
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\"));
    panel.tree_visible = true;
    panel.deferred_start = None;
    let favorites = [user_favorite(r"D:\작업"), user_favorite(r"C:\Users")];

    let output = draw_once_with_favorites(&mut panel, &SiteStore::new(), &favorites);
    let texts = drawn_text_positions(&output);

    let 작업 = texts
        .iter()
        .find(|(text, pos)| text == "작업" && pos.x < TREE_WIDTH)
        .expect("즐겨찾기 `작업` 줄")
        .1;
    let users = texts
        .iter()
        .find(|(text, pos)| text == "Users" && pos.x < TREE_WIDTH)
        .expect("즐겨찾기 `Users` 줄")
        .1;
    // 더한 차례 그대로다 (사용자 결정: 이름순이 아니다)
    assert!(작업.y < users.y, "추가한 차례가 뒤바뀌었다");

    // 드라이브 뿌리는 그 아래에 선다 — 주소창에도 `C:\` 같은 경로가 있어 **트리 구역만** 본다
    // (트리는 상태 줄 아래에서 시작한다)
    let 토글 = texts
        .iter()
        .find(|(text, _)| text == TREE_TOGGLE_ICON)
        .expect("트리 토글 아이콘")
        .1;
    let 이름들 = drive_labels();
    let 드라이브 = texts
        .iter()
        .filter(|(text, pos)| {
            pos.x < TREE_WIDTH && pos.y > 토글.y && 이름들.iter().any(|(_, label)| label == text)
        })
        .map(|(_, pos)| pos.y)
        .fold(f32::INFINITY, f32::min);
    assert!(
        드라이브.is_finite(),
        "드라이브 뿌리가 그려지지 않았다: {texts:?}"
    );
    assert!(
        users.y < 드라이브,
        "즐겨찾기가 드라이브 아래로 내려갔다 (즐겨찾기 {}, 드라이브 {드라이브})",
        users.y
    );
}

#[test]
pub(super) fn 즐겨찾기가_없으면_구분선도_그리지_않는다() {
    // 사용자 결정 — 쓰지 않는 사람의 화면은 지금과 똑같아야 한다
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\"));
    panel.tree_visible = true;
    panel.deferred_start = None;

    let 빈_즐겨찾기 = separator_count(&draw_once_with_favorites(
        &mut panel,
        &SiteStore::new(),
        &[],
    ));
    let 한_건 = separator_count(&draw_once_with_favorites(
        &mut panel,
        &SiteStore::new(),
        &[user_favorite(r"D:\작업")],
    ));

    assert_eq!(
        한_건,
        빈_즐겨찾기 + 1,
        "즐겨찾기 구분선이 하나 늘지 않았다 (빈 {빈_즐겨찾기}, 한 건 {한_건})"
    );
}

#[test]
pub(super) fn 원격_트리에는_즐겨찾기가_서지_않는다() {
    // 사용자 명시 제외 — 원격 패널에서는 바로가기 자체가 뜻이 없다(로컬 경로다)
    let (mut panel, sites) = remote_panel_in(TabPhase::Ok);
    panel.tree_visible = true;
    let favorites = [user_favorite(r"D:\작업")];

    let texts = drawn_texts(&draw_once_with_favorites(&mut panel, &sites, &favorites));

    assert!(
        !texts.iter().any(|text| text == "작업"),
        "원격 트리에 즐겨찾기가 그려졌다: {texts:?}"
    );
}

#[test]
pub(super) fn 즐겨찾기를_끌어_차례를_바꾼다() {
    // FR-56 acceptance ⓐ — 셋째를 첫째 위로 끈다.
    // `FavoriteStore::reorder`를 직접 부르면 트리의 드래그 판정이 시험을 비켜간다
    let favorites = [
        user_favorite(r"D:\하나"),
        user_favorite(r"D:\둘"),
        user_favorite(r"D:\셋"),
    ];
    let mut harness = FavoriteHarness::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\"));
    panel.tree_visible = true;
    panel.deferred_start = None;

    let first = harness.frame(&mut panel, &favorites);
    let spot = |output: &eframe::egui::FullOutput, name: &str| {
        drawn_text_positions(output)
            .into_iter()
            .find(|(text, pos)| text == name && pos.x < TREE_WIDTH)
            .map(|(_, pos)| egui::pos2(pos.x + 8.0, pos.y + 6.0))
    };
    let 셋 = spot(&first, "셋").expect("셋째 줄");
    let 하나 = spot(&first, "하나").expect("첫째 줄");

    // 누르고 → 임계를 넘겨 위로 끌고 → 첫째 줄 위쪽에서 놓는다
    let 놓는_자리 = egui::pos2(하나.x, 하나.y - 6.0);
    let mut picked = None;
    for (time, event) in [
        // **누르기 전에 그 자리로 옮긴다** — 포인터 자리를 모른 채 누르면 egui가 끌기의
        // 출발점을 잡지 못한다
        (0.00, egui::Event::PointerMoved(셋)),
        (0.05, press_at(셋, true)),
        (
            0.10,
            egui::Event::PointerMoved(egui::pos2(놓는_자리.x, (셋.y + 놓는_자리.y) / 2.0)),
        ),
        (0.15, egui::Event::PointerMoved(놓는_자리)),
        (0.20, press_at(놓는_자리, false)),
    ] {
        let input = egui::RawInput {
            time: Some(time),
            events: vec![event],
            ..Default::default()
        };
        let (_, action) = harness.draw(&mut panel, &favorites, input);
        picked = picked.or(action);
    }

    assert_eq!(
        picked,
        Some(FavoriteAction::Reorder { from: 2, to: 0 }),
        "끌어 놓았는데 차례 바꾸기가 올라오지 않았다"
    );
}

#[test]
pub(super) fn 임계를_넘기_전에는_클릭으로_처리된다() {
    // FR-56 acceptance ⓒ — 조금 흔들린 클릭이 재정렬이 되면 폴더 이동이 사라진다
    let favorite = std::path::PathBuf::from(r"D:\하나");
    let favorites = [user_favorite(r"D:\하나"), user_favorite(r"D:\둘")];
    let mut harness = FavoriteHarness::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\"));
    panel.tree_visible = true;
    panel.deferred_start = None;

    let first = harness.frame(&mut panel, &favorites);
    let spot = drawn_text_positions(&first)
        .into_iter()
        .find(|(text, pos)| text == "하나" && pos.x < TREE_WIDTH)
        .expect("첫째 줄")
        .1;
    let spot = egui::pos2(spot.x + 8.0, spot.y + 6.0);

    // 임계(8.0)보다 덜 움직인다
    let 살짝 = egui::pos2(spot.x + 2.0, spot.y + 1.0);
    let mut picked = None;
    for (time, event) in [
        (0.00, press_at(spot, true)),
        (0.05, egui::Event::PointerMoved(살짝)),
        (0.10, press_at(살짝, false)),
    ] {
        let input = egui::RawInput {
            time: Some(time),
            events: vec![event],
            ..Default::default()
        };
        let (_, action) = harness.draw(&mut panel, &favorites, input);
        picked = picked.or(action);
    }

    assert_eq!(picked, None, "임계를 못 넘었는데 차례가 바뀌었다");
    assert_eq!(
        panel.pending_dir, favorite,
        "클릭으로 그 폴더에 가지 않았다"
    );
}

#[test]
pub(super) fn 사라진_즐겨찾기는_눌러도_옮겨가지_않는다() {
    // FR-56 — 없는 곳으로 옮기려다 실패하는 것보다 흐린 글씨로 「지금은 갈 수 없다」를
    // 보이는 편이 낫다. 줄 자체는 남아 있어 우클릭 `해제`로 뺄 수 있다
    fn press(pos: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    let favorite = std::path::PathBuf::from(r"D:\작업");
    let favorites = [missing_favorite(r"D:\작업")];
    let sites = SiteStore::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\"));
    panel.tree_visible = true;
    panel.deferred_start = None;

    let ctx = egui::Context::default();
    let mut icons = crate::fs::icons::IconCache::new();
    let mut textures = crate::ui::icon_tex::IconTextures::inline();
    let tree_cache = crate::remote::tree_cache::TreeCache::new();
    let draw = |input: egui::RawInput,
                panel: &mut PanelState,
                icons: &mut crate::fs::icons::IconCache,
                textures: &mut crate::ui::icon_tex::IconTextures| {
        let remote = RemoteView {
            sites: &sites,
            connected: &[],
            tree: &tree_cache,
        };
        ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let inner = ui.ctx().clone();
                textures.begin_frame();
                panel.show(
                    ui,
                    &inner,
                    icons,
                    textures,
                    remote,
                    PanelMenuState::for_panes(1),
                    crate::ui::tabs::TransferTargets::default(),
                    &favorites,
                    drive_rows(),
                );
            });
        })
    };

    let first = draw(Default::default(), &mut panel, &mut icons, &mut textures);
    let spot = drawn_text_positions(&first)
        .into_iter()
        .find(|(text, pos)| text == "작업" && pos.x < TREE_WIDTH)
        .expect("사라진 즐겨찾기도 줄은 그대로 선다")
        .1;
    let spot = egui::pos2(spot.x + 8.0, spot.y + 6.0);

    for pressed in [true, false] {
        let input = egui::RawInput {
            events: vec![press(spot, pressed)],
            ..Default::default()
        };
        draw(input, &mut panel, &mut icons, &mut textures);
    }
    assert_ne!(
        panel.pending_dir, favorite,
        "사라진 즐겨찾기를 눌렀는데 그 폴더로 향했다"
    );
}

#[test]
pub(super) fn 즐겨찾기를_누르면_그_폴더로_옮겨간다() {
    // 바로가기의 본래 목적 — 그 줄을 실제로 눌러 활성 탭이 그리로 가는지 본다.
    // `navigate`를 직접 부르면 트리의 클릭 처리(그 줄 → `TreeChoice` → 이동)가 시험을 비켜간다
    fn press(pos: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    let favorite = std::path::PathBuf::from(r"D:\작업");
    let favorites = [user_favorite(r"D:\작업")];
    let sites = SiteStore::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\"));
    panel.tree_visible = true;
    panel.deferred_start = None;

    // 첫 프레임 — 즐겨찾기 줄이 어디에 그려졌는지 얻는다
    let ctx = egui::Context::default();
    let mut icons = crate::fs::icons::IconCache::new();
    let mut textures = crate::ui::icon_tex::IconTextures::inline();
    let tree_cache = crate::remote::tree_cache::TreeCache::new();
    let draw = |input: egui::RawInput,
                panel: &mut PanelState,
                icons: &mut crate::fs::icons::IconCache,
                textures: &mut crate::ui::icon_tex::IconTextures| {
        let remote = RemoteView {
            sites: &sites,
            connected: &[],
            tree: &tree_cache,
        };
        ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let inner = ui.ctx().clone();
                textures.begin_frame();
                panel.show(
                    ui,
                    &inner,
                    icons,
                    textures,
                    remote,
                    PanelMenuState::for_panes(1),
                    crate::ui::tabs::TransferTargets::default(),
                    &favorites,
                    drive_rows(),
                );
            });
        })
    };

    let first = draw(Default::default(), &mut panel, &mut icons, &mut textures);
    let spot = drawn_text_positions(&first)
        .into_iter()
        .find(|(text, pos)| text == "작업" && pos.x < TREE_WIDTH)
        .expect("즐겨찾기 줄")
        .1;
    // 글의 왼쪽 위 자리다 — 글자 높이의 절반쯤 내려 그 줄 한가운데를 누른다
    let spot = egui::pos2(spot.x + 8.0, spot.y + 6.0);
    assert_ne!(
        panel.pending_dir, favorite,
        "누르기도 전에 그 폴더로 향했다"
    );

    for (time, event) in [(0.05, press(spot, true)), (0.10, press(spot, false))] {
        let input = egui::RawInput {
            time: Some(time),
            events: vec![event],
            ..Default::default()
        };
        let _ = draw(input, &mut panel, &mut icons, &mut textures);
    }

    assert_eq!(
        panel.pending_dir, favorite,
        "즐겨찾기를 눌렀는데 그 폴더로 열거를 걸지 않았다"
    );
    assert!(
        matches!(panel.pending_nav, PendingNav::Push),
        "히스토리에 쌓지 않았다"
    );
}
/// 즐겨찾기를 든 패널을 프레임 단위로 그린다 — 우클릭 메뉴처럼 **두 프레임에 걸쳐**
/// 일어나는 일을 보는 시험들이 쓴다(메뉴는 우클릭을 받은 다음 프레임에 그려진다)
pub(super) struct FavoriteHarness {
    ctx: egui::Context,
    icons: IconCache,
    textures: crate::ui::icon_tex::IconTextures,
    tree: crate::remote::tree_cache::TreeCache,
    sites: SiteStore,
}

impl FavoriteHarness {
    fn new() -> FavoriteHarness {
        FavoriteHarness {
            ctx: egui::Context::default(),
            icons: IconCache::new(),
            textures: crate::ui::icon_tex::IconTextures::inline(),
            tree: crate::remote::tree_cache::TreeCache::new(),
            sites: SiteStore::new(),
        }
    }

    /// 한 프레임 그리고 화면과 그 프레임의 결과를 함께 돌려준다
    fn draw(
        &mut self,
        panel: &mut PanelState,
        favorites: &[FavoriteEntry],
        input: egui::RawInput,
    ) -> (eframe::egui::FullOutput, Option<FavoriteAction>) {
        let remote = RemoteView {
            sites: &self.sites,
            connected: &[],
            tree: &self.tree,
        };
        let (icons, textures) = (&mut self.icons, &mut self.textures);
        let mut picked = None;
        let output = self.ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let inner = ui.ctx().clone();
                // 앱과 같은 자리에서 프레임 상한을 푼다 — 이 하네스는 한 인스턴스로 여러
                // 프레임을 그리므로, 빠뜨리면 텍스처 8개가 하네스 수명 전체의 상한이 된다
                textures.begin_frame();
                let outcome = panel.show(
                    ui,
                    &inner,
                    icons,
                    textures,
                    remote,
                    PanelMenuState::for_panes(1),
                    crate::ui::tabs::TransferTargets::default(),
                    favorites,
                    drive_rows(),
                );
                picked = outcome.favorite;
            });
        });
        (output, picked)
    }

    /// 아무 입력 없이 한 프레임 — 화면만 본다
    fn frame(
        &mut self,
        panel: &mut PanelState,
        favorites: &[FavoriteEntry],
    ) -> eframe::egui::FullOutput {
        self.draw(panel, favorites, Default::default()).0
    }

    /// 그 자리를 누르고 뗀다 — 마지막 프레임의 결과를 돌려준다
    fn click(
        &mut self,
        panel: &mut PanelState,
        favorites: &[FavoriteEntry],
        at: egui::Pos2,
        button: egui::PointerButton,
        start: f64,
    ) -> (eframe::egui::FullOutput, Option<FavoriteAction>) {
        let mut last = None;
        for (step, pressed) in [(0.0, true), (0.05, false)] {
            let input = egui::RawInput {
                time: Some(start + step),
                events: vec![egui::Event::PointerButton {
                    pos: at,
                    button,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            };
            last = Some(self.draw(panel, favorites, input));
        }
        last.expect("두 프레임을 그렸다")
    }
}

#[test]
pub(super) fn 보기_버튼은_트리_토글_바로_오른쪽에_선다() {
    // 보기 전환 진입점이 상태 줄로 옮겨 왔다 — 버튼이 없으면 보기를 바꿀 마우스 길이 없다
    let mut harness = FavoriteHarness::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\"));
    panel.deferred_start = None;

    let texts = drawn_text_positions(&harness.frame(&mut panel, &[]));
    let 토글 = texts
        .iter()
        .find(|(text, _)| text == TREE_TOGGLE_ICON)
        .expect("트리 토글 아이콘")
        .1;
    let 보기 = texts
        .iter()
        .find(|(text, _)| text == VIEW_MODE_ICON)
        .expect("상태 줄에 보기 버튼이 없다")
        .1;
    assert!(보기.x > 토글.x, "보기 버튼이 트리 토글 왼쪽에 섰다");
    assert!(
        (보기.y - 토글.y).abs() < 4.0,
        "보기 버튼이 트리 토글과 다른 줄이다"
    );
}

#[test]
pub(super) fn 보기_버튼에서_고른_모드가_그_탭에_걸린다() {
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let mut harness = FavoriteHarness::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\"));
    panel.deferred_start = None;

    let first = harness.frame(&mut panel, &[]);
    let 보기 = drawn_text_positions(&first)
        .into_iter()
        .find(|(text, _)| text == VIEW_MODE_ICON)
        .expect("상태 줄에 보기 버튼이 없다")
        .1;
    harness.click(
        &mut panel,
        &[],
        egui::pos2(보기.x + 6.0, 보기.y + 6.0),
        egui::PointerButton::Primary,
        0.1,
    );
    // 떠 있는 영역은 첫 프레임에 자리만 잰다 — 한 프레임 더 그려야 항목이 보인다
    let opened = harness.frame(&mut panel, &[]);
    let 목록 = drawn_text_positions(&opened)
        .into_iter()
        .find(|(text, _)| text.trim() == "목록")
        .expect("보기 팝업에 `목록`이 없다")
        .1;
    harness.click(
        &mut panel,
        &[],
        egui::pos2(목록.x + 8.0, 목록.y + 6.0),
        egui::PointerButton::Primary,
        0.5,
    );
    assert_eq!(panel.view_mode(), ViewMode::List);
}

/// 트리 구역에 그려진 그 글의 한가운데 — 없으면 시험을 세운다
pub(super) fn tree_text_spot(output: &eframe::egui::FullOutput, label: &str) -> egui::Pos2 {
    let pos = drawn_text_positions(output)
        .into_iter()
        .find(|(text, pos)| text == label && pos.x < TREE_WIDTH)
        .unwrap_or_else(|| panic!("트리에 `{label}` 줄이 없다"))
        .1;
    // 글의 왼쪽 위 자리다 — 그 줄 한가운데를 겨눈다
    egui::pos2(pos.x + 8.0, pos.y + 6.0)
}

#[test]
pub(super) fn 트리_노드를_우클릭하면_즐겨찾기_메뉴가_뜬다() {
    // FR-56 — 등록 진입점이다. 아직 담기지 않은 폴더라 활성으로 뜬다
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let mut harness = FavoriteHarness::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\"));
    panel.tree_visible = true;
    panel.deferred_start = None;

    let first = harness.frame(&mut panel, &[]);
    // 주소창에도 `C:\` 같은 경로가 있어 **트리 구역만** 본다 — 트리는 상태 줄 아래에서
    // 시작하므로 토글 아이콘보다 아래인 것이 트리의 줄이다
    let texts = drawn_text_positions(&first);
    let 토글 = texts
        .iter()
        .find(|(text, _)| text == TREE_TOGGLE_ICON)
        .expect("트리 토글 아이콘")
        .1;
    let 이름들 = drive_labels();
    let 드라이브 = texts
        .iter()
        .find(|(text, pos)| {
            pos.x < TREE_WIDTH && pos.y > 토글.y && 이름들.iter().any(|(_, label)| label == text)
        })
        .expect("트리의 드라이브 줄")
        .1;
    let at = egui::pos2(드라이브.x + 8.0, 드라이브.y + 6.0);

    harness.click(&mut panel, &[], at, egui::PointerButton::Secondary, 0.05);
    let opened = harness.frame(&mut panel, &[]);

    let texts = drawn_texts(&opened);
    assert!(
        texts.iter().any(|text| text == "즐겨찾기에 담기"),
        "우클릭했는데 메뉴가 뜨지 않았다: {texts:?}"
    );
}

#[test]
pub(super) fn 즐겨찾기_줄의_메뉴는_해제다() {
    // 담긴 폴더에는 `해제`만 둔다 — 이미 담겨 있다는 것이 그 자리로 자명하다
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let mut harness = FavoriteHarness::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\"));
    panel.tree_visible = true;
    panel.deferred_start = None;
    let favorites = [user_favorite(r"D:\작업")];

    let first = harness.frame(&mut panel, &favorites);
    let at = tree_text_spot(&first, "작업");
    harness.click(
        &mut panel,
        &favorites,
        at,
        egui::PointerButton::Secondary,
        0.05,
    );
    let opened = harness.frame(&mut panel, &favorites);

    let texts = drawn_texts(&opened);
    assert!(
        texts.iter().any(|text| text == "해제"),
        "`해제`가 없다: {texts:?}"
    );
    assert!(
        !texts.iter().any(|text| text == "즐겨찾기에 담기"),
        "이미 담긴 줄에 `즐겨찾기에 담기`가 함께 떴다: {texts:?}"
    );
}

#[test]
pub(super) fn 즐겨찾기_목록_위에_제목이_선다() {
    // 사용자 결정 — 목록이 무엇인지 알리는 흐린 작은 글씨다
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\"));
    panel.tree_visible = true;
    panel.deferred_start = None;
    let favorites = [user_favorite(r"D:\작업")];

    let texts = drawn_text_positions(&draw_once_with_favorites(
        &mut panel,
        &SiteStore::new(),
        &favorites,
    ));

    let 제목 = texts
        .iter()
        .find(|(text, pos)| text == "즐겨찾기" && pos.x < TREE_WIDTH)
        .expect("제목 줄이 없다")
        .1;
    let 첫줄 = texts
        .iter()
        .find(|(text, pos)| text == "작업" && pos.x < TREE_WIDTH)
        .expect("즐겨찾기 `작업` 줄")
        .1;

    assert!(
        제목.y < 첫줄.y,
        "제목이 목록 위에 서지 않았다 (제목 {제목:?}, 첫 줄 {첫줄:?})"
    );
}

#[test]
pub(super) fn 기본_항목만_있어도_제목과_목록이_그려진다() {
    // 사용자 항목이 하나도 없는 첫 실행 화면 — 빈 목록이 아니므로 종전의
    // `아무것도 안 그림` 규칙에 걸리지 않는다
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\"));
    panel.tree_visible = true;
    panel.deferred_start = None;
    let favorites = [
        default_favorite(r"C:\Users\누구\Desktop", "바탕 화면"),
        default_favorite(r"C:\Users\누구\Downloads", "다운로드"),
    ];

    let output = draw_once_with_favorites(&mut panel, &SiteStore::new(), &favorites);
    let texts = drawn_texts(&output);

    for 기대 in ["즐겨찾기", "바탕 화면", "다운로드"] {
        assert!(
            texts.iter().any(|text| text == 기대),
            "`{기대}`가 그려지지 않았다: {texts:?}"
        );
    }
    assert_eq!(
        separator_count(&output),
        separator_count(&draw_once_with_favorites(
            &mut panel,
            &SiteStore::new(),
            &[]
        )) + 1,
        "기본 항목만 있을 때 구분선이 서지 않았다"
    );
}

#[test]
pub(super) fn 기본_항목_줄은_우클릭해도_메뉴가_뜨지_않는다() {
    // 사용자 결정 — 바탕 화면·다운로드는 해제할 수 없다. 항목이 하나뿐인 메뉴에서
    // `해제`만 빼면 눌러도 아무 일이 없는 빈 상자가 뜬다
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let mut harness = FavoriteHarness::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\"));
    panel.tree_visible = true;
    panel.deferred_start = None;
    let favorites = [default_favorite(r"C:\Users\누구\Desktop", "바탕 화면")];

    let first = harness.frame(&mut panel, &favorites);
    let at = tree_text_spot(&first, "바탕 화면");
    harness.click(
        &mut panel,
        &favorites,
        at,
        egui::PointerButton::Secondary,
        0.05,
    );
    let opened = harness.frame(&mut panel, &favorites);

    let texts = drawn_texts(&opened);
    assert!(
        !texts
            .iter()
            .any(|text| text == "해제" || text == "즐겨찾기에 담기"),
        "기본 항목 줄에 메뉴가 떴다: {texts:?}"
    );
}

#[test]
pub(super) fn 원격_트리_노드에는_메뉴가_뜨지_않는다() {
    // 사용자 명시 제외 — 원격 폴더는 즐겨찾기 대상이 아니다
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let (mut panel, sites) = remote_panel_in(TabPhase::Ok);
    panel.tree_visible = true;
    let mut harness = FavoriteHarness::new();
    harness.sites = sites;

    let first = harness.frame(&mut panel, &[]);
    let at = tree_text_spot(&first, "/");
    harness.click(&mut panel, &[], at, egui::PointerButton::Secondary, 0.05);
    let opened = harness.frame(&mut panel, &[]);

    let texts = drawn_texts(&opened);
    assert!(
        !texts
            .iter()
            .any(|text| text == "즐겨찾기에 담기" || text == "해제"),
        "원격 트리에 메뉴가 떴다: {texts:?}"
    );
}

#[test]
pub(super) fn 메뉴에서_고른_조작이_패널_밖으로_올라간다() {
    // 목록을 고치는 것은 앱이다 — 패널은 고른 것을 값으로 올려보내기만 한다
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let mut harness = FavoriteHarness::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\"));
    panel.tree_visible = true;
    panel.deferred_start = None;
    let favorites = [user_favorite(r"D:\작업")];

    let first = harness.frame(&mut panel, &favorites);
    let at = tree_text_spot(&first, "작업");
    harness.click(
        &mut panel,
        &favorites,
        at,
        egui::PointerButton::Secondary,
        0.05,
    );
    let opened = harness.frame(&mut panel, &favorites);
    let 해제 = drawn_text_positions(&opened)
        .into_iter()
        .find(|(text, _)| text == "해제")
        .expect("`해제` 줄")
        .1;
    let 해제 = egui::pos2(해제.x + 8.0, 해제.y + 6.0);

    let (_, picked) = harness.click(
        &mut panel,
        &favorites,
        해제,
        egui::PointerButton::Primary,
        0.20,
    );

    assert_eq!(
        picked,
        Some(FavoriteAction::Remove(std::path::PathBuf::from(r"D:\작업"))),
        "`해제`를 눌렀는데 그 조작이 올라오지 않았다"
    );
}

#[test]
pub(super) fn 이미_담긴_폴더는_즐겨찾기_줄이_비활성이다() {
    // 사용자 요청 — 눌러도 되지 않는 것을 눌리게 두면 사용자는 눌렀다가 아무 일도
    // 일어나지 않는 것을 본다.
    //
    // **같은 자리를 두 조건에서 눌러 견준다** — 미등록이면 조작이 올라오고 등록됐으면
    // 올라오지 않아야 한다. 한쪽만 보면 "좌표가 빗나가서 아무것도 안 올라온 것"과
    // 구분할 수 없어 시험이 죽은 채 통과한다
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);

    /// 트리의 **맨 아래** 드라이브 줄을 우클릭하고, 뜬 `즐겨찾기` 줄을 눌러 그 결과를 돌려준다.
    ///
    /// 맨 아래를 고르는 이유는 즐겨찾기 줄이 위에 서면 같은 이름이 화면에 둘이 되기 때문이다 —
    /// 두 실행이 같은 규칙을 쓰므로 ①②가 같은 줄을 누른다
    fn pick_on_last_drive(
        favorites: &[FavoriteEntry],
    ) -> (std::path::PathBuf, Option<FavoriteAction>) {
        let mut harness = FavoriteHarness::new();
        let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\"));
        panel.tree_visible = true;
        panel.deferred_start = None;

        let drawn = harness.frame(&mut panel, favorites);
        let texts = drawn_text_positions(&drawn);
        let 토글 = texts
            .iter()
            .find(|(text, _)| text == TREE_TOGGLE_ICON)
            .expect("트리 토글 아이콘")
            .1;
        // 즐겨찾기 줄과 트리 줄에 같은 이름이 함께 있을 수 있다 — **아래쪽**이 트리 줄이다.
        // 드라이브 판정은 `drive_labels`가 준 (경로, 표시 이름) 쌍으로 한다 — 표시 이름에는
        // 규칙이 없어 패턴으로는 가려낼 수 없고, **기대 경로도 그 쌍에서 가져와야** 한다
        // (그려진 글자로 경로를 만들면 표시 이름이 그대로 경로가 되어 어긋난다)
        let 이름들 = drive_labels();
        let (이름, 자리) = texts
            .iter()
            .filter(|(text, pos)| {
                pos.x < TREE_WIDTH && pos.y > 토글.y && 이름들.iter().any(|(_, l)| l == text)
            })
            .max_by(|a, b| a.1.y.total_cmp(&b.1.y))
            .cloned()
            .expect("트리의 드라이브 줄");
        let 경로 = 이름들
            .iter()
            .find(|(_, label)| *label == 이름)
            .map(|(path, _)| path.clone())
            .expect("그 이름의 드라이브 경로");

        harness.click(
            &mut panel,
            favorites,
            egui::pos2(자리.x + 8.0, 자리.y + 6.0),
            egui::PointerButton::Secondary,
            0.05,
        );
        let opened = harness.frame(&mut panel, favorites);
        let 메뉴줄 = drawn_text_positions(&opened)
            .into_iter()
            .find(|(text, _)| text == "즐겨찾기에 담기")
            .expect("`즐겨찾기에 담기` 줄이 뜨지 않았다")
            .1;

        let (_, picked) = harness.click(
            &mut panel,
            favorites,
            egui::pos2(메뉴줄.x + 8.0, 메뉴줄.y + 6.0),
            egui::PointerButton::Primary,
            0.20,
        );
        (경로, picked)
    }

    // ① 아직 담기지 않았으면 눌러서 담긴다 — 이 좌표가 실제로 그 줄을 누른다는 증거다
    let (경로, picked) = pick_on_last_drive(&[]);
    assert_eq!(
        picked,
        Some(FavoriteAction::Add(경로.clone())),
        "미등록 폴더인데 `즐겨찾기`를 눌러도 조작이 올라오지 않았다"
    );

    // ② 이미 담겼으면 같은 자리를 눌러도 아무것도 올라오지 않는다
    let (_, picked) = pick_on_last_drive(&[user_favorite(&경로.to_string_lossy())]);
    assert_eq!(picked, None, "이미 담긴 폴더인데 다시 담겼다");
}

#[test]
pub(super) fn 바깥을_누르거나_esc를_치면_메뉴가_닫힌다() {
    // 메뉴가 화면에 눌어붙지 않게 한다 — 원격 목록 메뉴와 같은 규칙이다
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);

    /// 즐겨찾기 줄에서 메뉴를 연 상태를 만든다
    fn open_menu(
        harness: &mut FavoriteHarness,
        panel: &mut PanelState,
        favorites: &[FavoriteEntry],
    ) {
        let first = harness.frame(panel, favorites);
        let at = tree_text_spot(&first, "작업");
        harness.click(panel, favorites, at, egui::PointerButton::Secondary, 0.05);
        let opened = harness.frame(panel, favorites);
        assert!(
            drawn_texts(&opened).iter().any(|text| text == "해제"),
            "메뉴가 열리지 않아 이 시험이 무의미하다"
        );
    }

    fn panel_with_tree() -> PanelState {
        let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\"));
        panel.tree_visible = true;
        panel.deferred_start = None;
        panel
    }

    let favorites = [user_favorite(r"D:\작업")];

    // ① 메뉴 바깥을 누르면 닫힌다 — 목록 쪽 빈자리를 누른다
    let mut harness = FavoriteHarness::new();
    let mut panel = panel_with_tree();
    open_menu(&mut harness, &mut panel, &favorites);
    harness.click(
        &mut panel,
        &favorites,
        egui::pos2(TREE_WIDTH + 240.0, 420.0),
        egui::PointerButton::Primary,
        0.20,
    );
    let after_outside = harness.frame(&mut panel, &favorites);
    assert!(
        !drawn_texts(&after_outside)
            .iter()
            .any(|text| text == "해제"),
        "바깥을 눌렀는데 메뉴가 남아 있다"
    );

    // ② Esc를 쳐도 닫힌다
    let mut harness = FavoriteHarness::new();
    let mut panel = panel_with_tree();
    open_menu(&mut harness, &mut panel, &favorites);
    let esc = egui::RawInput {
        time: Some(0.30),
        events: vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
        ..Default::default()
    };
    harness.draw(&mut panel, &favorites, esc);
    let after_esc = harness.frame(&mut panel, &favorites);
    assert!(
        !drawn_texts(&after_esc).iter().any(|text| text == "해제"),
        "Esc를 쳤는데 메뉴가 남아 있다"
    );
}

#[test]
pub(super) fn 화면_가장자리에서_연_메뉴가_그_자리에서_닫히지_않는다() {
    // 2026-08-17 사용자 보고 — 메뉴가 떴다가 곧바로 사라졌다.
    //
    // 메뉴는 우클릭을 **받은 그 프레임에** 그려지는데, 그 프레임의 `any_click()`은 방금 그
    // 우클릭이라 참이다. 그래서 메뉴가 클릭 자리를 품지 못하면(화면 가장자리라 위치가 안으로
    // 당겨진 경우) 자기를 연 클릭을 "바깥 클릭"으로 세어 즉시 닫혔다.
    //
    // 창을 좁게 잡아 그 당김을 강제한다 — 종전 시험들은 클릭 좌표가 메뉴 왼쪽 위 **모서리에
    // 정확히 걸쳐** 간신히 통과했다(1px만 밀리면 깨지는 자리였다)
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let favorites = [user_favorite(r"D:\작업")];
    let mut harness = FavoriteHarness::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\"));
    panel.tree_visible = true;
    panel.deferred_start = None;

    let screen = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(500.0, 160.0));
    let base = || egui::RawInput {
        screen_rect: Some(screen),
        ..Default::default()
    };

    let first = harness.draw(&mut panel, &favorites, base()).0;
    let spot = tree_text_spot(&first, "작업");

    for (time, pressed) in [(0.05, true), (0.10, false)] {
        let input = egui::RawInput {
            screen_rect: Some(screen),
            time: Some(time),
            events: vec![egui::Event::PointerButton {
                pos: spot,
                button: egui::PointerButton::Secondary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        };
        harness.draw(&mut panel, &favorites, input);
    }

    let opened = harness.draw(&mut panel, &favorites, base()).0;
    assert!(
        drawn_texts(&opened).iter().any(|text| text == "해제"),
        "우클릭한 그 자리에서 메뉴가 곧바로 닫혔다: {:?}",
        drawn_texts(&opened)
    );
}

#[test]
pub(super) fn 트리를_감추면_열린_메뉴가_닫힌다() {
    // 트리가 그려지지 않는 프레임에는 메뉴 코드가 통째로 건너뛰어져 스스로 닫지 못한다
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let mut harness = FavoriteHarness::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\"));
    panel.tree_visible = true;
    panel.deferred_start = None;
    let favorites = [user_favorite(r"D:\작업")];

    let first = harness.frame(&mut panel, &favorites);
    let at = tree_text_spot(&first, "작업");
    harness.click(
        &mut panel,
        &favorites,
        at,
        egui::PointerButton::Secondary,
        0.05,
    );
    let opened = harness.frame(&mut panel, &favorites);
    assert!(
        drawn_texts(&opened).iter().any(|text| text == "해제"),
        "메뉴가 열리지 않아 이 시험이 무의미하다"
    );

    // 트리를 껐다 켠다
    panel.tree_visible = false;
    harness.frame(&mut panel, &favorites);
    panel.tree_visible = true;
    let reopened = harness.frame(&mut panel, &favorites);

    assert!(
        !drawn_texts(&reopened).iter().any(|text| text == "해제"),
        "트리를 다시 켜니 옛 메뉴가 되살아났다"
    );
}

#[test]
pub(super) fn 활성_탭이_원격으로_바뀌면_열린_메뉴가_닫힌다() {
    // 로컬에서 연 메뉴가 원격 화면 위에 떠서도, 돌아왔을 때 되살아나서도 안 된다
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let (mut panel, sites) = remote_panel_in(TabPhase::Ok);
    panel.tree_visible = true;
    let mut harness = FavoriteHarness::new();
    harness.sites = sites;
    let favorites = [user_favorite(r"D:\작업")];

    // 로컬 탭을 하나 열어 그 트리에서 메뉴를 연다
    let repaint = crate::ui::repaint::Repaint::noop();
    panel.handle_tab(TabAction::New, &repaint);
    let first = harness.frame(&mut panel, &favorites);
    let at = tree_text_spot(&first, "작업");
    harness.click(
        &mut panel,
        &favorites,
        at,
        egui::PointerButton::Secondary,
        0.05,
    );
    let opened = harness.frame(&mut panel, &favorites);
    assert!(
        drawn_texts(&opened).iter().any(|text| text == "해제"),
        "메뉴가 열리지 않아 이 시험이 무의미하다"
    );

    // 원격 탭으로 갔다가 다시 로컬로 돌아온다
    assert!(panel.tabs.switch(0), "원격 탭으로 돌아가지 못했다");
    harness.frame(&mut panel, &favorites);
    assert!(panel.tabs.switch(1), "로컬 탭으로 돌아오지 못했다");
    let back = harness.frame(&mut panel, &favorites);

    assert!(
        !drawn_texts(&back).iter().any(|text| text == "해제"),
        "원격을 거쳐 돌아오니 옛 메뉴가 되살아났다"
    );
}

#[test]
pub(super) fn 트리_토글은_트리_위쪽_왼쪽_끝에_선다() {
    // 2026-08-16 사용자 결정 — 토글이 목록 쪽(트리 오른쪽)에 있으면 무엇을 여는 버튼인지
    // 읽히지 않는다. 상태 줄이 패널 전폭을 쓰고 토글은 트리 폭 안에 선다
    let (mut panel, sites) = remote_panel_in(TabPhase::Ok);
    panel.tree_visible = true;
    let texts = drawn_text_positions(&draw_once(&mut panel, &sites));
    let 토글 = texts
        .iter()
        .find(|(text, _)| text == TREE_TOGGLE_ICON)
        .expect("트리 토글 아이콘")
        .1;
    assert!(
        토글.x < TREE_WIDTH,
        "토글이 트리 폭({TREE_WIDTH}) 밖에 있다: {}",
        토글.x
    );
}

#[test]
pub(super) fn 트리는_파일_목록과_같은_높이에서_시작한다() {
    // 2026-08-16 사용자 보고 — 트리 첫 줄이 상태 줄 옆까지 올라가 목록보다 위에 떠 있었다.
    // 트리 폭 안(왼쪽)에 그려진 글과 목록 열 머리글의 높이를 견준다
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let (mut panel, sites) = remote_panel_in(TabPhase::Ok);
    panel.tree_visible = true;
    let output = draw_once(&mut panel, &sites);
    let texts = drawn_text_positions(&output);

    let 토글 = texts
        .iter()
        .find(|(text, _)| text == TREE_TOGGLE_ICON)
        .expect("트리 토글 아이콘")
        .1;
    // 열 머리글은 정렬 화살표가 붙어 앞글자로 찾는다 — 다만 **상태 줄 아래**로 한정한다.
    // 그러지 않으면 주소창 줄의 필터 자리표시자(`이름으로 거르기` — FR-65)가 먼저 걸려
    // 엉뚱한 높이를 재게 된다
    let 머리글 = texts
        .iter()
        .find(|(text, pos)| text.starts_with("이름") && pos.x > TREE_WIDTH && pos.y > 토글.y)
        .expect("목록의 `이름` 열 머리글")
        .1;
    // 원격 트리의 뿌리 줄 — 이름이 없는 루트는 경로 그대로(`/`) 그려진다
    let 첫줄 = texts
        .iter()
        .find(|(text, pos)| text == "/" && pos.x < TREE_WIDTH)
        .expect("트리 뿌리 줄")
        .1
        .y;

    assert!(
        첫줄 > 토글.y,
        "트리가 상태 줄까지 올라와 있다 (트리 {첫줄}, 토글 {})",
        토글.y
    );
    // 열 머리글과 나란하다 — 위젯 안쪽 여백만큼의 차이는 남는다
    assert!(
        (첫줄 - 머리글.y).abs() < 12.0,
        "트리 첫 줄과 목록 머리글의 높이가 어긋난다 (트리 {첫줄}, 머리글 {})",
        머리글.y
    );
}

#[test]
pub(super) fn 트리_토글은_문구가_아니라_아이콘으로_그린다() {
    // 사용자 요청 — 상태 줄의 `폴더 트리`·`원격 트리` 문구를 아이콘 하나로 줄였다.
    // 툴팁은 hover해야 뜨므로 그려진 글에는 문구가 남지 않아야 한다
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    for 화면 in [
        drawn_texts(&draw_once(
            &mut PanelState::new(std::path::PathBuf::from(r"C:\")),
            &SiteStore::new(),
        )),
        remote_screen_texts(TabPhase::Ok),
    ] {
        assert!(
            화면.iter().any(|text| text == TREE_TOGGLE_ICON),
            "트리 토글 아이콘이 없다: {화면:?}"
        );
        assert!(
            !화면
                .iter()
                .any(|text| text == "폴더 트리" || text == "원격 트리"),
            "트리 토글 문구가 남아 있다: {화면:?}"
        );
    }
}

#[test]
pub(super) fn 원격_탭을_여는_사이_도착한_로컬_열거는_버린다() {
    // 실사용 결함(2026-08-05): 사이트를 더블클릭하면 앱이 죽었다. 분할로 만들어진 패널이
    // 시작 폴더를 읽는 중에 활성 탭이 원격이 되고, 뒤늦게 온 로컬 결과를 그 탭에 커밋하려
    // 했기 때문이다(개발 빌드는 단언으로 종료, 배포 빌드는 원격 탭이 로컬 탭으로 둔갑)
    let repaint = crate::ui::repaint::Repaint::noop();
    let mut icons = IconCache::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    panel.start_load(
        std::path::PathBuf::from(r"C:\Windows"),
        PendingNav::Push,
        &repaint,
    );
    assert!(panel.load.is_loading(), "열거가 시작되지 않았다");

    // 그 사이 사이트를 연다 — 활성 탭이 원격이 된다
    panel.open_remote_tab(SiteId(1), RemotePath::new("/var/www"));
    assert!(panel.is_remote());
    assert!(!panel.load.is_loading(), "원격 탭인데 `읽는 중…`이 남았다");

    // 이미 채널에 실려 있던 결과가 뒤늦게 도착해도 원격 탭은 그대로여야 한다
    panel.apply_enumerated(
        EnumOutcome::Ok(Vec::new()),
        &mut icons,
        &mut crate::panel::dir_cache::DirCache::new(),
        &crate::ui::egui_view::repaint_of(&egui::Context::default()),
    );
    assert!(panel.is_remote(), "원격 탭이 로컬 탭으로 둔갑했다");
    assert_eq!(
        panel.tabs.active().source.remote_path().map(|p| p.as_str()),
        Some("/var/www")
    );
    assert!(panel.status.is_empty(), "원격 탭에 로컬 상태 문구가 남았다");
}

#[test]
pub(super) fn 처음_읽는_중에는_목록_자리에_자리표시를_세운다() {
    let _언어 = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let repaint = crate::ui::repaint::Repaint::noop();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    panel.start_load(
        std::path::PathBuf::from(r"C:\Users"),
        PendingNav::None,
        &repaint,
    );
    assert!(
        panel.shows_loading_placeholder(),
        "아직 아무것도 못 읽었는데 자리표시를 세우지 않는다"
    );

    let 프레임 = draw_once(&mut panel, &SiteStore::new());
    let 화면 = drawn_texts(&프레임);
    assert!(
        화면.iter().any(|t| t == "읽는 중…"),
        "읽는 중이라는 것이 화면에 없다: {화면:?}"
    );
    assert_eq!(
        skeleton_bars(&프레임),
        crate::ui::remote_states::SKELETON_BARS,
        "목록 자리가 빈칸이다 — 자리표시가 서지 않았다"
    );
}

#[test]
pub(super) fn 목록이_있는_폴더에서_옮기는_중에는_이전_목록을_둔다() {
    let _언어 = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let repaint = crate::ui::repaint::Repaint::noop();
    let mut icons = IconCache::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    panel.apply_enumerated(
        EnumOutcome::Ok(vec![local_entry("Documents", true)]),
        &mut icons,
        &mut crate::panel::dir_cache::DirCache::new(),
        &crate::ui::egui_view::repaint_of(&egui::Context::default()),
    );
    panel.start_load(
        std::path::PathBuf::from(r"C:\Users\Public"),
        PendingNav::Push,
        &repaint,
    );
    assert!(
        !panel.shows_loading_placeholder(),
        "보여줄 목록이 있는데 자리표시로 덮었다 — 옮길 때마다 화면이 한 번 더 깜빡인다"
    );

    let 프레임 = draw_once(&mut panel, &SiteStore::new());
    let 화면 = drawn_texts(&프레임);
    assert!(
        화면.iter().any(|t| t == "Documents"),
        "이전 폴더의 목록이 사라졌다: {화면:?}"
    );
    assert_eq!(
        skeleton_bars(&프레임),
        0,
        "보여줄 목록이 있는데 자리표시로 덮었다"
    );
}

#[test]
pub(super) fn 다_읽고_나면_자리표시를_거둔다() {
    let mut icons = IconCache::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    panel.apply_enumerated(
        EnumOutcome::Ok(Vec::new()),
        &mut icons,
        &mut crate::panel::dir_cache::DirCache::new(),
        &crate::ui::egui_view::repaint_of(&egui::Context::default()),
    );
    assert!(
        !panel.shows_loading_placeholder(),
        "다 읽었는데 자리표시가 남았다"
    );
}

#[test]
pub(super) fn 트리_줄에는_셸_아이콘이_붙는다() {
    // T2 Acceptance — 즐겨찾기 줄과 보이는 드라이브 줄마다 아이콘 하나씩.
    // 비교 대상을 "그려진 줄 수"가 아니라 **입력에서 계산한다** — T4가 아이콘 없는 제목
    // 줄을 더하므로 줄을 세는 방식이면 그때 이 시험이 깨진다(계획 M3)
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\"));
    panel.tree_visible = true;
    panel.deferred_start = None;
    let favorites = [user_favorite(r"C:\Users"), user_favorite(r"C:\Windows")];
    let 드라이브 = { drive_rows().len() };
    let 예상 = favorites.len() + 드라이브;

    // 텍스처는 프레임당 개수·시간 예산 안에서만 새로 만들어진다(`icon_tex`) — 최악이면
    // 한 프레임에 하나라, 그려야 할 아이콘 수만큼(+여유) 프레임을 돌려 채운다.
    // **Context와 텍스처를 프레임 사이에 이어 쓴다** — 새로 만들면 쌓이지 않는다
    let ctx = egui::Context::default();
    let mut textures = crate::ui::icon_tex::IconTextures::inline();
    let mut 그려진 = 0;
    for _ in 0..예상 + 2 {
        let output = draw_frame_with(
            &mut panel,
            &SiteStore::new(),
            &favorites,
            drive_rows(),
            &ctx,
            &mut textures,
        );
        그려진 = tree_icon_count(&output);
        if 그려진 >= 예상 {
            break;
        }
    }
    assert_eq!(
        그려진,
        예상,
        "트리 구역 아이콘 수가 즐겨찾기 {}개 + 드라이브 {드라이브}개와 다르다",
        favorites.len()
    );
}

/// 열거 결과 하나를 겪은 뒤 패널이 올릴 관측을 돌려준다 (T6)
pub(super) fn observation_after(
    outcome: EnumOutcome,
    icons: &mut IconCache,
) -> Option<(std::path::PathBuf, bool)> {
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    panel.deferred_start = None;
    commit_dir(&mut panel, r"C:\Users", icons);
    panel.pending_dir = std::path::PathBuf::from(r"Z:\Docs");
    panel.pending_nav = PendingNav::Push;
    panel.apply_enumerated(
        outcome,
        icons,
        &mut crate::panel::dir_cache::DirCache::new(),
        &crate::ui::egui_view::repaint_of(&egui::Context::default()),
    );
    panel.observed_drive.clone()
}

#[test]
pub(super) fn 열어_본_결과를_닿았는가로_갈라_올린다() {
    // T6 Design(갈래 규칙) — **`network` 깃발이 아니라 "닿았는가"로 판정한다**.
    // 배지를 그 깃발에 걸면 T1의 오류 코드 목록에서 빠진 실패 하나가 곧
    // "X가 영영 안 붙는" 결함이 된다(plan Risks)
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let mut icons = IconCache::new();
    let 경로 = std::path::PathBuf::from(r"Z:\Docs");

    // 닿은 것 — 읽어 냈거나, 권한이 없을 뿐 드라이브에는 닿았다
    for outcome in [EnumOutcome::Ok(Vec::new()), EnumOutcome::AccessDenied] {
        // 어느 갈래가 틀렸는지 메시지로 알린다 — 루프라 실패 자리만으로는 가릴 수 없다
        let 갈래 = format!("{outcome:?}");
        assert_eq!(
            observation_after(outcome, &mut icons),
            Some((경로.clone(), true)),
            "닿은 결과를 못 닿은 것으로 올렸다: {갈래}"
        );
    }

    // 못 닿은 것 — 네트워크 깃발과 무관하게 열지 못했으면 못 닿았다
    for outcome in [
        EnumOutcome::Error { network: true },
        EnumOutcome::Error { network: false },
        EnumOutcome::NotFound,
    ] {
        let 갈래 = format!("{outcome:?}");
        assert_eq!(
            observation_after(outcome, &mut icons),
            Some((경로.clone(), false)),
            "열지 못한 결과를 닿은 것으로 올렸다: {갈래}"
        );
    }
}

#[test]
pub(super) fn 관측은_한_번_올리면_비워진다() {
    // T6 — `show`가 `take()`로 가져가므로 다음 프레임에 같은 관측이 되풀이되지 않는다.
    // 남아 있으면 앱이 매 프레임 같은 값을 반영해 헛일을 한다
    let mut icons = IconCache::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\"));
    panel.deferred_start = None;
    panel.pending_dir = std::path::PathBuf::from(r"Z:\");
    panel.pending_nav = PendingNav::Push;
    panel.apply_enumerated(
        EnumOutcome::Error { network: true },
        &mut icons,
        &mut crate::panel::dir_cache::DirCache::new(),
        &crate::ui::egui_view::repaint_of(&egui::Context::default()),
    );
    assert!(panel.observed_drive.is_some(), "관측이 세워지지 않았다");

    let _ = draw_once(&mut panel, &SiteStore::new());
    assert!(
        panel.observed_drive.is_none(),
        "한 프레임을 그린 뒤에도 관측이 남았다"
    );
}

#[test]
pub(super) fn 끊긴_네트워크_드라이브_줄에만_배지가_붙는다() {
    // T5 Acceptance — 탐색기처럼 누르기 전에도 끊긴 것이 보인다 (2026-08-17 사용자 요청)
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\"));
    panel.tree_visible = true;
    panel.deferred_start = None;
    let drives = [
        drive_row(r"C:\", false, false),
        drive_row(r"Z:\", true, true),
    ];

    // 텍스처는 프레임당 개수·시간 예산 안에서만 만들어진다 — 최악이면 한 프레임에 하나라
    // 드라이브 줄 수만큼(+여유) 프레임을 돌려 아이콘을 채운다(Context·텍스처는 이어 쓴다)
    let ctx = egui::Context::default();
    let mut textures = crate::ui::icon_tex::IconTextures::inline();
    let mut 배지 = 0;
    for _ in 0..drives.len() + 2 {
        let output = draw_frame_with(
            &mut panel,
            &SiteStore::new(),
            &[],
            &drives,
            &ctx,
            &mut textures,
        );
        배지 = offline_badges(&output);
        if 배지 > 0 {
            break;
        }
    }
    assert_eq!(배지, 1, "끊긴 드라이브 줄 하나에만 배지가 붙어야 한다");
}

#[test]
pub(super) fn 닿는_드라이브에는_배지가_없다() {
    // T5 Acceptance — 로컬 드라이브·연결된 네트워크 드라이브에는 배지를 두지 않는다
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\"));
    panel.tree_visible = true;
    panel.deferred_start = None;
    let drives = [
        drive_row(r"C:\", false, false),
        drive_row(r"Z:\", true, false),
    ];

    // 아이콘이 다 채워진 뒤의 프레임까지 보도록 Context·텍스처를 이어 쓴다
    let ctx = egui::Context::default();
    let mut textures = crate::ui::icon_tex::IconTextures::inline();
    for _ in 0..8 {
        let output = draw_frame_with(
            &mut panel,
            &SiteStore::new(),
            &[],
            &drives,
            &ctx,
            &mut textures,
        );
        assert_eq!(offline_badges(&output), 0, "배지가 없어야 하는데 그려졌다");
    }
}

#[test]
pub(super) fn 즐겨찾기와_하위_폴더에는_배지가_붙지_않는다() {
    // T5 Acceptance — 하위 폴더는 드라이브 줄과 **같은 `show_node`**를 지나므로,
    // 그 자리에서 `false`가 흐르는지 확인한다. 즐겨찾기는 `tree_row`의 다른 호출부다
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\"));
    panel.tree_visible = true;
    panel.deferred_start = None;
    // 드라이브는 전부 닿는 상태로 두고 즐겨찾기만 얹는다 — 배지가 그려지면 그것은
    // 드라이브 줄이 아닌 자리에서 온 것이다
    let drives = [drive_row(r"C:\", false, false)];
    let favorites = [user_favorite(r"C:\Users"), user_favorite(r"C:\Windows")];

    // 아이콘이 다 채워진 뒤의 프레임까지 보도록 Context·텍스처를 이어 쓴다
    let ctx = egui::Context::default();
    let mut textures = crate::ui::icon_tex::IconTextures::inline();
    for _ in 0..8 {
        let output = draw_frame_with(
            &mut panel,
            &SiteStore::new(),
            &favorites,
            &drives,
            &ctx,
            &mut textures,
        );
        assert_eq!(
            offline_badges(&output),
            0,
            "드라이브 줄이 아닌 자리에 배지가 그려졌다"
        );
    }
}

/// 목록을 채워 둔 로컬 패널 — 이름 바꾸기 시험들이 함께 쓴다
pub(super) fn panel_with_local_rows(
    dir: &str,
    rows: Vec<FileEntry>,
) -> (PanelState, egui::Context) {
    let ctx = egui::Context::default();
    let mut icons = IconCache::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(dir));
    // 열거 결과가 도착한 것처럼 커밋시킨다 — 목록을 채우는 실제 경로를 그대로 지난다
    panel.start_load(
        std::path::PathBuf::from(dir),
        PendingNav::None,
        &crate::ui::egui_view::repaint_of(&ctx),
    );
    panel.apply_enumerated(
        EnumOutcome::Ok(rows),
        &mut icons,
        &mut crate::panel::dir_cache::DirCache::new(),
        &crate::ui::egui_view::repaint_of(&egui::Context::default()),
    );
    (panel, ctx)
}

#[test]
pub(super) fn 확정된_이름은_폴더_경로와_함께_올라간다() {
    // 셸에 거는 쪽(`ui::app`)은 전체 경로만 안다 — 행 번호를 경로로 바꾸는 것이 이 함수다
    let (panel, _ctx) = panel_with_local_rows(r"C:\테스트", vec![local_entry("보고서.txt", false)]);
    // 첫 줄은 상위 이동(`..`)이라 실제 항목은 1번이다
    let request = panel
        .take_rename(&FileListAction::Rename {
            index: 1,
            new_name: "새 이름.txt".to_owned(),
        })
        .expect("로컬 탭에서는 요청이 만들어져야 한다");
    assert_eq!(
        request.path,
        std::path::PathBuf::from(r"C:\테스트\보고서.txt")
    );
    assert_eq!(request.new_name, "새 이름.txt");
}

#[test]
pub(super) fn 없는_행을_가리키면_이름을_걸지_않는다() {
    // 확정과 폴더 갱신이 같은 프레임에 겹치면 가리키던 항목이 이미 사라져 있을 수 있다 —
    // 그때는 아무것도 걸지 않는 편이 옳다(엉뚱한 항목의 이름을 바꾸는 것보다)
    let (panel, _ctx) = panel_with_local_rows(r"C:\테스트", vec![local_entry("a.txt", false)]);
    assert!(
        panel
            .take_rename(&FileListAction::Rename {
                index: 99,
                new_name: "b.txt".to_owned(),
            })
            .is_none()
    );
}

#[test]
pub(super) fn 이름_바꾸기가_아닌_조작은_요청이_되지_않는다() {
    let (panel, _ctx) = panel_with_local_rows(r"C:\테스트", vec![local_entry("a.txt", false)]);
    assert!(panel.take_rename(&FileListAction::None).is_none());
    assert!(panel.take_rename(&FileListAction::Open(1)).is_none());
}

#[test]
pub(super) fn 탭을_옮기면_고치던_이름은_버린다() {
    // 두 탭이 **같은 폴더**를 보고 있으면 폴더 판정으로는 가릴 수 없다 —
    // 탭 전환 자체가 취소여야 한다 (FR-64 Edge Case)
    let (mut panel, ctx) = panel_with_local_rows(r"C:\테스트", vec![local_entry("a.txt", false)]);
    assert!(
        !panel.begin_rename_selected(),
        "고른 것이 없으면 열리지 않는다"
    );
    // 실제 항목은 1번이다(0번은 상위 이동 줄) — 그것으로 편집을 연다
    assert!(panel.list.begin_rename(1), "편집이 열려야 한다");
    // 같은 폴더를 보는 탭을 하나 더 만들어 옮겨 간다
    panel.new_tab(&crate::ui::egui_view::repaint_of(&ctx));
    assert!(!panel.list.is_renaming(), "탭을 옮겼는데 편집이 남아 있다");
}

#[test]
pub(super) fn 잘라내기_표시는_패널을_거쳐_목록에_닿는다() {
    let (mut panel, _ctx) = panel_with_local_rows(r"C:\테스트", vec![local_entry("a.txt", false)]);
    let 담은것 = [std::path::PathBuf::from(r"C:\테스트\a.txt")];
    panel.set_cut_marks(&담은것);
    assert!(panel.list.is_cut(std::path::Path::new(r"C:\테스트\a.txt")));
    panel.clear_cut_marks();
    assert!(!panel.list.is_cut(std::path::Path::new(r"C:\테스트\a.txt")));
}

#[test]
pub(super) fn 표시_설정을_바꿔도_고치던_이름은_남는다() {
    // 숨김·시스템 표시를 켜면 같은 폴더를 다시 읽지만 탭은 그대로다 — 그 체크박스는
    // 마우스로 누르는 것이라 입력칸의 포커스를 뺏지 않는데, 거기서 편집을 버리면
    // 입력하던 이름이 예고 없이 사라진다 (품질 리뷰 M1)
    let (mut panel, ctx) = panel_with_local_rows(r"C:\테스트", vec![local_entry("a.txt", false)]);
    assert!(panel.list.begin_rename(1), "편집이 열려야 한다");
    panel.apply_display_rules(
        DisplayRules {
            show_extensions: true,
            show_hidden: false,
            show_system: true,
        },
        &crate::ui::egui_view::repaint_of(&ctx),
    );
    assert!(
        panel.list.is_renaming(),
        "표시 설정을 바꿨다고 편집을 버려서는 안 된다"
    );
}

#[test]
pub(super) fn 고른_것이_없으면_파일_대상_명령은_대상을_얻지_못한다() {
    // 고른 것 없이 `F2`·`Delete`·`Ctrl+C`를 눌렀을 때다 (FR-12) — 아무 일도 일어나지
    // 않아야 한다. 실행하는 쪽(`ui::app`)이 보는 것은 이 두 값뿐이라 여기서 잡는다
    let (mut panel, _ctx) = panel_with_local_rows(r"C:\테스트", vec![local_entry("a.txt", false)]);
    assert!(panel.selected_local().is_empty(), "고른 것이 없다");
    assert!(!panel.begin_rename_selected(), "편집도 열리지 않는다");
}

#[test]
pub(super) fn 로컬_탭에서는_원격_대상_목록이_비어_있다() {
    // 원격 라우팅(`route_to_remote`)이 이 값으로 대상을 고른다 — 로컬 탭에서 무엇이든
    // 돌려주면 원격 명령이 엉뚱한 곳에 걸린다
    let (panel, _ctx) = panel_with_local_rows(r"C:\테스트", vec![local_entry("a.txt", false)]);
    assert!(panel.selected_remote().is_empty());
}

// ── 앞선 클릭 직후의 더블클릭 (2026-09-03 사용자 보고) ──

/// 패널을 여러 프레임에 걸쳐 그리는 하네스 — 더블클릭 판정은 프레임에 걸친 포인터
/// 상태에서 나오므로 한 프레임짜리 `draw_once`로는 볼 수 없다
pub(super) struct 클릭하네스 {
    panel: PanelState,
    sites: SiteStore,
    ctx: egui::Context,
    icons: IconCache,
    textures: crate::ui::icon_tex::IconTextures,
    시계: f64,
}

impl 클릭하네스 {
    /// 폴더 하나를 담은 로컬 패널
    fn 폴더하나() -> 클릭하네스 {
        let mut h = 클릭하네스 {
            panel: PanelState::new(std::path::PathBuf::from(r"C:\")),
            sites: SiteStore::new(),
            ctx: egui::Context::default(),
            icons: IconCache::new(),
            textures: crate::ui::icon_tex::IconTextures::inline(),
            시계: 0.0,
        };
        let mut icons = IconCache::new();
        h.panel.pending_dir = std::path::PathBuf::from(r"C:\테스트");
        h.panel.pending_nav = PendingNav::None;
        let mut 폴더 = batch(&["하위폴더"]);
        폴더[0].is_dir = true;
        h.panel.apply_enumerated(
            EnumOutcome::Ok(폴더),
            &mut icons,
            &mut crate::panel::dir_cache::DirCache::new(),
            &crate::ui::egui_view::repaint_of(&egui::Context::default()),
        );
        h
    }

    /// `간격`초만큼 시계를 밀고 한 프레임 그린다 — egui는 시간이 뒤로 가면 패닉한다
    fn 프레임(&mut self, 간격: f64, events: Vec<egui::Event>) -> eframe::egui::FullOutput {
        self.시계 += 간격;
        let time = self.시계;
        let tree = crate::remote::tree_cache::TreeCache::new();
        let input = egui::RawInput {
            time: Some(time),
            events,
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, 600.0),
            )),
            ..Default::default()
        };
        let panel = &mut self.panel;
        let icons = &mut self.icons;
        let textures = &mut self.textures;
        let sites = &self.sites;
        self.ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let ctx = ui.ctx().clone();
                textures.begin_frame();
                panel.show(
                    ui,
                    &ctx,
                    icons,
                    textures,
                    RemoteView {
                        sites,
                        connected: &[],
                        tree: &tree,
                    },
                    PanelMenuState::for_panes(1),
                    crate::ui::tabs::TransferTargets::default(),
                    &[],
                    drive_rows(),
                );
            });
        })
    }

    /// 그 자리를 한 번 누르고 뗀다
    fn 클릭(&mut self, pos: egui::Pos2) {
        self.프레임(0.02, vec![egui::Event::PointerMoved(pos)]);
        self.프레임(0.02, vec![press_at(pos, true)]);
        self.프레임(0.02, vec![press_at(pos, false)]);
    }

    /// 폴더 줄을 더블클릭하고 그때 정해진 이동 대상을 돌려준다
    fn 폴더행_더블클릭(&mut self) -> std::path::PathBuf {
        let out = self.프레임(0.02, Vec::new());
        let (_, 자리) = drawn_text_positions(&out)
            .into_iter()
            .find(|(글, _)| 글 == "하위폴더")
            .expect("폴더 줄이 그려지지 않았다");
        let 행 = 자리 + egui::vec2(6.0, 6.0);
        self.panel.pending_dir = std::path::PathBuf::new();
        self.프레임(0.02, vec![egui::Event::PointerMoved(행)]);
        self.프레임(0.05, vec![press_at(행, true)]);
        self.프레임(0.05, vec![press_at(행, false)]);
        self.프레임(0.05, vec![press_at(행, true)]);
        self.프레임(0.05, vec![press_at(행, false)]);
        self.panel.pending_dir.clone()
    }
}

#[test]
pub(super) fn 다른_곳을_누른_직후에도_더블클릭이_폴더를_연다() {
    // 사용자 보고(2026-09-03): 탭 줄 메뉴로 보기 모드를 바꾼 뒤로 목록을 더블클릭해도
    // 아무 일도 일어나지 않았다. 원인은 보기 모드가 아니라 **직전 클릭**이다 —
    // egui는 앞선 클릭에서 0.6초 안에 든 더블클릭을 **트리플클릭**으로 세고
    // (`max_double_click_delay * 2`), 그러면 `double_clicked()`가 서지 않는다.
    // 메뉴 항목을 고른 클릭이 바로 그 앞선 클릭이 되어, 이어지는 더블클릭이 통째로 죽었다
    let mut h = 클릭하네스::폴더하나();
    h.프레임(0.02, Vec::new());
    h.클릭(egui::pos2(400.0, 300.0));
    assert_eq!(
        h.폴더행_더블클릭(),
        std::path::PathBuf::from(r"C:\테스트\하위폴더"),
        "앞선 클릭 뒤의 더블클릭이 폴더를 열지 못했다"
    );
}

#[test]
pub(super) fn 앞선_클릭이_없어도_더블클릭이_폴더를_연다() {
    // 위 시험의 짝 — 앞선 클릭이 없을 때는 종전대로 열린다(하네스가 옳다는 바탕)
    let mut h = 클릭하네스::폴더하나();
    h.프레임(0.02, Vec::new());
    assert_eq!(
        h.폴더행_더블클릭(),
        std::path::PathBuf::from(r"C:\테스트\하위폴더"),
        "앞선 클릭이 없는데도 더블클릭이 폴더를 열지 못했다"
    );
}

// ── 격자 보기의 클릭 (2026-09-03 사용자 보고) ──

#[test]
pub(super) fn 격자_보기에서도_더블클릭이_폴더를_연다() {
    // 사용자 보고: 분할한 패널의 보기 모드를 아이콘 보기로 바꾼 뒤로 그 패널에서
    // 선택도 열기도 되지 않았고 **앱을 다시 켜도 그대로였다**(보기 모드가 세션에 남는다).
    // 원인은 빈 영역 위젯(`grid_bg`)이 스크롤 영역 전체를 차지한 채 **칸보다 나중에**
    // 등록된 것이다 — egui는 겹친 위젯 중 나중 등록을 위로 보므로(hit_test
    // "In tie, pick last = topmost") 배경이 모든 칸의 클릭을 가로챘다.
    // 자세히 보기는 배경을 마지막 행 아래에만 걸어 멀쩡했다
    let mut h = 클릭하네스::폴더하나();
    h.panel
        .set_view_mode(crate::ui::view_mode::ViewMode::LargeIcons);
    h.프레임(0.02, Vec::new());
    assert_eq!(
        h.폴더행_더블클릭(),
        std::path::PathBuf::from(r"C:\테스트\하위폴더"),
        "격자 보기에서 더블클릭이 폴더를 열지 못했다"
    );
}

#[test]
pub(super) fn 격자_보기에서_한_번_클릭이_항목을_고른다() {
    // 같은 결함의 다른 얼굴 — 배경이 칸을 덮으면 선택도 함께 죽는다
    let mut h = 클릭하네스::폴더하나();
    h.panel
        .set_view_mode(crate::ui::view_mode::ViewMode::LargeIcons);
    let out = h.프레임(0.02, Vec::new());
    let (_, 자리) = drawn_text_positions(&out)
        .into_iter()
        .find(|(글, _)| 글 == "하위폴더")
        .expect("폴더 칸이 그려지지 않았다");
    h.클릭(자리 + egui::vec2(6.0, 6.0));
    h.프레임(0.02, Vec::new());
    assert_eq!(
        h.panel.selected_local().len(),
        1,
        "격자 보기에서 한 번 클릭이 항목을 고르지 못했다"
    );
}

#[test]
pub(super) fn 격자_보기의_빈_영역_클릭은_선택을_푼다() {
    // 등록 순서를 앞당긴 뒤에도 배경 자체는 제 일을 해야 한다 (자세히 보기와 같은 규칙)
    let mut h = 클릭하네스::폴더하나();
    h.panel
        .set_view_mode(crate::ui::view_mode::ViewMode::LargeIcons);
    let out = h.프레임(0.02, Vec::new());
    let (_, 자리) = drawn_text_positions(&out)
        .into_iter()
        .find(|(글, _)| 글 == "하위폴더")
        .expect("폴더 칸이 그려지지 않았다");
    h.클릭(자리 + egui::vec2(6.0, 6.0));
    h.프레임(0.02, Vec::new());
    assert_eq!(h.panel.selected_local().len(), 1, "고르기가 되지 않았다");

    // 항목이 없는 아래쪽 빈 자리를 누른다
    h.클릭(egui::pos2(500.0, 550.0));
    h.프레임(0.02, Vec::new());
    assert!(
        h.panel.selected_local().is_empty(),
        "빈 영역을 눌러도 선택이 풀리지 않았다"
    );
}

/// `C:\Docs`를 그려 둔 패널에서 필터 `a`로 검색을 시작하고 결과를 붙인 상태 (FR-70).
/// 워커가 보낼 결과를 시험이 직접 붙인다 — 워커 경로는 `fs::search` 시험이 잰다
pub(super) fn searching_panel(
    icons: &mut IconCache,
    hits: Vec<crate::fs::enumerate::FileEntry>,
) -> (PanelState, egui::Context) {
    let ctx = egui::Context::default();
    let mut panel = docs_panel(icons);
    panel.list.set_filter("a");
    panel.start_search(&crate::ui::egui_view::repaint_of(&ctx));
    assert!(panel.list.is_searching(), "검색이 시작되지 않았다");
    panel.list.append_entries(hits, icons);
    (panel, ctx)
}

#[test]
pub(super) fn 검색_결과는_폴더_목록으로_캐시에_담기지_않는다() {
    let mut icons = IconCache::new();
    let (mut panel, ctx) = searching_panel(&mut icons, vec![search_hit("a.txt", Some("sub"))]);
    assert!(
        panel.list.entries().is_none(),
        "검색 결과를 폴더 목록으로 내줬다"
    );
    // 같은 폴더를 다시 읽는 길(캐시 적중 판정)이 결과를 그 폴더의 목록으로 보지 않는다
    let mut cache = crate::panel::dir_cache::DirCache::new();
    panel.pending_dir = std::path::PathBuf::from(r"C:\Docs");
    panel.load.start(
        std::path::PathBuf::from(r"C:\Docs"),
        &crate::ui::egui_view::repaint_of(&ctx),
    );
    panel.try_cache_hit(&mut icons, &mut cache);
    assert!(cache.get(std::path::Path::new(r"C:\Docs")).is_none());
}

#[test]
pub(super) fn 결과를_열면_그_폴더로_옮겨_그_항목을_고른다() {
    // FR-70 성공 ① — 필터는 비우고, 다 읽은 뒤 그 이름이 골라진다
    let mut icons = IconCache::new();
    let (mut panel, ctx) = searching_panel(&mut icons, vec![search_hit("a.txt", Some("sub"))]);
    panel.handle_list_action(
        FileListAction::Open(0),
        &crate::ui::egui_view::repaint_of(&ctx),
    );
    assert_eq!(panel.pending_dir, std::path::PathBuf::from(r"C:\Docs\sub"));
    assert_eq!(panel.list.filter(), "", "필터가 남았다");
    panel.apply_enumerated(
        EnumOutcome::Ok(batch(&["a.txt", "b.txt"])),
        &mut icons,
        &mut crate::panel::dir_cache::DirCache::new(),
        &crate::ui::egui_view::repaint_of(&ctx),
    );
    assert_eq!(panel.dir(), std::path::Path::new(r"C:\Docs\sub"));
    assert_eq!(
        panel.list.selected_paths(),
        vec![std::path::PathBuf::from(r"C:\Docs\sub\a.txt")],
        "옮긴 폴더에서 그 항목이 골라지지 않았다"
    );
}

#[test]
pub(super) fn 사라진_결과를_열어도_그_폴더로_옮길_뿐이다() {
    // 결과는 작업 뒤 저절로 갱신되지 않는다(D12) — 없어진 파일을 실행하지 않고 폴더만 연다
    let mut icons = IconCache::new();
    let (mut panel, ctx) = searching_panel(&mut icons, vec![search_hit("a.txt", Some("sub"))]);
    panel.handle_list_action(
        FileListAction::Open(0),
        &crate::ui::egui_view::repaint_of(&ctx),
    );
    panel.apply_enumerated(
        EnumOutcome::Ok(batch(&["b.txt"])),
        &mut icons,
        &mut crate::panel::dir_cache::DirCache::new(),
        &crate::ui::egui_view::repaint_of(&ctx),
    );
    assert_eq!(panel.dir(), std::path::Path::new(r"C:\Docs\sub"));
    assert!(panel.list.selected_paths().is_empty());
    assert!(
        panel.pending_select.is_none(),
        "고를 이름이 다음 탐색까지 남았다"
    );
}

#[test]
pub(super) fn 필터를_고치면_검색을_접고_같은_폴더로_돌아온다() {
    // 고른 `sub\a.txt`의 이름으로 뿌리의 `a.txt`가 골라지면 안 된다
    let mut icons = IconCache::new();
    let (mut panel, ctx) = searching_panel(&mut icons, vec![search_hit("a.txt", Some("sub"))]);
    panel.list.toggle_select(0);
    panel.change_filter("ab", &crate::ui::egui_view::repaint_of(&ctx));
    assert!(!panel.search.is_running(), "검색이 멈추지 않았다");
    assert_eq!(panel.pending_dir, std::path::PathBuf::from(r"C:\Docs"));
    assert_eq!(panel.list.filter(), "ab");
    panel.change_filter("", &crate::ui::egui_view::repaint_of(&ctx));
    panel.apply_enumerated(
        EnumOutcome::Ok(batch(&["a.txt", "b.txt"])),
        &mut icons,
        &mut crate::panel::dir_cache::DirCache::new(),
        &crate::ui::egui_view::repaint_of(&ctx),
    );
    assert!(!panel.list.is_searching());
    assert!(
        panel.list.selected_paths().is_empty(),
        "검색 결과의 선택이 뿌리의 같은 이름 파일로 옮겨붙었다"
    );
}

#[test]
pub(super) fn 검색_중에는_변경_감시가_결과를_덮지_않는다() {
    let mut icons = IconCache::new();
    let (mut panel, ctx) = searching_panel(&mut icons, vec![search_hit("a.txt", Some("sub"))]);
    let (tx, rx) = channel();
    let watcher = DirWatcher::start(std::env::temp_dir(), channel().0, None);
    panel.watch = Some(DirWatch { watcher, rx });
    tx.send(()).unwrap();
    panel.poll_watch(&crate::ui::egui_view::repaint_of(&ctx));
    assert!(
        !panel.load.is_loading(),
        "검색 중에 감시 통지로 폴더를 다시 읽었다"
    );
    assert!(panel.list.is_searching());
}

#[test]
pub(super) fn 검색이_아니면_변경_감시가_종전대로_다시_읽는다() {
    // 음성 짝 — 감시 무시는 검색 결과를 보일 때만이다
    let mut icons = IconCache::new();
    let repaint = crate::ui::repaint::Repaint::noop();
    let mut panel = docs_panel(&mut icons);
    let (tx, rx) = channel();
    let watcher = DirWatcher::start(std::env::temp_dir(), channel().0, None);
    panel.watch = Some(DirWatch { watcher, rx });
    tx.send(()).unwrap();
    panel.poll_watch(&repaint);
    assert!(panel.load.is_loading());
}

#[test]
pub(super) fn 원격_탭에서는_필터_enter가_검색을_시작하지_않는다() {
    let (mut panel, _sites) = remote_panel_in(TabPhase::Ok);
    panel.list.set_filter("a");
    panel.start_search(&crate::ui::egui_view::repaint_of(&egui::Context::default()));
    assert!(!panel.list.is_searching());
    assert!(!panel.search.is_running());
}

#[test]
pub(super) fn 다른_폴더로_옮기면_폴더_크기를_버린다() {
    // FR-71 — 세션에 담지 않고, 그 폴더를 떠나면 값도 계산도 버린다
    let mut icons = IconCache::new();
    let mut panel = docs_panel(&mut icons);
    let repaint = crate::ui::repaint::Repaint::noop();
    panel
        .sizes
        .request(vec![std::path::PathBuf::from(r"C:\Docs\사진")], &repaint);
    assert_eq!(
        panel
            .sizes
            .request(vec![std::path::PathBuf::from(r"C:\Docs\사진")], &repaint),
        0
    );
    commit_dir(&mut panel, r"C:\Other", &mut icons);
    assert_eq!(
        panel
            .sizes
            .request(vec![std::path::PathBuf::from(r"C:\Docs\사진")], &repaint),
        1,
        "옮긴 뒤에도 옛 폴더의 요청 기록이 남았다"
    );
}

#[test]
pub(super) fn 고른_것이_있으면_상태_줄에_선택_통계가_선다() {
    // FR-72 — 고르면 `N개 선택 · 합계`, 풀면 종전 `폴더 N 파일 N`
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let mut icons = IconCache::new();
    let mut panel = docs_panel(&mut icons);
    panel.list.toggle_select(1);
    panel.list.toggle_select(2);
    let 고름 = drawn_texts(&draw_once(&mut panel, &SiteStore::new()));
    assert!(
        고름.iter().any(|t| t == "2개 선택 · 0.00 KB"),
        "선택 통계가 상태 줄에 없다: {고름:?}"
    );
    assert!(
        !고름.iter().any(|t| is_item_count(t)),
        "고른 것이 있는데 항목 수를 보였다"
    );

    panel.list.toggle_select(1);
    panel.list.toggle_select(2);
    let 풂 = drawn_texts(&draw_once(&mut panel, &SiteStore::new()));
    assert!(
        풂.iter().any(|t| is_item_count(t)),
        "선택을 풀었는데 항목 수가 없다: {풂:?}"
    );
}

#[test]
pub(super) fn 새_폴더를_만들면_경로가_올라온다() {
    // 되돌리기 기록(FR-74)은 앱이 한다 — 패널은 만든 자리와 도장을 다음 결과로 올려 보낸다
    use std::time::{Duration, Instant};

    let ctx = egui::Context::default();
    let dir = std::env::temp_dir().join(format!("fe_undo_created_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("임시 폴더");
    let mut panel = PanelState::new(dir.clone());
    panel.new_folder(&crate::ui::egui_view::repaint_of(&ctx));
    let deadline = Instant::now() + Duration::from_secs(3);
    while panel.create.is_running() && Instant::now() < deadline {
        panel.poll_create(&crate::ui::egui_view::repaint_of(&ctx));
        std::thread::sleep(Duration::from_millis(5));
    }
    let sites = SiteStore::new();
    let tree = crate::remote::tree_cache::TreeCache::new();
    let mut icons = crate::fs::icons::IconCache::new();
    let mut textures = crate::ui::icon_tex::IconTextures::inline();
    let mut 올라온 = Vec::new();
    for _ in 0..2 {
        let _ = ctx.run_ui(Default::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let ctx = ui.ctx().clone();
                let outcome = panel.show(
                    ui,
                    &ctx,
                    &mut icons,
                    &mut textures,
                    RemoteView {
                        sites: &sites,
                        connected: &[],
                        tree: &tree,
                    },
                    PanelMenuState::for_panes(1),
                    crate::ui::tabs::TransferTargets::default(),
                    &[],
                    drive_rows(),
                );
                올라온.extend(outcome.created);
            });
        });
    }
    assert_eq!(올라온.len(), 1, "한 번만 올라온다: {올라온:?}");
    let (path, stamp) = &올라온[0];
    assert!(path.exists(), "{}", path.display());
    assert!(stamp.is_some(), "도장은 워커가 잰다");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
pub(super) fn zip_탭에서_우클릭은_메뉴를_세우지_않는다() {
    let (mut panel, dir, _archive, ctx, ..) = entered_zip("context");
    for index in [None, Some(1)] {
        let request = panel.handle_list_action(
            FileListAction::Context {
                index,
                pos: crate::ui::egui_view::point(egui::pos2(0.0, 0.0)),
            },
            &ctx,
        );
        assert!(request.is_none(), "셸 메뉴를 청했다");
        assert!(panel.remote_menu_at.is_none(), "원격 메뉴 자리를 세웠다");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
pub(super) fn 비교_중이면_상태_줄에_요약이_선다() {
    // FR-79 — 같은 폴더끼리면 칠할 것이 없어 요약이 켜짐을 알린다
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let (ctx, mut icons, mut cache) = cache_fixture();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    panel.pending_dir = std::path::PathBuf::from(r"C:\Docs");
    panel.pending_nav = PendingNav::None;
    panel.apply_enumerated(
        EnumOutcome::Ok(batch(&["a.txt", "b.txt"])),
        &mut icons,
        &mut cache,
        &ctx,
    );
    let rows = panel.compare_snapshot().expect("로컬 목록").1.to_vec();
    // 목록 맨 앞은 `..` 줄이라 이름으로 골라 상대 쪽을 만든다
    let other: Vec<_> = rows
        .iter()
        .filter(|row| row.name_string() == "a.txt")
        .cloned()
        .collect();
    let (marks, _) = crate::app::compare::compare(&rows, &other);
    panel.set_compare_marks(Some(std::sync::Arc::new(marks)));
    let texts = drawn_texts(&draw_once(&mut panel, &SiteStore::default()));
    assert!(
        texts
            .iter()
            .any(|text| text == "비교 · 한쪽에만 1 · 다름 0"),
        "{texts:?}"
    );
}
