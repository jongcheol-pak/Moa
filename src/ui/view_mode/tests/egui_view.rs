use super::*;
use eframe::egui;

#[test]
pub(super) fn 열_수는_뷰포트_폭에_맞춰_정해진다() {
    // 큰 아이콘 셀 폭 120 + 간격 8 → 128마다 한 칸, 마지막 칸은 간격이 없다
    let metrics = grid_metrics(ViewMode::LargeIcons, egui::vec2(400.0, 600.0), 10);
    assert_eq!(metrics.columns, 3, "120*3 + 8*2 = 376 <= 400");
    assert_eq!(metrics.rows, 4, "10개를 3열로 놓으면 4줄");
}

#[test]
pub(super) fn 폭이_한_칸보다_좁아도_한_열은_그린다() {
    // 0열이 되면 나눗셈에서 죽고, 아주 큰 아이콘은 좁은 패널에서 늘 이 경우다
    let metrics = grid_metrics(ViewMode::ExtraLargeIcons, egui::vec2(50.0, 600.0), 5);
    assert_eq!(metrics.columns, 1);
    assert_eq!(metrics.rows, 5);
}

#[test]
pub(super) fn 항목이_없으면_어느_흐름이든_빈_격자다() {
    // 세로 흐름(목록)은 줄 수를 뷰포트 높이로 정하므로, 0개 처리를 따로 하지 않으면
    // 그릴 것이 없는데도 콘텐츠 높이가 남아 스크롤 막대가 허공을 가리킨다
    for mode in [ViewMode::MediumIcons, ViewMode::List, ViewMode::Details] {
        let metrics = grid_metrics(mode, egui::vec2(800.0, 600.0), 0);
        assert_eq!(metrics.rows, 0, "{mode:?}: 줄이 남았다");
        assert_eq!(metrics.columns, 0, "{mode:?}: 열이 남았다");
        assert_eq!(
            metrics.content_size(),
            egui::vec2(0.0, 0.0),
            "{mode:?}: 콘텐츠 크기가 0이 아니다"
        );
        assert_eq!(metrics.visible_range(0.0, 600.0, 0), 0..0, "{mode:?}");
    }
}

#[test]
pub(super) fn 목록은_세로로_채운_뒤_오른쪽_열로_넘어간다() {
    // 높이 68 → 20+8=28 간격으로 2줄(20*2+8=48 <= 68, 3줄이면 76 > 68)
    let metrics = grid_metrics(ViewMode::List, egui::vec2(600.0, 68.0), 5);
    assert_eq!(metrics.rows, 2);
    assert_eq!(metrics.columns, 3, "5개를 2줄로 놓으면 3열");
    // 0,1은 첫 열 위아래 / 2는 둘째 열 맨 위
    assert_eq!(metrics.item_rect(0).min.x, 0.0);
    assert_eq!(metrics.item_rect(1).min.x, 0.0);
    assert!(metrics.item_rect(1).min.y > metrics.item_rect(0).min.y);
    assert!(metrics.item_rect(2).min.x > metrics.item_rect(0).min.x);
    assert_eq!(metrics.item_rect(2).min.y, 0.0);
}

#[test]
pub(super) fn 아이콘_격자는_가로로_채운_뒤_다음_줄로_넘어간다() {
    let metrics = grid_metrics(ViewMode::LargeIcons, egui::vec2(400.0, 600.0), 7);
    assert_eq!(metrics.columns, 3);
    // 0,1,2는 첫 줄 / 3은 둘째 줄 맨 왼쪽
    assert_eq!(metrics.item_rect(0).min.y, metrics.item_rect(2).min.y);
    assert!(metrics.item_rect(1).min.x > metrics.item_rect(0).min.x);
    assert_eq!(metrics.item_rect(3).min.x, 0.0);
    assert!(metrics.item_rect(3).min.y > metrics.item_rect(0).min.y);
}

#[test]
pub(super) fn 칸은_서로_겹치지_않는다() {
    // 간격 계산이 틀리면 아이콘·이름이 옆 칸을 침범한다
    let metrics = grid_metrics(ViewMode::MediumIcons, egui::vec2(500.0, 400.0), 12);
    for index in 0..11 {
        let a = metrics.item_rect(index);
        for other in (index + 1)..12 {
            let b = metrics.item_rect(other);
            assert!(!a.intersects(b), "{index}번과 {other}번 칸이 겹친다");
        }
    }
}

#[test]
pub(super) fn 콘텐츠_크기는_칸과_간격의_합이다() {
    let metrics = grid_metrics(ViewMode::LargeIcons, egui::vec2(400.0, 600.0), 7);
    // 3열 3줄 → 120*3 + 8*2 = 376 / 150*3 + 8*2 = 466
    assert_eq!(metrics.content_size(), egui::vec2(376.0, 466.0));
}

#[test]
pub(super) fn 보이는_범위만_돌려준다() {
    // 1만 개를 다 그리면 스크롤이 멈춘다 (NFR-3)
    let metrics = grid_metrics(ViewMode::MediumIcons, egui::vec2(500.0, 400.0), 10_000);
    let range = metrics.visible_range(0.0, 400.0, 10_000);
    assert!(range.start == 0);
    assert!(
        range.len() < 100,
        "화면에 보이는 것보다 훨씬 많이 그리려 한다: {}",
        range.len()
    );
}

#[test]
pub(super) fn 스크롤을_내리면_범위도_내려간다() {
    let metrics = grid_metrics(ViewMode::MediumIcons, egui::vec2(500.0, 400.0), 10_000);
    let top = metrics.visible_range(0.0, 400.0, 10_000);
    let down = metrics.visible_range(4000.0, 4400.0, 10_000);
    assert!(down.start > top.end, "스크롤해도 같은 범위를 그린다");
    assert!(down.end <= 10_000);
}

#[test]
pub(super) fn 범위는_항목_수를_넘지_않는다() {
    // 마지막 줄이 덜 찬 경우 — 넘으면 인덱싱에서 죽는다
    let metrics = grid_metrics(ViewMode::LargeIcons, egui::vec2(400.0, 600.0), 7);
    let range = metrics.visible_range(0.0, 10_000.0, 7);
    assert!(range.end <= 7);
}

#[test]
pub(super) fn 자세히와_내용은_한_줄에_하나씩이다() {
    for mode in [ViewMode::Details, ViewMode::Content] {
        let metrics = grid_metrics(mode, egui::vec2(800.0, 600.0), 5);
        assert_eq!(metrics.columns, 1, "{mode:?}");
        assert_eq!(metrics.rows, 5, "{mode:?}");
    }
}

#[test]
pub(super) fn 한_줄_모드의_칸은_뷰포트_폭을_채운다() {
    // 셀 가로값이 0인 채로 두면 행 배경·선택 표시가 폭 0이 되어 보이지 않는다
    for mode in [ViewMode::Details, ViewMode::Content] {
        let metrics = grid_metrics(mode, egui::vec2(800.0, 600.0), 3);
        assert_eq!(metrics.cell.x, 800.0, "{mode:?}");
        assert_eq!(metrics.item_rect(0).width(), 800.0, "{mode:?}");
    }
}

#[test]
pub(super) fn 한_줄_모드의_행은_세로로만_쌓인다() {
    let metrics = grid_metrics(ViewMode::Content, egui::vec2(800.0, 600.0), 3);
    assert_eq!(metrics.item_rect(0).min.x, metrics.item_rect(2).min.x);
    assert!(metrics.item_rect(1).min.y > metrics.item_rect(0).min.y);
}
