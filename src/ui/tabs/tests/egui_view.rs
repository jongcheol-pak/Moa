use super::*;
use eframe::egui;

/// 탭 영역 하나 — 왼쪽 위 모서리를 원점에서 떼어 좌표 계산 실수를 드러낸다
pub(super) fn tab_rect(width: f32) -> egui::Rect {
    egui::Rect::from_min_size(egui::pos2(100.0, 50.0), egui::vec2(width, STRIP_HEIGHT))
}

#[test]
pub(super) fn 세_구역은_서로_겹치지_않는다() {
    for badge in [0.0, SAMPLE_BADGE] {
        for width in [min_width(badge), min_width(badge) + 60.0, 300.0] {
            let rect = tab_rect(width);
            let parts = tab_parts(rect, badge);
            assert!(
                parts.icon.right() <= parts.label.left(),
                "폭 {width}(배지 {badge}): 아이콘과 제목이 겹친다"
            );
            assert!(
                parts.label.right() <= parts.close.left(),
                "폭 {width}(배지 {badge}): 제목과 닫기가 겹친다"
            );
            if let Some(badge_rect) = parts.badge {
                assert!(
                    parts.icon.right() <= badge_rect.left(),
                    "폭 {width}: 아이콘과 배지가 겹친다"
                );
                assert!(
                    badge_rect.right() <= parts.label.left(),
                    "폭 {width}: 배지와 제목이 겹친다"
                );
            }
        }
    }
}

#[test]
pub(super) fn 배지는_아이콘과_제목_사이에_앉는다() {
    // 원본 `:99`의 배치다 — 제목 오른쪽에 두면 이름이 길 때 배지가 화면 밖으로 밀린다
    let parts = tab_parts(tab_rect(300.0), SAMPLE_BADGE);
    let badge = parts.badge.expect("원격 탭에는 배지 자리가 있다");
    assert_eq!(badge.width(), SAMPLE_BADGE);
    assert!(badge.left() < parts.label.left());
    // 로컬 탭에는 배지 자리를 잡지 않는다
    assert!(tab_parts(tab_rect(300.0), 0.0).badge.is_none());
}

#[test]
pub(super) fn 닫기_구역은_항상_탭_안에_있다() {
    // 탭이 좁아져 닫기가 밖으로 밀리면 탭을 닫을 수 없게 된다
    for badge in [0.0, SAMPLE_BADGE] {
        for width in [min_width(badge), min_width(badge) + 60.0, 300.0] {
            let rect = tab_rect(width);
            let parts = tab_parts(rect, badge);
            assert!(
                rect.contains_rect(parts.close),
                "폭 {width}(배지 {badge}): 닫기 구역이 탭을 벗어났다"
            );
        }
    }
}

#[test]
pub(super) fn 최소_폭에서도_아이콘과_배지와_닫기_크기가_유지된다() {
    // 좁아질 때 줄어드는 것은 제목뿐이다 — 아이콘·배지·닫기가 함께 찌그러지면 읽을 수 없다
    let parts = tab_parts(tab_rect(min_width(0.0)), 0.0);
    assert_eq!(parts.icon.width(), TAB_ICON_WIDTH);
    assert_eq!(parts.close.width(), TAB_CLOSE_WIDTH);
    assert_eq!(parts.label.width(), 0.0);

    let remote = tab_parts(tab_rect(min_width(SAMPLE_BADGE)), SAMPLE_BADGE);
    assert_eq!(remote.icon.width(), TAB_ICON_WIDTH);
    assert_eq!(remote.close.width(), TAB_CLOSE_WIDTH);
    assert_eq!(
        remote.badge.map(|b| b.width()),
        Some(SAMPLE_BADGE),
        "배지가 제 폭을 잃었다"
    );
    assert_eq!(remote.label.width(), 0.0);
}

#[test]
pub(super) fn 닫기_구역_안의_클릭만_닫기로_친다() {
    // 이 판정이 뒤집히면 ×를 눌러도 탭 전환만 되는 회귀가 들어온다
    let parts = tab_parts(tab_rect(200.0), 0.0);
    assert!(is_close_hit(&parts, parts.close.center()));
    assert!(!is_close_hit(&parts, parts.label.center()));
    assert!(!is_close_hit(&parts, parts.icon.center()));
}

#[test]
pub(super) fn 받기_대상_탭은_받기_화살표를_단다() {
    // 큐 화면과 같은 글리프·색이어야 "받는 곳"의 뜻이 화면마다 갈리지 않는다 (D9)
    let (down, up, plain) = ids();
    let targets = TransferTargets {
        download: Some(down),
        upload: Some(up),
        can_download: true,
        can_upload: true,
    };
    assert_eq!(
        tab_icon(down, targets),
        widgets::direction_mark(TransferDirection::Download)
    );
    assert_eq!(
        tab_icon(up, targets),
        widgets::direction_mark(TransferDirection::Upload)
    );
    // 대상이 아닌 탭은 폴더 그대로다
    assert_eq!(
        tab_icon(plain, targets),
        (egui_phosphor::regular::FOLDER, theme::FOLDER_ICON)
    );
}

#[test]
pub(super) fn 대상이_없으면_모든_탭이_폴더다() {
    let (a, _, _) = ids();
    assert_eq!(
        tab_icon(a, TransferTargets::default()),
        (egui_phosphor::regular::FOLDER, theme::FOLDER_ICON)
    );
}

#[test]
pub(super) fn 끊긴_원격_탭은_대상이어도_아이콘이_흐리다() {
    // 끊긴 서버는 올릴 수 있는 곳이 아니다 — 화살표만 또렷하면 눌러도 되는 것처럼 보인다
    let up = widgets::direction_mark(TransferDirection::Upload).1;
    let 또렷 = icon_color(up, Some((&TabPhase::Ok, Protocol::Ftp)));
    let 흐림 = icon_color(up, Some((&TabPhase::Connecting, Protocol::Ftp)));
    assert_eq!(또렷, up);
    assert_ne!(흐림, up, "끊긴 원격 탭의 대상 아이콘이 흐려지지 않았다");
    // 로컬 탭(배지 없음)은 늘 또렷하다
    assert_eq!(icon_color(up, None), up);
}

/// 새 탭 메뉴 내용을 그리고 그 안에 실린 글자를 모은다.
///
/// 팝업을 눌러 여는 대신 내용 함수를 직접 그린다 — 무엇이 메뉴에 실렸는지는
/// 그려진 글자로 판정하는 것이 가장 확실하다
pub(super) fn menu_labels(sites: &crate::remote::sites::SiteStore) -> Vec<String> {
    let ctx = egui::Context::default();
    let mut labels = Vec::new();
    let output = ctx.run_ui(Default::default(), |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            let tree = crate::remote::tree_cache::TreeCache::new();
            new_tab_menu_items(
                ui,
                RemoteView {
                    sites,
                    connected: &[],
                    tree: &tree,
                },
                &mut None,
                &mut None,
            );
        });
    });
    for shape in output.shapes {
        collect_text(&shape.shape, &mut labels);
    }
    labels
}

/// 도형 트리를 훑어 글자만 모은다 — 메뉴 항목은 중첩 도형 안에 들어 있다
pub(super) fn collect_text(shape: &egui::epaint::Shape, out: &mut Vec<String>) {
    match shape {
        egui::epaint::Shape::Text(text) => out.push(text.galley.text().to_owned()),
        egui::epaint::Shape::Vec(shapes) => {
            for shape in shapes {
                collect_text(shape, out);
            }
        }
        _ => {}
    }
}

#[test]
pub(super) fn 사이트가_있으면_메뉴가_그_사이트를_싣는다() {
    // 종전에는 `▾` 드롭다운이 하던 일이다 — `+` 메뉴로 옮겨도 목록은 그대로 나와야 한다
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let mut sites = crate::remote::sites::SiteStore::new();
    let id = sites.add("배포 서버");
    // 호스트가 있어야 고르는 자리에 선다 (FR-29)
    if let Some(site) = sites.get_mut(id) {
        site.host = "example.test".to_owned();
    }
    let labels = menu_labels(&sites);
    assert!(
        labels.iter().any(|label| label == "새 탭"),
        "`새 탭`이 첫 항목으로 있어야 한다: {labels:?}"
    );
    assert!(
        labels.iter().any(|label| label == "배포 서버"),
        "등록한 사이트가 메뉴에 없다: {labels:?}"
    );
}

#[test]
pub(super) fn 사이트가_없으면_새_탭만_남는다() {
    // 빈 목록과 구분선을 그리면 무언가 빠진 것처럼 보인다
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let labels = menu_labels(&crate::remote::sites::SiteStore::new());
    assert_eq!(labels, vec!["새 탭".to_owned()], "메뉴에 다른 것이 실렸다");

    // 숨긴 사이트만 남아도 같다 — 목록이 비는 것과 구분되지 않는다
    let mut hidden = crate::remote::sites::SiteStore::new();
    let id = hidden.add("배포 서버");
    // **호스트를 채워야 「숨김」만이 사라진 사유가 된다** (FR-29)
    if let Some(site) = hidden.get_mut(id) {
        site.host = "example.test".to_owned();
    }
    hidden.hide(id);
    assert_eq!(menu_labels(&hidden), vec!["새 탭".to_owned()]);
}
