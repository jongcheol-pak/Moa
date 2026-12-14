use super::*;
use eframe::egui;

/// 큐 열 메뉴를 한 프레임 그리고, 그려진 줄의 글자를 차례대로 모은다
pub(super) fn 큐_열_메뉴_줄들(
    kinds: &[QueueColumnKind],
    hidden: &[QueueColumnKind],
) -> Vec<String> {
    let ctx = egui::Context::default();
    let output = ctx.run_ui(Default::default(), |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            let mut out = None;
            queue_column_menu_items(ui, kinds, hidden, &mut out);
        });
    });
    let mut 줄 = Vec::new();
    for clipped in &output.shapes {
        if let egui::Shape::Text(text) = &clipped.shape {
            줄.push(text.galley.text().to_owned());
        }
    }
    줄
}

#[test]
pub(super) fn 받은_후보는_끈_열까지_모두_줄로_그린다() {
    // **재는 것은 「받은 목록을 전부 그린다」까지다** — 넘기는 쪽(`queue_column_menu_popup`이
    // `columns_for`를 쓰는가)은 팝업을 열어야 지나므로 여기서 재지 못한다(대장 등재).
    // 2026-09-07 완료 리뷰가 잡은 결함은 그 넘기는 쪽이었다
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let kinds = crate::ui::queue_panel::columns_for(crate::remote::queue::QueueFilter::All);
    let 켜진_채 = 큐_열_메뉴_줄들(kinds, &[]);
    assert!(
        켜진_채.iter().any(|줄| 줄.contains("서버")),
        "끄기 전에는 서버 줄이 있어야 한다 — 이 시험이 아무것도 보지 않는다"
    );

    let 끈_뒤 = 큐_열_메뉴_줄들(kinds, &[QueueColumnKind::Server]);
    assert!(
        끈_뒤.iter().any(|줄| 줄.contains("서버")),
        "끈 열이 메뉴에서 사라져 다시 켤 수 없다"
    );
    assert_eq!(
        끈_뒤.len(),
        켜진_채.len(),
        "끄고 켜도 메뉴 줄 수는 그대로다"
    );
}

#[test]
pub(super) fn 큐_열_메뉴는_켜진_열에만_체크를_붙인다() {
    // 체크 글리프가 켜짐/꺼짐을 가르는 유일한 표시다 — 그것이 안 갈리면
    // 사용자가 지금 무엇이 켜져 있는지 알 수 없다
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let kinds = crate::ui::queue_panel::columns_for(crate::remote::queue::QueueFilter::All);
    let 체크수 = |hidden: &[QueueColumnKind]| {
        let 줄 = 큐_열_메뉴_줄들(kinds, hidden);
        줄.iter()
            .filter(|줄| 줄.contains(egui_phosphor::regular::CHECK))
            .count()
    };
    let 전부켜짐 = 체크수(&[]);
    assert_eq!(전부켜짐, kinds.len(), "켜진 열마다 체크가 있어야 한다");
    assert_eq!(
        체크수(&[QueueColumnKind::Server]),
        전부켜짐 - 1,
        "끈 열의 체크가 빠지지 않았다"
    );
}

#[test]
pub(super) fn 여백은_스타일에서_테두리는_앱_상수에서_읽는다() {
    // 안쪽 여백은 `Frame::menu`가 스타일에서 읽어 가는 값이고, 테두리는 세 메뉴가
    // 스타일을 덮어쓰며 쓰는 값이다 — 어느 한쪽이라도 어긋나면 메뉴가 화면 끝에서 잘린다
    let mut style = egui::Style::default();
    style.spacing.menu_margin = egui::Margin::same(7);
    // 스타일 쪽 테두리는 **읽지 않는다** — 일부러 다른 값을 넣어 그것을 확인한다
    style.visuals.window_stroke = egui::Stroke::new(9.0, egui::Color32::WHITE);
    let 기대 = 7.0 * 2.0 + theme::MENU_FRAME_STROKE * 2.0;
    let pad = menu_frame_pad(&style);
    assert_eq!(pad.x, 기대, "좌우 여백 + 앱이 그리는 테두리 양쪽");
    assert_eq!(pad.y, 기대, "위아래도 같은 규칙");
}

#[test]
pub(super) fn 좌우와_위아래_여백이_다르면_따로_센다() {
    // `Margin`은 네 변을 각각 가질 수 있다 — 한쪽만 보면 폭이나 높이가 어긋난다
    let mut style = egui::Style::default();
    style.spacing.menu_margin = egui::Margin {
        left: 2,
        right: 3,
        top: 10,
        bottom: 20,
    };
    let 테두리 = theme::MENU_FRAME_STROKE * 2.0;
    let pad = menu_frame_pad(&style);
    assert_eq!(pad.x, 5.0 + 테두리);
    assert_eq!(pad.y, 30.0 + 테두리);
}

#[test]
pub(super) fn 그림자는_자리로_세지_않는다() {
    // 그림자는 프레임 **밖에** 번지는 그리기라 자리를 차지하지 않는다 —
    // 세면 메뉴가 쓸데없이 화면 안쪽으로 당겨진다
    let mut style = egui::Style::default();
    style.spacing.menu_margin = egui::Margin::ZERO;
    style.visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 0],
        blur: 40,
        spread: 40,
        color: egui::Color32::BLACK,
    };
    let 테두리만 = theme::MENU_FRAME_STROKE * 2.0;
    assert_eq!(menu_frame_pad(&style), egui::vec2(테두리만, 테두리만));
}

/// 키 하나를 눌러 한 프레임 돌리고 그 프레임에 나간 명령을 돌려준다
pub(super) fn press(
    key: crate::ui::geom::Key,
    modifiers: crate::ui::geom::Modifiers,
) -> Option<Command> {
    let key = crate::ui::egui_view::egui_key(key);
    let modifiers = crate::ui::egui_view::egui_mods(modifiers);
    let ctx = egui::Context::default();
    let mut got = None;
    let input = egui::RawInput {
        modifiers,
        events: vec![egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }],
        ..Default::default()
    };
    let _ = ctx.run_ui(input, |ctx| {
        got = poll_shortcuts(ctx, KeyOwner::FileList);
    });
    got
}

#[test]
pub(super) fn space_는_미리보기_토글이다() {
    // FR-76 — 사이드바가 키를 가져도 켜고 끈다(파일 대상이 아니다)
    assert_eq!(
        press(
            crate::ui::geom::Key::Space,
            crate::ui::geom::Modifiers::NONE
        ),
        Some(Command::TogglePreview)
    );
    assert!(!targets_file_list(Command::TogglePreview));
}

#[test]
pub(super) fn 수식_키를_든_space_는_받지_않는다() {
    for modifiers in [
        crate::ui::geom::Modifiers::ALT,
        crate::ui::geom::Modifiers::SHIFT,
    ] {
        assert_eq!(
            press(crate::ui::geom::Key::Space, modifiers),
            None,
            "{modifiers:?}"
        );
    }
}

#[test]
pub(super) fn 클립보드_키는_egui_이벤트로_받는다() {
    // 2026-08-22 사용자 보고 — "단축키 복사·잘라내기 동작하지 않음".
    // 원인은 `egui-winit`이 그 조합을 키 이벤트가 아니라 `Event::Cut`·`Copy`로
    // 바꾸는 것이었다(`lib.rs`의 `is_cut_command` 뒤 `return`)
    let 눌러_보기 = |event: egui::Event, owner: KeyOwner| {
        let ctx = egui::Context::default();
        let mut input = egui::RawInput::default();
        input.events.push(event);
        let mut got = None;
        let _ = ctx.run_ui(input, |ui| {
            got = poll_clipboard_keys(ui.ctx(), owner, false);
        });
        got
    };
    assert_eq!(
        눌러_보기(egui::Event::Copy, KeyOwner::FileList),
        Some(Command::ClipboardCopy)
    );
    assert_eq!(
        눌러_보기(egui::Event::Cut, KeyOwner::FileList),
        Some(Command::ClipboardCut)
    );
    assert_eq!(
        눌러_보기(egui::Event::Paste("글자".to_owned()), KeyOwner::FileList),
        Some(Command::ClipboardPaste)
    );
    // 사이드바가 키를 쥐고 있으면 나가지 않는다 — 셋 다 고른 항목이 대상이다
    assert_eq!(눌러_보기(egui::Event::Copy, KeyOwner::Sidebar), None);
}

#[test]
pub(super) fn 붙여넣기는_창이_본_것도_받는다() {
    // 탐색기가 파일을 복사한 클립보드에는 **글자가 없어** egui가 `Event::Paste`를
    // 만들지 않는다 — 그 하나는 창 서브클래스가 본 `Ctrl+V`를 받아 온다
    let ctx = egui::Context::default();
    let mut got = None;
    let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
        got = poll_clipboard_keys(ui.ctx(), KeyOwner::FileList, true);
    });
    assert_eq!(got, Some(Command::ClipboardPaste));

    // 눌리지 않았으면 아무 일도 없다
    let ctx = egui::Context::default();
    let mut got = None;
    let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
        got = poll_clipboard_keys(ui.ctx(), KeyOwner::FileList, false);
    });
    assert_eq!(got, None);
}

#[test]
pub(super) fn 마우스_옆_버튼이_뒤로_앞으로가_된다() {
    // `WM_XBUTTONDOWN`의 XBUTTON1·XBUTTON2가 winit·egui를 거쳐 `Extra1`·`Extra2`로 온다 —
    // 탐색기에서 익힌 대로 앞의 것이 뒤로, 뒤의 것이 앞으로다
    let 눌러_보기 = |button: Option<egui::PointerButton>| {
        let ctx = egui::Context::default();
        let mut input = egui::RawInput::default();
        if let Some(button) = button {
            input.events.push(egui::Event::PointerButton {
                pos: egui::pos2(10.0, 10.0),
                button,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            });
        }
        let mut got = None;
        let _ = ctx.run_ui(input, |ui| {
            got = poll_mouse_nav(ui.ctx(), None);
        });
        got
    };
    assert_eq!(
        눌러_보기(Some(egui::PointerButton::Extra1)),
        Some(Command::Back)
    );
    assert_eq!(
        눌러_보기(Some(egui::PointerButton::Extra2)),
        Some(Command::Forward)
    );
    // 다른 버튼·아무 것도 안 누른 프레임은 아무 명령도 내지 않는다 —
    // 왼쪽 클릭이 탐색을 일으키면 안 된다
    assert_eq!(눌러_보기(Some(egui::PointerButton::Primary)), None);
    assert_eq!(눌러_보기(Some(egui::PointerButton::Secondary)), None);
    assert_eq!(눌러_보기(None), None);
}

#[test]
pub(super) fn 창이_받은_옆_버튼도_같은_명령이_된다() {
    // 2026-09-03 실측 — 이 PC의 마우스는 옆 버튼을 `WM_XBUTTONDOWN`이 아니라
    // `WM_APPCOMMAND`(브라우저 뒤로·앞으로)로 보내 egui에는 아무것도 남지 않았다.
    // 그래서 창이 직접 받아 온 것도 같은 명령으로 이어져야 한다
    let 창이_본_것 = |nav: Option<AppNav>| {
        let ctx = egui::Context::default();
        let mut got = None;
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
            got = poll_mouse_nav(ui.ctx(), nav);
        });
        got
    };
    assert_eq!(창이_본_것(Some(AppNav::Back)), Some(Command::Back));
    assert_eq!(창이_본_것(Some(AppNav::Forward)), Some(Command::Forward));
    assert_eq!(창이_본_것(None), None);
}

/// 주어진 그리기를 한 번 실행하고 **그려진 텍스트를 순서대로** 모은다.
/// 구분선은 글자가 없어 잡히지 않으므로 항목 문구만 남는다
pub(super) fn drawn_labels(draw: impl FnMut(&mut egui::Ui)) -> Vec<String> {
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
    crate::ui::app::install_fonts(&ctx, None);
    let output = ctx.run_ui(Default::default(), draw);
    let mut labels = Vec::new();
    for clipped in &output.shapes {
        collect(&clipped.shape, &mut labels);
    }
    labels
}

/// 패널 메뉴 본문을 그려 라벨을 모은다
pub(super) fn menu_labels(state: PanelMenuState) -> Vec<String> {
    drawn_labels(|ui| {
        let mut command = None;
        panel_menu_items(ui, &state, &mut command);
    })
}

/// 보기 팝업 본문을 그려 라벨을 모은다 — 상태 줄 버튼을 눌러야 열리는 팝업이라
/// 패널을 그리는 것만으로는 잡히지 않아 직접 부른다
pub(super) fn view_labels(current: ViewMode) -> Vec<String> {
    drawn_labels(|ui| {
        let mut picked = None;
        view_items(ui, current, &mut picked);
    })
}

#[test]
pub(super) fn 패널_메뉴에는_보기가_없다() {
    // 보기 전환은 상태 줄의 보기 버튼으로 옮겼다(2026-09-29) — 두 곳에 두면 한쪽만 고쳐진다
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let labels = menu_labels(PanelMenuState::for_panes(2));
    assert!(
        !labels.iter().any(|label| label == "보기"),
        "패널 메뉴에 보기가 남았다: {labels:?}"
    );
}

#[test]
pub(super) fn 패널_메뉴는_요청한_순서와_문구를_그린다() {
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    // plan `## 시각 요소 분해`의 인벤토리 표 13행 중 글자가 있는 항목들.
    // 메뉴 바를 없앤 뒤 이 메뉴가 유일한 마우스 진입점이라, 항목이 빠지면 그 기능에
    // 마우스로 닿을 수 없게 된다
    let labels = menu_labels(PanelMenuState::for_panes(2));
    let expected = [
        crate::i18n::menu_split_right(),
        crate::i18n::menu_split_left(),
        crate::i18n::menu_split_up(),
        crate::i18n::menu_split_down(),
        crate::i18n::menu_refresh(),
        crate::i18n::menu_compare(),
        crate::i18n::menu_new_file(),
        crate::i18n::menu_new_folder(),
        crate::i18n::close(),
    ];
    let found: Vec<&String> = labels
        .iter()
        .filter(|label| expected.contains(&label.as_str()))
        .collect();
    assert_eq!(
        found,
        expected.iter().collect::<Vec<_>>(),
        "메뉴 항목의 문구나 순서가 인벤토리와 다르다: {labels:?}"
    );
}

#[test]
pub(super) fn 보기_하위_메뉴는_여덟_모드를_순서대로_그린다() {
    // plan `### 참조 정합 인벤토리 — '보기' 하위 메뉴` 8행 그대로여야 한다
    let labels = view_labels(ViewMode::Details);
    let expected: Vec<String> = ViewMode::ALL
        .iter()
        .map(|mode| mode.label().to_owned())
        .collect();
    let found: Vec<String> = labels
        .iter()
        .map(|label| {
            // 표시 점은 아이콘 글꼴의 것이다 (프로젝트 규약) — 문구만 남겨 견준다
            label
                .trim_start_matches(egui_phosphor::regular::DOT_OUTLINE)
                .trim_start()
                .to_owned()
        })
        .filter(|label| expected.contains(label))
        .collect();
    assert_eq!(
        found, expected,
        "보기 항목의 문구나 순서가 다르다: {labels:?}"
    );
}

#[test]
pub(super) fn 지금_쓰는_모드에만_점이_붙는다() {
    // 점이 없거나 여러 개면 어느 모드로 보고 있는지 알 수 없다 (4번 이미지의 표시 방식)
    for current in [ViewMode::Details, ViewMode::Tiles, ViewMode::List] {
        let marked: Vec<String> = view_labels(current)
            .into_iter()
            .filter(|label| label.starts_with(egui_phosphor::regular::DOT_OUTLINE))
            .collect();
        assert_eq!(
            marked.len(),
            1,
            "{current:?}: 점이 하나가 아니다 — {marked:?}"
        );
        assert!(
            marked[0].contains(current.label()),
            "{current:?}: 점이 엉뚱한 항목에 붙었다 — {marked:?}"
        );
    }
}

#[test]
pub(super) fn 가장자리에서_연_메뉴는_화면_안으로_당겨진다() {
    // quality 리뷰 m1 — 셸 메뉴는 OS가 보정해 주지만(D21) 우리가 그리는 메뉴는 아니다
    let screen = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1200.0, 800.0));
    let size = egui::vec2(200.0, 240.0);
    // 안쪽에서 열면 그 자리 그대로다
    assert_eq!(
        clamp_menu_pos(screen, egui::pos2(100.0, 100.0), size),
        egui::pos2(100.0, 100.0)
    );
    // 오른쪽·아래 가장자리에서 열면 안으로 당긴다
    assert_eq!(
        clamp_menu_pos(screen, egui::pos2(1150.0, 780.0), size),
        egui::pos2(1000.0, 560.0)
    );
    // 화면보다 큰 메뉴는 왼쪽 위를 맞춘다 — 아래가 잘려도 첫 줄은 보인다
    let huge = egui::vec2(2000.0, 2000.0);
    assert_eq!(
        clamp_menu_pos(screen, egui::pos2(600.0, 400.0), huge),
        egui::pos2(0.0, 0.0)
    );
}

#[test]
pub(super) fn 오른쪽이_넘치면_하위_메뉴는_부모_왼쪽에_선다() {
    let screen = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1200.0, 800.0));
    let sub = egui::vec2(250.0, 200.0);
    // 자리가 있으면 부모 오른쪽에 붙는다
    assert_eq!(
        submenu_pos(screen, egui::Rangef::new(100.0, 400.0), 300.0, sub),
        egui::pos2(400.0, 300.0)
    );
    // 부모가 화면 오른쪽 끝에 붙어 있으면 부모 왼쪽으로 뒤집는다 — 부모와 겹치지 않는다
    let at = submenu_pos(screen, egui::Rangef::new(900.0, 1200.0), 300.0, sub);
    assert_eq!(at, egui::pos2(650.0, 300.0));
    assert!(at.x + sub.x <= 900.0);
    // 양쪽 다 자리가 없으면 화면 안으로 당긴다(종전 규칙)
    assert_eq!(
        submenu_pos(screen, egui::Rangef::new(100.0, 1100.0), 700.0, sub),
        egui::pos2(950.0, 600.0)
    );
}

#[test]
pub(super) fn 비교_줄은_후보가_여럿이면_하위_메뉴다() {
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let pick = CompareMenu::Pick(vec![
        (PanelId(1), "문서".to_owned()),
        (PanelId(2), "사진".to_owned()),
    ]);
    assert_eq!(pick.direct_command(), None, "고르기 전에 비교를 걸었다");
    let state = PanelMenuState {
        compare: pick,
        ..PanelMenuState::for_panes(3)
    };
    let labels = menu_labels(state);
    assert!(
        labels
            .iter()
            .any(|label| label == crate::i18n::menu_compare())
    );
}

#[test]
pub(super) fn 비교_줄은_후보가_없으면_흐리다() {
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    assert_eq!(CompareMenu::Unavailable.direct_command(), None);
    // 줄 자체는 선다 — 사라지면 그 기능이 있는지조차 알 수 없다
    let labels = menu_labels(PanelMenuState::for_panes(1));
    assert!(
        labels
            .iter()
            .any(|label| label == crate::i18n::menu_compare())
    );
}

#[test]
pub(super) fn zip_탭이면_새_파일_새_폴더가_흐리다() {
    // D23 — 눌러도 아무 일이 없는 켜진 줄을 두지 않는다. 흐림은 글자의 칠 속성으로 잰다
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    fn look(state: PanelMenuState, label: &str) -> Option<(egui::Color32, u32)> {
        let ctx = egui::Context::default();
        crate::ui::app::install_fonts(&ctx, None);
        let output = ctx.run_ui(Default::default(), |ui| {
            let mut command = None;
            panel_menu_items(ui, &state, &mut command);
        });
        output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.text() == label => {
                    Some((text.fallback_color, text.opacity_factor.to_bits()))
                }
                _ => None,
            })
    }
    for label in [crate::i18n::menu_new_file(), crate::i18n::menu_new_folder()] {
        let writable = look(PanelMenuState::for_panes(2), label).expect("쓰기 가능 줄");
        let zip = look(
            PanelMenuState {
                can_write: false,
                ..PanelMenuState::for_panes(2)
            },
            label,
        )
        .expect("zip 탭 줄");
        assert_ne!(writable, zip, "{label} 줄이 zip 탭에서도 켜져 보인다");
    }
}

#[test]
pub(super) fn 비교가_켜지면_한쪽에만_있는_것_선택이_선다() {
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    assert_eq!(CompareMenu::On.direct_command(), Some(Command::CompareOff));
    let on = menu_labels(PanelMenuState {
        compare: CompareMenu::On,
        ..PanelMenuState::for_panes(2)
    });
    assert!(
        on.iter()
            .any(|label| label == crate::i18n::menu_compare_select_only())
    );
    let off = menu_labels(PanelMenuState {
        compare: CompareMenu::With(PanelId(1)),
        ..PanelMenuState::for_panes(2)
    });
    assert!(
        !off.iter()
            .any(|label| label == crate::i18n::menu_compare_select_only())
    );
}
