use super::*;
use eframe::egui;

/// 격자를 한 프레임 그리고 이번 프레임에 "보인 파일"로 수집된 목록을 돌려준다.
/// `preloaded`에 담긴 이름은 텍스처가 이미 올라간 상태로 만든다
pub(super) fn visible_after_draw(
    mode: ViewMode,
    names: &[&str],
    preloaded: &[&str],
    show_extensions: bool,
) -> Vec<PathBuf> {
    let dir = PathBuf::from(r"C:\테스트");
    let ctx = egui::Context::default();
    crate::ui::app::install_fonts(&ctx, None);

    // 텍스처를 미리 올려 둔다 — 픽셀 캐시에 넣고 sync로 승격시킨다
    let mut cache = ThumbnailCache::new();
    for name in preloaded {
        cache.accept_for_test(
            dir.join(name),
            Some(ThumbnailImage {
                width: 2,
                height: 2,
                rgba: vec![255; 16],
            }),
        );
    }
    let mut textures = ThumbnailTextures::new();
    textures.sync(&ctx, &cache);
    assert_eq!(
        textures.len(),
        preloaded.len(),
        "사전 준비한 텍스처가 올라가지 않았다"
    );

    let entries: Vec<FileEntry> = names.iter().map(|name| entry(name, false)).collect();
    let mut icon_indices = vec![None; entries.len()];
    let type_names: Vec<String> = names.iter().map(|_| "파일".to_owned()).collect();
    let selection = BTreeSet::new();
    let mut visible = Vec::new();
    let mut icons = IconCache::new();
    let mut icon_textures = IconTextures::inline();

    let _ = ctx.run_ui(Default::default(), |ui| {
        visible.clear();
        show(
            ui,
            GridInput {
                rename: None,
                cut_marks: &HashSet::new(),
                dir: &dir,
                entries: &entries,
                icon_indices: &mut icon_indices,
                selection: &selection,
                type_names: &type_names,
                show_extensions,
                mode,
                thumbnails: &textures,
                visible: &mut visible,
                local_paths: true,
                scroll_to: None,
                compare: &[],
            },
            &mut icons,
            &mut icon_textures,
        );
    });
    visible.into_iter().map(|(path, _)| path).collect()
}

/// 크기만 다르게 둔 썸네일 그림 — 텍스처 id는 이 판정에 쓰이지 않는다
pub(super) fn thumb(width: usize, height: usize) -> CellArt {
    CellArt {
        id: egui::TextureId::default(),
        size: [width, height],
        upscale: false,
    }
}

/// 같은 크기의 형식 아이콘 — 늘려서라도 자리를 채운다
pub(super) fn icon_art(width: usize, height: usize) -> CellArt {
    CellArt {
        upscale: true,
        ..thumb(width, height)
    }
}

pub(super) fn slot(size: f32) -> egui::Rect {
    egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::Vec2::splat(size))
}

#[test]
pub(super) fn 가로가_긴_썸네일은_늘리지_않고_자리_안에_넣는다() {
    // 셸이 비율을 지켜 만든 썸네일(1920×1080 → 256×144)을 정사각형 아이콘 자리에
    // 그대로 그리면 세로로 늘어난다 — 탐색기와 달라 보이던 원인
    let slot = slot(96.0);
    let drawn = thumb(256, 144).fit(slot, 1.0);
    assert_eq!(drawn.width(), 96.0, "긴 쪽은 자리를 꽉 채운다");
    assert_eq!(drawn.height(), 54.0, "짧은 쪽은 원본 비율을 지킨다");
    assert_eq!(drawn.center(), slot.center(), "자리 가운데에 놓인다");
}

#[test]
pub(super) fn 세로가_긴_썸네일도_같은_규칙을_따른다() {
    let slot = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::Vec2::splat(48.0));
    let drawn = thumb(60, 120).fit(slot, 1.0);
    assert_eq!(drawn.height(), 48.0);
    assert_eq!(drawn.width(), 24.0);
    assert_eq!(drawn.center(), slot.center());
}

#[test]
pub(super) fn 자리보다_작은_썸네일은_키우지_않는다() {
    // 탐색기와 같은 규칙 — 작은 그림을 칸에 맞춰 늘리면 뭉개지기만 한다
    let slot = slot(96.0);
    let drawn = thumb(32, 32).fit(slot, 1.0);
    assert_eq!(
        drawn.size(),
        egui::vec2(32.0, 32.0),
        "원본 크기 그대로 놓는다"
    );
    assert_eq!(drawn.center(), slot.center());
}

#[test]
pub(super) fn 확대_금지는_화면_배율을_따른다() {
    // 자리는 논리 좌표, 그림 크기는 물리 픽셀이다 — 125% 배율에서 96px 그림은
    // 물리 픽셀 1:1로 얹으면 논리 좌표 76.8이며 그보다 크게 그리지 않는다
    let drawn = thumb(96, 96).fit(slot(96.0), 1.25);
    assert_eq!(drawn.size(), egui::vec2(76.8, 76.8));
}

#[test]
pub(super) fn 형식_아이콘은_작아도_자리를_채운다() {
    // 크기별 이미지 리스트를 얻지 못해 16px로 폴백했을 때 큰 칸이 비어 보이면 안 된다
    assert_eq!(icon_art(16, 16).fit(slot(96.0), 1.0), slot(96.0));
}

#[test]
pub(super) fn 정사각형_아이콘은_자리를_그대로_채운다() {
    // 형식 아이콘은 정사각형이라 이 계산을 거쳐도 종전과 같아야 한다
    assert_eq!(icon_art(256, 256).fit(slot(96.0), 1.0), slot(96.0));
}

#[test]
pub(super) fn 크기를_알_수_없으면_자리를_그대로_쓴다() {
    // 0으로 나누지 않는다 — 변환이 어긋나 빈 크기가 와도 그리기는 계속돼야 한다
    assert_eq!(thumb(0, 0).fit(slot(32.0), 1.0), slot(32.0));
}

#[test]
pub(super) fn 텍스처가_이미_있어도_보이는_것으로_보고한다() {
    // 이 목록이 곧 "최근 사용" 갱신 대상이다 — 텍스처가 없을 때만 담으면, 텍스처가
    // 올라간 뒤로 갱신이 멈춰 **화면에 떠 있는 썸네일이 축출됐다 다시 만들어지길
    // 반복한다**(200장 넘는 폴더에서 재현). T14 quality 리뷰 M2
    let visible = visible_after_draw(
        ViewMode::MediumIcons,
        &["사진1.jpg", "사진2.jpg"],
        &["사진1.jpg"], // 첫 장은 텍스처가 이미 올라간 상태
        true,
    );
    assert!(
        visible.iter().any(|p| p.ends_with("사진1.jpg")),
        "텍스처가 있다는 이유로 보고에서 빠졌다 — LRU 갱신이 멈춘다: {visible:?}"
    );
    assert!(visible.iter().any(|p| p.ends_with("사진2.jpg")));
}

#[test]
pub(super) fn 자세히와_목록에서는_썸네일을_요청하지_않는다() {
    // 16px 자리에 미리보기는 알아볼 수 없고 디스크만 읽는다 (FR-24)
    let visible = visible_after_draw(ViewMode::List, &["사진1.jpg"], &[], true);
    assert!(
        visible.is_empty(),
        "목록 보기가 썸네일을 요청했다: {visible:?}"
    );
}

#[test]
pub(super) fn 폴더는_썸네일을_요청하지_않는다() {
    // 폴더는 폴더 아이콘이 맞다 — 셸에 물어도 의미가 없다
    let dir = PathBuf::from(r"C:\테스트");
    let ctx = egui::Context::default();
    crate::ui::app::install_fonts(&ctx, None);
    let entries = vec![entry("문서", true), entry("사진.jpg", false)];
    let mut icon_indices = vec![None; entries.len()];
    let type_names = vec!["폴더".to_owned(), "파일".to_owned()];
    let selection = BTreeSet::new();
    let mut visible = Vec::new();
    let textures = ThumbnailTextures::new();
    let mut icons = IconCache::new();
    let mut icon_textures = IconTextures::inline();

    let _ = ctx.run_ui(Default::default(), |ui| {
        visible.clear();
        show(
            ui,
            GridInput {
                rename: None,
                cut_marks: &HashSet::new(),
                dir: &dir,
                entries: &entries,
                icon_indices: &mut icon_indices,
                selection: &selection,
                type_names: &type_names,
                show_extensions: true,
                mode: ViewMode::MediumIcons,
                thumbnails: &textures,
                visible: &mut visible,
                local_paths: true,
                scroll_to: None,
                compare: &[],
            },
            &mut icons,
            &mut icon_textures,
        );
    });
    assert_eq!(visible.len(), 1, "폴더까지 요청했다: {visible:?}");
    assert!(visible[0].0.ends_with("사진.jpg"));
}

#[test]
pub(super) fn 비교_강조는_격자_칸에_칠해진다() {
    // FR-79 — 자세히 보기와 같은 색이 칸 배경에 깔린다
    use crate::app::compare::Mark;
    let dir = PathBuf::from(r"C:\테스트");
    let ctx = egui::Context::default();
    let entries = vec![entry("a.txt", false), entry("b.txt", false)];
    let mut icon_indices = vec![None; entries.len()];
    let type_names = vec!["파일".to_owned(), "파일".to_owned()];
    let selection = BTreeSet::new();
    let mut visible = Vec::new();
    let textures = ThumbnailTextures::new();
    let mut icons = IconCache::new();
    let mut icon_textures = IconTextures::inline();
    let marks = [Some(Mark::Differs), Some(Mark::OnlyHere)];

    let output = ctx.run_ui(Default::default(), |ui| {
        show(
            ui,
            GridInput {
                rename: None,
                cut_marks: &HashSet::new(),
                dir: &dir,
                entries: &entries,
                icon_indices: &mut icon_indices,
                selection: &selection,
                type_names: &type_names,
                show_extensions: true,
                mode: ViewMode::MediumIcons,
                thumbnails: &textures,
                visible: &mut visible,
                local_paths: true,
                scroll_to: None,
                compare: &marks,
            },
            &mut icons,
            &mut icon_textures,
        );
    });
    let fills: Vec<egui::Color32> = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect) => Some(rect.fill),
            _ => None,
        })
        .collect();
    assert!(fills.contains(&theme::COMPARE_ONLY), "{fills:?}");
    assert!(fills.contains(&theme::COMPARE_DIFF), "{fills:?}");
}

#[test]
pub(super) fn 원격_항목도_격자로_그려진다() {
    // 렌더가 구체 타입을 모르게 됐는지 확인한다 — 원격 항목은 썸네일 비대상이라
    // 로컬 경로로 하는 일(썸네일 요청)을 하지 않아야 한다 (D11)
    use crate::remote::types::RemoteEntry;

    let ctx = egui::Context::default();
    crate::ui::app::install_fonts(&ctx, None);
    let rows = vec![
        RemoteEntry {
            name: "public_html".to_owned(),
            is_dir: true,
            is_symlink: false,
            link_target: None,
            size: 0,
            modified: Some(1_700_000_000),
            mode: Some(0o755),
            owner: Some("deploy".to_owned()),
        },
        RemoteEntry {
            name: "app.bundle.js".to_owned(),
            is_dir: false,
            is_symlink: false,
            link_target: None,
            size: 4096,
            modified: Some(1_700_000_100),
            mode: Some(0o644),
            owner: Some("deploy".to_owned()),
        },
    ];
    let mut icon_indices = vec![None; rows.len()];
    let type_names: Vec<String> = vec!["폴더".to_owned(), "JS 파일".to_owned()];
    let selection = BTreeSet::new();
    let mut visible = Vec::new();
    let mut icons = IconCache::new();
    let mut icon_textures = IconTextures::inline();
    let textures = ThumbnailTextures::new();
    let dir = PathBuf::new();

    let _ = ctx.run_ui(Default::default(), |ui| {
        show(
            ui,
            GridInput {
                rename: None,
                cut_marks: &HashSet::new(),
                dir: &dir,
                entries: &rows,
                icon_indices: &mut icon_indices,
                selection: &selection,
                type_names: &type_names,
                show_extensions: true,
                mode: ViewMode::LargeIcons,
                thumbnails: &textures,
                visible: &mut visible,
                local_paths: false,
                compare: &[],
                scroll_to: None,
            },
            &mut icons,
            &mut icon_textures,
        );
    });

    assert!(
        visible.is_empty(),
        "원격 항목은 썸네일을 요청하지 않아야 한다: {visible:?}"
    );
}
