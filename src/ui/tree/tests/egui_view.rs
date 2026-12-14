use super::*;
use eframe::egui;

/// 그려진 셰이프에서 **아이콘 수**를 센다 — 아이콘은 텍스처를 입힌 사각형이라 `Mesh`다.
/// 배지 시험이 "텍스처가 정말 없었는가"를 가리는 데 쓴다
pub(super) fn count_icons(output: &egui::FullOutput) -> usize {
    fn count(shape: &egui::Shape, found: &mut usize) {
        match shape {
            egui::Shape::Mesh(_) => *found += 1,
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

/// 그려진 셰이프에서 연결 끊김 배지 수를 센다 — 배지는 글자가 아니라 채워진 원이다
pub(super) fn count_badges(output: &egui::FullOutput) -> usize {
    fn count(shape: &egui::Shape, found: &mut usize) {
        match shape {
            egui::Shape::Circle(circle) if circle.fill == theme::OFFLINE_BADGE => *found += 1,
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

/// `show_node`를 직접 그려 배지 수를 돌려준다 (T5).
///
/// **`show`를 거치지 않는 이유**: 드라이브 뿌리는 기본 접힌 상태로 그려지므로
/// (`CollapsingState::load_with_default_open(.., false)`) 화면을 몇 프레임 돌려도
/// **하위 폴더 재귀 호출부를 지나지 않는다**. 그 갈래(`drive: None`)에서 배지가
/// 꺼지는지 보려면 이렇게 직접 부르는 수밖에 없다 (2026-08-17 리뷰 지적)
pub(super) fn badges_of_node(drive: Option<&DriveRow>, icons: &mut IconCache) -> (usize, usize) {
    let ctx = egui::Context::default();
    let mut view = FolderTreeView::new();
    let mut textures = IconTextures::inline();
    let himl = icons.himl();
    let mut counted = (0, 0);
    // 한 프레임이면 충분하다 — 배지는 아이콘 텍스처와 묶여 있지 않다(`tree_row`).
    // 그래도 몇 프레임 돌리는 것은 첫 프레임에 글꼴·레이아웃이 준비되는 egui의
    // 성질에 기대지 않으려는 것이다
    for _ in 0..8 {
        let output = ctx.run_ui(Default::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                textures.begin_frame();
                let inner = ui.ctx().clone();
                let mut row = RowCtx {
                    textures: &mut textures,
                    ctx: &inner,
                    himl,
                };
                let mut outcome = TreeOutcome::default();
                view.show_node(
                    ui,
                    Path::new(r"C:\"),
                    "드라이브",
                    drive,
                    &mut outcome,
                    icons,
                    &mut row,
                );
            });
        });
        counted = (count_badges(&output), count_icons(&output));
        // 아이콘까지 올라온 프레임을 기다린다 — 배지만 보고 끝내면 "텍스처가 없었다"와
        // "아직 안 올라왔다"를 가릴 수 없다
        if counted.1 > 0 {
            break;
        }
    }
    counted
}

/// 세로로 20px씩 쌓인 줄 자리들
pub(super) fn 줄자리(count: usize) -> Vec<egui::Rect> {
    (0..count)
        .map(|index| {
            egui::Rect::from_min_size(
                egui::pos2(0.0, index as f32 * 20.0),
                egui::vec2(100.0, 20.0),
            )
        })
        .collect()
}

#[test]
pub(super) fn 줄_가운데를_지나면_그_아래로_놓는다() {
    let rects = 줄자리(3);
    assert_eq!(insert_index_at(-5.0, &rects), 0, "맨 위보다 위");
    assert_eq!(insert_index_at(5.0, &rects), 0, "첫 줄 위쪽 절반");
    assert_eq!(insert_index_at(15.0, &rects), 1, "첫 줄 아래쪽 절반");
    assert_eq!(insert_index_at(500.0, &rects), 3, "맨 아래보다 아래");
}

#[test]
pub(super) fn 놓일_자리_선은_그_줄의_경계에_선다() {
    let rects = 줄자리(3);
    assert_eq!(insert_line_y(0, &rects), Some(0.0));
    assert_eq!(insert_line_y(1, &rects), Some(20.0));
    assert_eq!(insert_line_y(3, &rects), Some(60.0));
    assert_eq!(insert_line_y(0, &[]), None, "줄이 없으면 그을 것도 없다");
}

#[test]
pub(super) fn 드라이브_갈래는_끊긴_상태를_배지로_그린다() {
    // 이 시험이 짝의 기준선이다 — 하네스가 배지를 그릴 수 있음을 먼저 입증한다.
    // 그러지 않으면 아래 시험의 `0`이 "갈래가 꺼져서"인지 "아이콘이 안 올라와서"인지
    // 가릴 수 없다
    let mut icons = IconCache::new();
    let drive = offline_drive(&mut icons);
    assert_eq!(
        badges_of_node(Some(&drive), &mut icons).0,
        1,
        "끊긴 드라이브 갈래에 배지가 그려지지 않았다"
    );
}

#[test]
pub(super) fn 아이콘_텍스처가_없어도_배지는_그려진다() {
    // **이 시험이 배지를 텍스처와 분리한 이유 그 자체다** (2026-08-17 리뷰 지적).
    // `IconTextures`는 변환에 실패한 인덱스를 몇 번 다시 시도하지만 **늘 실패하는
    // 자리는 끝내 포기한다** — 배지를 텍스처 성공에 묶어 두면 그 드라이브는 아이콘도
    // 배지도 없어 **끊긴 것을 화면으로 알 수 없다**. 없는 인덱스로 그 상황을 만들어
    // 확인한다. 이 시험이 없으면 분리가 실수로 되돌아가도 `cargo test`가 잡지 못한다
    let mut icons = IconCache::new();
    let drive = offline_drive_with_icon(i32::MAX);
    let (배지, 아이콘) = badges_of_node(Some(&drive), &mut icons);
    assert_eq!(
        아이콘, 0,
        "없는 인덱스인데 텍스처가 만들어졌다 — 이 시험이 겨냥한 상황이 아니다"
    );
    assert_eq!(
        배지, 1,
        "텍스처가 없는 줄에서 배지가 사라졌다 — 배지가 다시 텍스처에 묶였다"
    );
}

#[test]
pub(super) fn 하위_폴더_갈래에는_배지가_꺼진다() {
    // T5 Acceptance — 하위 폴더는 드라이브 줄과 **같은 `show_node`**를 지나므로,
    // 그 자리에서 `false`가 흐르는지 본다. 위 시험이 같은 하네스로 배지 1을 관측하므로
    // 여기의 0은 갈래가 꺼진 결과다
    let mut icons = IconCache::new();
    assert_eq!(
        badges_of_node(None, &mut icons).0,
        0,
        "하위 폴더 갈래에 배지가 그려졌다"
    );
}

/// 원격 트리를 한 프레임 그리고 결과를 돌려준다
pub(super) fn draw_remote(cache: &TreeCache, root: &str) -> TreeOutcome {
    let ctx = egui::Context::default();
    let mut view = FolderTreeView::new();
    let mut icons = IconCache::new();
    let mut textures = IconTextures::inline();
    let mut outcome = TreeOutcome::default();
    let _ = ctx.run_ui(Default::default(), |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            textures.begin_frame();
            outcome = view.show(
                ui,
                TreeSource::Remote {
                    conn: ConnectionId(1),
                    root: RemotePath::new(root),
                    cache,
                },
                // 원격 트리에는 즐겨찾기가 서지 않는다 — 그래도 인자는 받는다
                &[FavoriteEntry {
                    path: PathBuf::from(r"D:\작업"),
                    label: None,
                    removable: true,
                    missing: false,
                }],
                // 드라이브 줄도 로컬 트리의 것이라 원격에는 서지 않는다
                &[],
                &mut icons,
                &mut textures,
            );
        });
    });
    outcome
}

#[test]
pub(super) fn 처음_펼친_원격_폴더만_조회를_청한다() {
    // Acceptance ②의 화면 절반 — 캐시가 답을 들고 있으면 청하지 않는다.
    // (같은 폴더를 두 번 펼쳐도 서버에 한 번만 가는 것은 `TreeCache::begin`이 막는다)
    let mut cache = TreeCache::new();
    let conn = ConnectionId(1);
    let root = RemotePath::new("/");

    // 뿌리는 펼친 채로 시작하므로 첫 프레임에 곧바로 하위를 청한다
    let first = draw_remote(&cache, "/");
    assert_eq!(
        first.requests,
        vec![TreeRequest::Remote {
            conn,
            path: root.clone()
        }],
        "펼쳐진 뿌리가 하위를 청하지 않았다"
    );

    // 답이 담기면 화면은 그것을 그린다 — 이때는 새 요청이 없다
    cache.begin(conn, &root);
    cache.fill(
        conn,
        0,
        &root,
        vec![RemoteEntry {
            name: "var".to_owned(),
            is_dir: true,
            is_symlink: false,
            link_target: None,
            size: 0,
            modified: None,
            mode: None,
            owner: None,
        }],
    );
    let loaded = draw_remote(&cache, "/");
    assert!(loaded.requests.is_empty(), "이미 읽은 것을 또 청했다");
    assert!(loaded.chosen.is_none());
}
