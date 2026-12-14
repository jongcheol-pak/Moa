use super::*;
use eframe::egui;

/// 사이드바를 한 프레임 그리고 화면에 나온 글자를 모은다
pub(super) fn draw_sidebar(sites: &SiteStore, connected: &[SiteId]) -> Vec<String> {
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
    let ctx = egui::Context::default();
    let mut sidebar = WorkspaceSidebar::new();
    let list = WorkspaceList::new();
    let mut icons = IconCache::new();
    let mut textures = IconTextures::inline();
    let output = ctx.run_ui(Default::default(), |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            sidebar.show(ui, &list, sites, connected, &mut icons, &mut textures);
        });
    });
    let mut found = Vec::new();
    for clipped in &output.shapes {
        collect(&clipped.shape, &mut found);
    }
    found
}

/// `F2`를 한 번 누른 프레임을 그린다 — 키 소유를 바꿔 가며 결과를 견준다
pub(super) fn press_f2(owns_keys: bool) -> WorkspaceSidebar {
    let ctx = egui::Context::default();
    let mut sidebar = WorkspaceSidebar::new();
    let list = WorkspaceList::new();
    let sites = SiteStore::new();
    let mut icons = IconCache::new();
    let mut textures = IconTextures::inline();
    let mut input = egui::RawInput::default();
    input.events.push(egui::Event::Key {
        key: egui::Key::F2,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    // 그린 결과는 보지 않는다 — 이 시험이 견주는 것은 편집 상태다
    let _ = ctx.run_ui(input, |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            sidebar.set_owns_keys(owns_keys);
            sidebar.show(ui, &list, &sites, &[], &mut icons, &mut textures);
        });
    });
    sidebar
}

#[test]
pub(super) fn 키를_갖지_않으면_f2로_이름_편집이_열리지_않는다() {
    // 파일 목록을 누른 뒤 F2를 누르면 파일 이름을 고쳐야 한다 (FR-12) —
    // 종전에는 `ui.input`이 창 전체 입력이라 여기서도 편집이 열렸다
    // (`docs/plans/deferred.md` 2026-07-28 항목의 바로 그 문제다)
    assert!(press_f2(false).editing.is_none());
}

#[test]
pub(super) fn 키를_가지면_f2로_이름_편집이_열린다() {
    // 사이드바를 누른 뒤 F2를 누르면 워크스페이스 이름 편집이다
    assert!(press_f2(true).editing.is_some());
}

#[test]
pub(super) fn 사이트_삭제_줄은_원본의_파괴색을_쓴다() {
    // 인벤토리 #10 · 원본 `:359`의 `style-hover:background:#C42B1C` — 도는 전송이 끊기고
    // 큐가 비워지는 되돌릴 수 없는 조작이라 그 색을 되살렸다 (2026-08-21 사용자 결정).
    // 값은 `theme`이 쥔다 — 메뉴 파일에 박으면 같은 값이 다시 자리마다 갈린다(AGENTS)
    assert_eq!(
        theme::MENU_HOT_DANGER,
        egui::Color32::from_rgb(0xC4, 0x2B, 0x1C)
    );
    // 메뉴의 다른 줄·다른 팝업은 종전 색 그대로다
    assert_ne!(theme::MENU_HOT_DANGER, theme::MENU_HOT);
}

#[test]
pub(super) fn 연결_섹션은_사이트를_이름과_프로토콜로_보인다() {
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    // Acceptance ① — 등록된 사이트가 헤더 아래에 줄로 선다
    let mut sites = SiteStore::new();
    let id = sites.add("배포 서버");
    // 호스트가 있어야 고르는 자리에 선다 (FR-29)
    if let Some(site) = sites.get_mut(id) {
        site.host = "example.test".to_owned();
    }
    let texts = draw_sidebar(&sites, &[]);
    assert!(texts.iter().any(|t| t == "연결"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "배포 서버"), "{texts:?}");
    // 새 사이트의 기본 프로토콜은 FTP다
    assert!(texts.iter().any(|t| t == "ftp"), "{texts:?}");
}

#[test]
pub(super) fn 사이트가_없으면_헤더만_남는다() {
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    // plan Edge Case — 빈 목록에서도 섹션이 사라지지 않는다
    let texts = draw_sidebar(&SiteStore::new(), &[]);
    assert!(texts.iter().any(|t| t == "연결"), "{texts:?}");
}

#[test]
pub(super) fn 숨긴_사이트는_사이드바에서만_사라진다() {
    // Acceptance ③ · README §1 — 사이트 관리자 목록에는 그대로 남아야 한다
    let mut sites = SiteStore::new();
    let id = sites.add("배포 서버");
    // **호스트를 채워야 「숨김」만이 사라진 사유가 된다** (FR-29)
    if let Some(site) = sites.get_mut(id) {
        site.host = "example.test".to_owned();
    }
    sites.hide(id);

    assert!(sites.get(id).is_some(), "사이트가 저장소에서 지워졌다");
    assert_eq!(sites.visible().count(), 0);
    let texts = draw_sidebar(&sites, &[]);
    assert!(
        !texts.iter().any(|t| t == "배포 서버"),
        "숨긴 사이트가 사이드바에 남았다: {texts:?}"
    );
}
