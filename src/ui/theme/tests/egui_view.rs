use super::*;
use eframe::egui;

#[test]
pub(super) fn 규약_검사는_값을_가리지_않는다() {
    // 검사기 자신을 시험한다 — `0`만 잡던 종전 방식이 놓치던 두 형태를 든다
    assert!(menu_frame_sets_corner(
        "egui::Frame::menu(s).fill(a).corner_radius(0).show(ui, |ui| {})"
    ));
    assert!(menu_frame_sets_corner(
        "egui::Frame::menu(s).corner_radius(2).show(ui, |ui| {})"
    ));
    assert!(menu_frame_sets_corner(
        "egui::Frame::menu(s).corner_radius(egui::CornerRadius::ZERO).show(ui, |ui| {})"
    ));
    // 메뉴 프레임이 모서리를 적지 않으면 통과한다
    assert!(!menu_frame_sets_corner(
        "egui::Frame::menu(s).fill(a).stroke(b).show(ui, |ui| {})"
    ));
    // 메뉴가 아닌 프레임의 모서리는 대상이 아니다 (대화 셸 등)
    assert!(!menu_frame_sets_corner(
        "egui::Frame::new().corner_radius(12).show(ui, |ui| {})"
    ));
}

/// 이 파일이 공통 경로를 거친 횟수 — `theme::menu_style` 또는 `widgets::menu_row`.
///
/// **자격 형태를 먼저 세고 그 자리를 지운 뒤 무자격을 센다** — `theme::menu_style(`는
/// `menu_style(`를 부분 문자열로 품고 있어, 따로 세면 한 호출이 둘로 세어져 검사가
/// 통과하지만 아무것도 보증하지 못한다
pub(super) fn style_calls(source: &str) -> usize {
    let code = code_only(source);
    // egui 자신의 메뉴 스타일은 앱 토큰을 세우지 않는다 — 인정하지 않는다
    let code = code.replace("egui::containers::menu::menu_style(", "");
    let qualified =
        code.matches("theme::menu_style(").count() + code.matches("widgets::menu_row(").count();
    let rest = code
        .replace("theme::menu_style(", "")
        .replace("widgets::menu_row(", "")
        // 정의는 호출이 아니다
        .replace("fn menu_style(", "")
        .replace("fn menu_row(", "");
    let bare = rest.matches("menu_style(").count() + rest.matches("menu_row(").count();
    qualified + bare
}

#[test]
pub(super) fn 항목_규약_검사는_네_가지_오차를_피한다() {
    // 검사기 자신을 시험한다 — 아래 넷 중 하나만 어긋나도 검사가 통과하면서
    // 아무것도 보증하지 못하는 상태가 된다
    // ⓐ 자격/무자격 이중계수: `theme::menu_style(` 하나는 **1**이어야 한다
    assert_eq!(style_calls("theme::menu_style(ui);"), 1);
    assert_eq!(style_calls("crate::ui::theme::menu_style(ui);"), 1);
    // ⓑ 정의는 호출이 아니다
    assert_eq!(
        style_calls("pub(crate) fn menu_row(ui: &mut Ui) -> bool {}"),
        0
    );
    // ⓒ 주석 줄은 세지 않는다
    assert_eq!(
        menu_openers("// `SubMenuButton`이 hover로 여는 팝업이다"),
        0
    );
    // ⓓ 같은 자리의 팝업 + `Frame::menu(`는 하나로 센다 — 여는 구문이 `Popup::menu(`든
    // 컨텍스트 메뉴든 마찬가지다(앞엣것만 보면 우클릭 메뉴 쪽이 이중으로 세어진다)
    assert_eq!(
        menu_openers("egui::Popup::menu(&r).frame(egui::Frame::menu(s)).show(|ui| {})"),
        1
    );
    assert_eq!(
        menu_openers("r.context_menu(|ui| { egui::Frame::menu(s).show(ui, |ui| {}) });"),
        1
    );

    // 통과해야 할 형태 — 팝업 둘에 호출 둘
    let 성한_파일 = "egui::Popup::menu(&a).show(|ui| { theme::menu_style(ui); });
                         egui::Popup::menu(&b).show(|ui| { theme::menu_style(ui); });";
    assert_eq!(menu_openers(성한_파일), 2);
    assert_eq!(style_calls(성한_파일), 2);
    // 실패해야 할 형태 — 팝업 둘에 호출 하나(한 곳만 고친 상태)
    let 빠뜨린_파일 = "egui::Popup::menu(&a).show(|ui| { theme::menu_style(ui); });
                           egui::Popup::menu(&b).show(|ui| { 항목(ui); });";
    assert!(menu_openers(빠뜨린_파일) > style_calls(빠뜨린_파일));
    // 실패해야 할 형태 — 하위 메뉴만 있고 호출이 없다
    let 하위메뉴만 = "SubMenuButton::from_button(b).ui(ui, |ui| items(ui));";
    assert!(menu_openers(하위메뉴만) > style_calls(하위메뉴만));
    // 시험 모듈의 호출은 세지 않는다 — 세면 그만큼 여유가 생겨 규약이 헐거워진다
    let 시험만_부르는_파일 = "egui::Popup::menu(&a).show(|ui| { 항목(ui); });
\n                                   #[cfg(test)]
\n                                   mod tests { fn t() { theme::menu_style(ui); } }";
    assert_eq!(style_calls(시험만_부르는_파일), 0);
    // 함수 이름은 진입 API가 아니다 — `menu_button(`으로 넓게 찾으면 여기 걸린다
    assert_eq!(menu_openers("fn show_menu_button(ui: &mut Ui) {}"), 0);
    assert_eq!(menu_openers("ui.menu_button(\"파일\", |ui| {});"), 1);
    assert!(menu_openers(시험만_부르는_파일) > style_calls(시험만_부르는_파일));
}

#[test]
pub(super) fn 팝업_메뉴는_항목_스타일을_거친다() {
    // 규약: 팝업 목록을 여는 자리는 모두 `theme::menu_style`을 거치거나
    // `widgets::menu_row`로 그린다. **개수를 견주는 이유**는 한 파일에 팝업이 여럿인 곳
    // (`sidebar.rs` 셋·`tabs.rs` 둘·`site_manager.rs` 둘)에서 하나만 고쳐도 「있는지」만
    // 보는 검사는 통과하기 때문이다
    let ui_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui");
    let mut sources = Vec::new();
    ui_sources(&ui_dir, &mut sources);
    assert!(!sources.is_empty(), "ui 소스를 하나도 읽지 못했다");

    // 예외는 **경로 전체로** 견준다 — 이름만 보면 하위 폴더의 동명 파일이 조용히 빠진다
    let 예외 = [
        // 이 파일은 규약을 설명하느라 그 문자열을 담고, 시험이 egui 쪽 `menu_style`을 부른다
        ui_dir.join("theme.rs"),
        // 프레임만 열고 한 줄은 `remote_menu`가 그린다 — 그 모듈이 `widgets::menu_row`를 거친다
        ui_dir.join("panel.rs"),
    ];
    let mut 발견 = Vec::new();
    for path in sources {
        if 예외.contains(&path) {
            continue;
        }
        let source = std::fs::read_to_string(&path).expect("소스를 읽지 못했다");
        let (열림, 호출) = (menu_openers(&source), style_calls(&source));
        if 열림 > 호출 {
            발견.push(format!(
                "{}(팝업 {열림} · 호출 {호출})",
                path.file_name().unwrap_or_default().to_string_lossy()
            ));
        }
    }
    assert!(
        발견.is_empty(),
        "팝업을 열면서 공통 항목 스타일을 거치지 않은 곳: {발견:?}"
    );
}

#[test]
pub(super) fn 메뉴_스타일은_egui_기본_위에_앱_값을_세운다() {
    // **실제 팝업과 같은 순서를 흉내 낸다** — `Popup::menu`가 egui의 메뉴 스타일을 먼저
    // 입히고(좌우 여백 2px·평상시 투명) 그 위에 우리 헬퍼가 온다. 이 순서를 빼고 재면
    // egui가 덮는 값을 우리가 되돌려 세우는지 알 수 없다
    let ctx = egui::Context::default();
    let _ = ctx.run_ui(Default::default(), |ui| {
        egui::containers::menu::menu_style(ui.style_mut());
        assert_eq!(
            ui.style().visuals.widgets.inactive.weak_bg_fill,
            egui::Color32::TRANSPARENT,
            "egui 메뉴 스타일이 평상시 줄을 투명으로 둔다는 전제가 깨졌다"
        );

        menu_style(ui);

        let style = ui.style();
        assert_eq!(style.spacing.button_padding.x, MENU_ITEM_PAD_X);
        // 세로 여백이 0이어야 행 높이를 `interact_size.y`가 단독으로 정한다
        assert_eq!(style.spacing.button_padding.y, 0.0);
        assert_eq!(style.spacing.interact_size.y, MENU_ITEM_HEIGHT);

        let corner = egui::CornerRadius::same(MENU_ITEM_CORNER_RADIUS);
        let widgets = &style.visuals.widgets;
        for (이름, state) in [
            ("noninteractive", &widgets.noninteractive),
            ("inactive", &widgets.inactive),
            ("hovered", &widgets.hovered),
            ("active", &widgets.active),
            ("open", &widgets.open),
        ] {
            assert_eq!(state.corner_radius, corner, "{이름} 상태의 모서리");
            assert_eq!(state.expansion, 0.0, "{이름} 상태의 확대");
        }

        // 채움은 세 상태만 — `open`이 빠지면 하위 메뉴가 열린 동안 부모 줄만 색이 다르다
        for (이름, state) in [
            ("hovered", &widgets.hovered),
            ("active", &widgets.active),
            ("open", &widgets.open),
        ] {
            assert_eq!(state.weak_bg_fill, MENU_HOT, "{이름} 상태의 채움");
            assert_eq!(state.bg_fill, MENU_HOT, "{이름} 상태의 배경");
        }

        // 평상시 줄은 투명을 지킨다 — 칠하면 메뉴가 버튼 목록처럼 보인다
        assert_eq!(
            widgets.inactive.weak_bg_fill,
            egui::Color32::TRANSPARENT,
            "평상시 줄에 배경이 생겼다"
        );
    });
}

#[test]
pub(super) fn 메뉴_스타일은_바깥_ui를_오염시키지_않는다() {
    // 전역이 아니라 국소로 덮는다는 것이 이 헬퍼의 전제다 — 새 나가면 앱 전체 버튼이 커진다
    let ctx = egui::Context::default();
    let _ = ctx.run_ui(Default::default(), |ui| {
        let 원래_여백 = ui.style().spacing.button_padding;
        let 원래_높이 = ui.style().spacing.interact_size.y;
        ui.scope(|ui| {
            menu_style(ui);
            assert_eq!(ui.style().spacing.button_padding.x, MENU_ITEM_PAD_X);
        });
        assert_eq!(
            ui.style().spacing.button_padding,
            원래_여백,
            "바깥 Ui의 여백이 함께 바뀌었다"
        );
        assert_eq!(
            ui.style().spacing.interact_size.y,
            원래_높이,
            "바깥 Ui의 최소 높이가 함께 바뀌었다"
        );
    });
}
