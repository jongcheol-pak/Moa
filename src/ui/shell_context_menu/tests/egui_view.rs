use super::*;
use eframe::egui;

/// 줄 하나를 두 프레임 그리고 둘째 프레임의 고른 값을 돌려준다 — **y는 버린다**.
///
/// 그 값을 보는 시험은 [`펼침은_그_줄의_높이를_함께_알린다`]가 따로 맡는다.
///
/// **두 프레임이 필요하다** — egui는 직전 프레임에 등록된 사각형으로 hit-test하므로
/// 포인터를 옮긴 그 프레임에는 아직 얹힘이 잡히지 않는다(`widgets`의 같은 시험 참조)
pub(super) fn 얹은_채_그린다(row: &ShellMenuRow) -> Option<ShellMenuPick> {
    얹은_채_그린다_상세(row).map(|(pick, _)| pick)
}

/// 위와 같되 **고른 값과 그 줄의 y를 함께** 돌려준다
pub(super) fn 얹은_채_그린다_상세(row: &ShellMenuRow) -> Option<(ShellMenuPick, f32)> {
    let ctx = egui::Context::default();
    let icons = MenuIcons::for_test();

    let mut 자리 = egui::Pos2::ZERO;
    let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
        자리 = ui.cursor().min;
        draw_row(ui, row, &icons);
    });

    let 가운데 = 자리 + egui::vec2(20.0, theme::MENU_ITEM_HEIGHT / 2.0);
    let mut input = egui::RawInput::default();
    input.events.push(egui::Event::PointerMoved(가운데));
    let mut 고른것 = None;
    let _ = ctx.run_ui(input, |ui| {
        고른것 = draw_row(ui, row, &icons);
    });
    고른것
}

#[test]
pub(super) fn 펼침은_그_줄의_높이를_함께_알린다() {
    // `draw_row`가 pick만 돌려주면 하위 팝업을 어디에 띄울지 그리는 쪽이 알 수 없다.
    // 두 줄을 서로 다른 자리에 그려 **각자 자기 y를 올리는지** 본다
    let ctx = egui::Context::default();
    let icons = MenuIcons::for_test();
    let mut 위 = None;
    let mut 아래 = None;
    let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
        위 = draw_row(
            ui,
            &ShellMenuRow::Virtual {
                kind: VirtualSubmenu::Extensions,
                enabled: true,
            },
            &icons,
        );
        아래 = draw_row(
            ui,
            &ShellMenuRow::Virtual {
                kind: VirtualSubmenu::Compress,
                enabled: true,
            },
            &icons,
        );
    });
    // 첫 프레임에는 얹힘이 잡히지 않아 pick이 없다 — 그 사실 자체를 확인해 둔다
    assert!(위.is_none() && 아래.is_none());

    // 둘째 프레임에 아래 줄로 포인터를 옮기면 **그 줄의 y**가 함께 온다
    let mut 자리 = egui::Pos2::ZERO;
    let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
        자리 = ui.cursor().min;
        draw_row(
            ui,
            &ShellMenuRow::Virtual {
                kind: VirtualSubmenu::Extensions,
                enabled: true,
            },
            &icons,
        );
        draw_row(
            ui,
            &ShellMenuRow::Virtual {
                kind: VirtualSubmenu::Compress,
                enabled: true,
            },
            &icons,
        );
    });
    let 아래_가운데 = 자리 + egui::vec2(20.0, theme::MENU_ITEM_HEIGHT * 1.5);
    let mut input = egui::RawInput::default();
    input.events.push(egui::Event::PointerMoved(아래_가운데));
    let mut 고른것 = None;
    let _ = ctx.run_ui(input, |ui| {
        draw_row(
            ui,
            &ShellMenuRow::Virtual {
                kind: VirtualSubmenu::Extensions,
                enabled: true,
            },
            &icons,
        );
        고른것 = draw_row(
            ui,
            &ShellMenuRow::Virtual {
                kind: VirtualSubmenu::Compress,
                enabled: true,
            },
            &icons,
        );
    });
    let (pick, top) = 고른것.expect("아래 줄에 마우스가 얹혔다");
    assert_eq!(pick, ShellMenuPick::ExpandVirtual(VirtualSubmenu::Compress));
    assert!(
        top >= 자리.y + theme::MENU_ITEM_HEIGHT,
        "둘째 줄의 y여야 한다 (자리 {}, 받은 값 {top})",
        자리.y
    );
}

#[test]
pub(super) fn 그리는_자리가_펼침을_실제로_내보낸다() {
    // **`pick_for` 시험만으로는 배선이 확인되지 않는다** — `draw_row`가 `expand` 자리에
    // `None`을 넘기면 하위 메뉴 줄에 마우스를 올렸을 때 펼침 대신 **접기**가 나가는데,
    // 순수 시험은 그 잘못을 그대로 통과시킨다. 그래서 그리는 자리를 직접 지난다
    assert_eq!(
        얹은_채_그린다(&ShellMenuRow::Virtual {
            kind: VirtualSubmenu::Extensions,
            enabled: true
        }),
        Some(ShellMenuPick::ExpandVirtual(VirtualSubmenu::Extensions)),
        "`앱 확장`에 마우스를 올렸는데 펼침이 나오지 않았다"
    );

    let mut item = 줄("보내기");
    item.submenu = Some(crate::fs::shell_menu::SubmenuHandle::for_test(7, 3));
    let 펼침 = 얹은_채_그린다(&ShellMenuRow::Shell {
        item,
        origin: 0,
        glyph: None,
    });
    assert!(
        matches!(펼침, Some(ShellMenuPick::Expand(_))),
        "하위 메뉴가 있는 셸 줄에 마우스를 올렸는데 펼침이 아니라 {펼침:?}가 나왔다"
    );
}

#[test]
pub(super) fn 불러오는_중_줄은_얹혀도_아무것도_고르지_않는다() {
    // 뼈대 메뉴의 자리 표시 — 얹힘으로 펼쳐 둔 하위 메뉴를 접지도, 실행을 내지도 않는다
    assert_eq!(얹은_채_그린다(&ShellMenuRow::Loading), None);
}

#[test]
pub(super) fn 불러오는_중_하위_줄은_눌러도_실행하지_않는다() {
    fn press(pos: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }
    let ctx = egui::Context::default();
    let icons = MenuIcons::for_test();
    let items = [loading_submenu_item()];
    let 자리 = std::cell::Cell::new(egui::Pos2::ZERO);
    let frame = |time: f64, events: Vec<egui::Event>| {
        let input = egui::RawInput {
            time: Some(time),
            events,
            ..Default::default()
        };
        let mut 고른것 = None;
        let _ = ctx.run_ui(input, |ui| {
            자리.set(ui.cursor().min);
            고른것 = show_submenu(ui, false, &items, &icons);
        });
        고른것
    };
    assert_eq!(frame(0.0, Vec::new()), None);
    let 가운데 = 자리.get() + egui::vec2(20.0, theme::MENU_ITEM_HEIGHT / 2.0);
    assert_eq!(frame(0.05, vec![press(가운데, true)]), None);
    assert_eq!(
        frame(0.10, vec![press(가운데, false)]),
        None,
        "자리 표시 줄이 셸 명령(id 0)을 냈다"
    );
}

#[test]
pub(super) fn 불러오는_중_하위_줄은_한_줄_높이로_센다() {
    // 폭은 글자를 재므로 글꼴이 선 프레임 안에서 부른다
    let ctx = egui::Context::default();
    let mut 크기 = None;
    let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
        크기 = Some((
            submenu_size_at(ui.ctx(), false, &[loading_submenu_item()]),
            submenu_size_at(ui.ctx(), false, &[줄("열기")]),
        ));
    });
    let (로딩, 한줄) = 크기.expect("한 프레임을 그렸다");
    assert_eq!(로딩, 한줄);
}

#[test]
pub(super) fn 흐린_줄은_얹혀도_펼치지_않는다() {
    // 누를 수 없는 줄이 마우스만 스쳐 열리면 그 하위 팝업의 줄들은 각자 활성이라
    // 실행까지 이어진다 — 얹힘은 비활성 줄에서도 참이므로 그리는 자리가 걸러야 한다
    let mut item = 줄("보내기");
    item.enabled = false;
    item.submenu = Some(crate::fs::shell_menu::SubmenuHandle::for_test(7, 3));
    assert_eq!(
        얹은_채_그린다(&ShellMenuRow::Shell {
            item,
            origin: 0,
            glyph: None,
        }),
        Some(ShellMenuPick::CollapseSubmenu),
        "흐린 줄이 펼침을 냈다 — 하위 메뉴가 열려 그 안의 항목이 실행될 수 있다"
    );
}

#[test]
pub(super) fn 셸이_준_그림이_앱_글리프보다_앞선다() {
    // **셸 비트맵이 그 항목의 진짜 아이콘이다**(D1) — 앱 글리프로 덮으면 탐색기와
    // 오히려 멀어진다. 그림이 없을 때만 글리프가 그 자리를 채운다
    let ctx = egui::Context::default();
    let items = vec![
        ShellMenuItem {
            icon: Some((1, 1, vec![10, 10, 10, 255])),
            ..줄("그림 있는 줄")
        },
        줄("그림 없는 줄"),
    ];
    let icons = MenuIcons::build(&ctx, &items);
    let 글리프 = Some(crate::ui::icon::Icon::FolderOpen);

    assert!(
        matches!(icons.row(0, 글리프), MenuRowIcon::Texture(_)),
        "셸이 준 그림이 있는데 앱 글리프가 이겼다"
    );
    assert!(
        matches!(icons.row(1, 글리프), MenuRowIcon::Glyph(_)),
        "그림이 없으면 글리프가 그 자리를 채워야 한다"
    );
    assert!(
        matches!(icons.row(1, None), MenuRowIcon::Blank),
        "둘 다 없으면 열만 남긴다"
    );
}

#[test]
pub(super) fn 확장_아이콘은_원래_자리로_찾는다() {
    // `앱 확장` 하위 메뉴의 줄은 부모 목록에서 골라낸 것이라 자리가 0부터 다시
    // 매겨진다 — 부분집합 캐시를 만들지 않으면 모든 줄에 엉뚱한 그림이 붙는다
    let ctx = egui::Context::default();
    let 그림 = |값: u8| Some((1, 1, vec![값, 값, 값, 255]));
    let items = vec![
        ShellMenuItem {
            icon: 그림(10),
            ..줄("첫째")
        },
        ShellMenuItem {
            icon: 그림(20),
            ..줄("둘째")
        },
        ShellMenuItem {
            icon: 그림(30),
            ..줄("셋째")
        },
    ];
    let icons = MenuIcons::build(&ctx, &items);
    // 셋째·첫째만 확장으로 밀렸다고 하면, 부분집합의 0·1번이 그 둘이어야 한다
    let 부분 = icons.subset(&[2, 0]);
    assert_eq!(부분.textures.len(), 2);
    assert!(부분.textures[0].is_some() && 부분.textures[1].is_some());
    // 원래 캐시는 그대로다 — 복제이지 이동이 아니다
    assert_eq!(icons.textures.len(), 3);
}

#[test]
pub(super) fn 아이콘_줄_이름이_칸_안에_들어간다() {
    // 2026-08-22 사용자 보고 두 번 — 260px에서도 340px에서도 `이름 바꾸기`가 잘렸다.
    // 어림값을 고치는 대신 **실제 글자 폭을 재서** 폭을 정한다
    let ctx = egui::Context::default();
    let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
        let 폭 = menu_width(ui.ctx());
        let 칸 = 폭 / MenuAction::ALL.len() as f32;
        for action in MenuAction::ALL {
            let 글자 = ui
                .painter()
                .layout_no_wrap(
                    action.tooltip().to_owned(),
                    egui::FontId::proportional(ACTION_LABEL_PX),
                    theme::TEXT,
                )
                .size()
                .x;
            assert!(
                글자 + ACTION_LABEL_PAD_X * 2.0 <= 칸,
                "{:?}: 글자 {글자}px + 여백이 칸 {칸}px를 넘는다",
                action
            );
        }
        // 이름이 짧아도 메뉴가 옹색해지지 않는다
        assert!(폭 >= MENU_MIN_WIDTH);
    });
}
