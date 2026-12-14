use super::*;
use eframe::egui;

/// 패널 메뉴를 그리고 고른 항목을 돌려준다 (FR-26).
///
/// 항목 순서·구분선 위치는 plan `## 시각 요소 분해`의 인벤토리 표 13행 그대로다.
/// 진입점이 이 메뉴 하나뿐이므로, 여기서 빠진 기능은 마우스로 닿을 수 없게 된다
pub fn panel_menu_items(ui: &mut egui::Ui, state: &PanelMenuState, out: &mut Option<Command>) {
    // 보기 모드는 여기 두지 않는다 — 상태 줄의 보기 버튼이 진입점이다(2026-09-29 사용자 요청)
    split_items(ui, out);
    ui.separator();
    item(
        ui,
        crate::i18n::menu_refresh(),
        "F5",
        true,
        Command::Refresh,
        out,
    );
    compare_items(ui, &state.compare, out);
    ui.separator();
    item(
        ui,
        crate::i18n::menu_new_file(),
        "",
        state.can_write,
        Command::NewFile,
        out,
    );
    item(
        ui,
        crate::i18n::menu_new_folder(),
        "",
        state.can_write,
        Command::NewFolder,
        out,
    );
    ui.separator();
    item(
        ui,
        crate::i18n::close(),
        "Ctrl+Shift+W",
        state.can_close_panel,
        Command::ClosePanel,
        out,
    );
}

/// `비교` 줄과, 켜져 있으면 `한쪽에만 있는 것 선택` 줄 (FR-79)
pub(super) fn compare_items(ui: &mut egui::Ui, compare: &CompareMenu, out: &mut Option<Command>) {
    let label = crate::i18n::menu_compare();
    match compare {
        CompareMenu::Pick(candidates) => {
            // 하위 메뉴는 부모 스타일을 잇지 않는 별도 `Area`라 여기서 다시 세운다
            ui.menu_button(label, |ui| {
                theme::menu_style(ui);
                for (panel, name) in candidates {
                    item(ui, name, "", true, Command::CompareWith(*panel), out);
                }
            });
        }
        _ => {
            let on = *compare == CompareMenu::On;
            let button = egui::Button::new(label).selected(on);
            let response = ui.add_enabled(compare.direct_command().is_some(), button);
            if response.clicked() {
                *out = compare.direct_command();
                ui.close();
            }
        }
    }
    if *compare == CompareMenu::On {
        item(
            ui,
            crate::i18n::menu_compare_select_only(),
            "",
            true,
            Command::SelectCompareOnly,
            out,
        );
    }
}

/// 열 메뉴 — 목록 머리글 우클릭으로 열린다 (인벤토리 #22~28).
///
/// 앞 넷은 **체크된 채 비활성**이다: 눌러도 아무 일이 없고 글자가 흐리다(원본의 `cursor:default`).
/// 지우는 대신 남겨 두는 이유는 원본이 그렇기 때문이며, 어떤 열이 있는지 한눈에 보인다.
///
/// 뒤집을 열을 값으로 돌려주고 상태는 호출부가 바꾼다 — 이 모듈은 상태를 갖지 않는다
pub fn column_menu_items(ui: &mut egui::Ui, flags: ColumnFlags, out: &mut Option<ColumnKind>) {
    // 스타일은 여기서 세우지 않는다 — 팝업을 여는 쪽(`list_details`)이 `theme::menu_style`을
    // 부른다는 한 가지 규칙을 따른다. 두 곳에서 세우면 어느 값이 실제로 먹는지 흐려진다
    ui.set_width(COLUMN_MENU_WIDTH);
    ui.label(
        egui::RichText::new(crate::i18n::menu_columns())
            .size(COLUMN_MENU_CAPTION_PX)
            .color(theme::TEXT_MUTED),
    );
    for kind in MENU_COLUMNS {
        // 행 높이는 적지 않는다 — `menu_style`이 세운 공통 값(`theme::MENU_ITEM_HEIGHT`)을 따른다
        let button = egui::Button::new(column_menu_label(ui, kind, flags.shows(kind)));
        // 고정 열도 그리기는 한다 — 클릭만 무시한다(원본과 같은 동작).
        // 커서도 손가락이 아니라 기본 화살표로 둔다(원본의 `cursor:default`) —
        // 누를 수 있는 것처럼 보이면 눌러 보고 아무 일이 없어 고장으로 읽힌다
        let response = ui.add(button);
        if kind.is_fixed() {
            response.on_hover_cursor(egui::CursorIcon::Default);
            continue;
        }
        if response.clicked() {
            *out = Some(kind);
            ui.close();
        }
    }
}

/// 큐 표의 열 메뉴 (FR-36) — 그 탭에 있는 열만 보이고 고정 열은 눌러도 바뀌지 않는다.
///
/// **위 `column_menu_items`와 합치지 않는 이유**: 그쪽은 `ColumnFlags`(권한·소유자 두 bool)를
/// 받는 파일 목록 전용 형태이고, 큐는 종류가 아홉이며 **탭마다 후보가 다르다**. 재료가 달라
/// 합치면 분기 인자만 늘고, 반복은 아직 2회째라 공통화 문턱(3회)에도 미달한다 (plan D6)
pub fn queue_column_menu_items(
    ui: &mut egui::Ui,
    kinds: &[QueueColumnKind],
    hidden: &[QueueColumnKind],
    out: &mut Option<QueueColumnKind>,
) {
    ui.set_width(COLUMN_MENU_WIDTH);
    ui.label(
        egui::RichText::new(crate::i18n::menu_columns())
            .size(COLUMN_MENU_CAPTION_PX)
            .color(theme::TEXT_MUTED),
    );
    for &kind in kinds {
        let shown = !hidden.contains(&kind);
        let response = ui.add(egui::Button::new(queue_column_menu_label(ui, kind, shown)));
        // 고정 열도 그리기는 한다 — 클릭만 무시한다(파일 목록 열 메뉴와 같은 규칙)
        if kind.is_fixed() {
            response.on_hover_cursor(egui::CursorIcon::Default);
            continue;
        }
        if response.clicked() {
            *out = Some(kind);
            ui.close();
        }
    }
}

/// 큐 열 메뉴 한 줄의 글자 — 위 `column_menu_label`과 같은 모양이되 종류가 다르다
pub(super) fn queue_column_menu_label(
    ui: &egui::Ui,
    kind: QueueColumnKind,
    checked: bool,
) -> egui::text::LayoutJob {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let mut job = egui::text::LayoutJob::default();
    job.append(
        if checked {
            egui_phosphor::regular::CHECK
        } else {
            " "
        },
        0.0,
        egui::TextFormat {
            font_id: font.clone(),
            color: theme::OK_TEXT,
            ..Default::default()
        },
    );
    job.append(
        kind.header(),
        COLUMN_CHECK_WIDTH,
        egui::TextFormat {
            font_id: font,
            color: if kind.is_fixed() {
                theme::TEXT_DIM
            } else {
                theme::TEXT
            },
            ..Default::default()
        },
    );
    job
}

/// 열 메뉴 한 줄의 글자 — 체크 글리프만 초록이고 라벨은 켤 수 있는지에 따라 색이 다르다
pub(super) fn column_menu_label(
    ui: &egui::Ui,
    kind: ColumnKind,
    checked: bool,
) -> egui::text::LayoutJob {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let mut job = egui::text::LayoutJob::default();
    job.append(
        if checked {
            egui_phosphor::regular::CHECK
        } else {
            " "
        },
        0.0,
        egui::TextFormat {
            font_id: font.clone(),
            color: theme::OK_TEXT,
            ..Default::default()
        },
    );
    job.append(
        kind.label(),
        COLUMN_CHECK_WIDTH,
        egui::TextFormat {
            font_id: font,
            // 끌 수 없는 열은 흐리게 — 눌러도 바뀌지 않는다는 것을 색으로 알린다
            color: if kind.is_fixed() {
                theme::TEXT_DIM
            } else {
                theme::TEXT
            },
            ..Default::default()
        },
    );
    job
}

/// 보기 모드 8종 (FR-23) — 상태 줄 보기 버튼의 팝업 본문이다. 지금 쓰는 모드 왼쪽에 점을 찍는다.
///
/// 문구·순서는 plan `### 참조 정합 인벤토리 — '보기' 하위 메뉴` 8행 그대로다.
/// 모드를 나타내는 아이콘은 넣지 않는다 — phosphor에 대응 글리프가 없어 두부가 될 위험이
/// 있고(사이드바 `◧` 사례), 점만으로도 지금 모드가 드러난다.
///
/// 스타일은 여기서 세우지 않는다 — 팝업을 여는 쪽(`ui::panel`)이 `theme::menu_style`을 부른다
/// (`column_menu_items`와 같은 규칙). 고른 모드를 돌려주고 적용은 패널이 한다
pub(crate) fn view_items(ui: &mut egui::Ui, current: ViewMode, out: &mut Option<ViewMode>) {
    for mode in ViewMode::ALL {
        let mark = if mode == current {
            egui_phosphor::regular::DOT_OUTLINE
        } else {
            " "
        };
        let button = egui::Button::new(format!("{mark} {}", mode.label()));
        if ui.add(button).clicked() {
            *out = Some(mode);
            ui.close();
        }
    }
}

/// 네 방향 분할 항목 (FR-1) — 패널 메뉴 안에 놓인다
pub(super) fn split_items(ui: &mut egui::Ui, out: &mut Option<Command>) {
    for (label, shortcut, to) in [
        (
            crate::i18n::menu_split_right(),
            "Ctrl+Alt+→",
            SplitTo::Right,
        ),
        (crate::i18n::menu_split_left(), "Ctrl+Alt+←", SplitTo::Left),
        (crate::i18n::menu_split_up(), "Ctrl+Alt+↑", SplitTo::Up),
        (crate::i18n::menu_split_down(), "Ctrl+Alt+↓", SplitTo::Down),
    ] {
        item(ui, label, shortcut, true, Command::Split(to), out);
    }
}

/// 메뉴 항목 하나 — 오른쪽에 단축키를 함께 보인다(`shortcut`이 비면 표기하지 않는다)
pub(super) fn item(
    ui: &mut egui::Ui,
    label: &str,
    shortcut: &str,
    enabled: bool,
    command: Command,
    out: &mut Option<Command>,
) {
    let button = egui::Button::new(label).right_text(shortcut);
    if ui.add_enabled(enabled, button).clicked() {
        *out = Some(command);
        ui.close();
    }
}

/// 이번 프레임에 눌린 단축키를 명령으로 바꾼다.
///
/// 무수식 키(`F2`·`Delete`·`F5`)도 여기서 받는다 — 이름 편집 중에는 아래 `egui_wants_keyboard_input`이
/// 먼저 걸러 텍스트 입력을 가로채지 않는다.
///
/// **어느 영역이 키를 갖는지는 `owner`가 정한다** (FR-12). 사이드바가 키를 **전역으로** 보던
/// 종전 구조에서는 파일 목록에서 누른 `F2`까지 워크스페이스 이름 편집을 열었다
/// (`docs/plans/deferred.md` 2026-07-28). 이제 마지막으로 누른 영역이 키를 가지며,
/// 파일 목록을 대상으로 하는 명령은 그쪽이 키를 쥔 때만 나간다
pub fn poll_shortcuts(ctx: &egui::Context, owner: KeyOwner) -> Option<Command> {
    // 포커스를 가진 위젯이 있으면 단축키를 보지 않는다 — 주소창·이름 편집이 키를 먼저 가져간다.
    // 이 검사는 텍스트 입력뿐 아니라 포커스를 받은 위젯 전부를 덮는다(가로채기를 막는 쪽으로 넉넉하게)
    if ctx.egui_wants_keyboard_input() {
        return None;
    }
    ctx.input_mut(|input| {
        shortcut_table()
            .into_iter()
            .find_map(|(modifiers, key, command)| {
                // 파일 목록이 키를 갖지 않으면 그 대상 명령은 **소비하지도 않는다** —
                // 소비해 버리면 그 키를 기다리던 다른 곳(사이드바)이 받지 못한다
                if targets_file_list(command) && owner != KeyOwner::FileList {
                    return None;
                }
                // `Space` 는 수식 키가 하나도 없을 때만이다 — egui 는 여분 Shift·Alt 를 무시하고
                // 맞춰 `Alt+Space`(창 시스템 메뉴)까지 미리보기 토글로 읽는다 (FR-76)
                if key == crate::ui::geom::Key::Space && !input.modifiers.is_none() {
                    return None;
                }
                let shortcut = egui::KeyboardShortcut::new(
                    crate::ui::egui_view::egui_mods(modifiers),
                    crate::ui::egui_view::egui_key(key),
                );
                input.consume_shortcut(&shortcut).then_some(command)
            })
    })
}

/// 클립보드 키(`Ctrl+C`·`Ctrl+X`·`Ctrl+V`)를 명령으로 바꾼다 (FR-12).
///
/// **왜 `shortcut_table`이 아닌가**: `egui-winit`이 이 세 조합을 가로채 `Event::Cut`·
/// `Event::Copy`·`Event::Paste`로 바꾸고 **키 이벤트를 만들지 않는다**(`lib.rs`의
/// `is_cut_command`·`is_copy_command`·`is_paste_command` 뒤의 `return`). 그래서 표에 적어
/// 두어도 영영 발동하지 않는다 — 2026-08-22 사용자 보고("단축키 복사·잘라내기 동작하지 않음").
///
/// **붙여넣기만 창에서 직접 받는다**(`paste_pressed`): egui는 `Event::Paste`를 **글자가
/// 담겨 있을 때만** 만드는데, 탐색기가 파일을 복사한 클립보드에는 글자가 없어 아무 이벤트도
/// 오지 않는다. 그 하나는 창 서브클래스가 `WM_KEYDOWN`으로 본 값을 받아 온다
/// (`ui::shell_host::take_paste_pressed`).
///
/// 키 소유 판정은 `poll_shortcuts`와 같다 — 셋 다 고른 항목이 대상이라 파일 목록이 키를
/// 쥔 때만 나간다
pub fn poll_clipboard_keys(
    ctx: &egui::Context,
    owner: KeyOwner,
    paste_pressed: bool,
) -> Option<Command> {
    if owner != KeyOwner::FileList || ctx.egui_wants_keyboard_input() {
        return None;
    }
    let 이벤트 = ctx.input(|input| {
        input.events.iter().find_map(|event| match event {
            egui::Event::Cut => Some(Command::ClipboardCut),
            egui::Event::Copy => Some(Command::ClipboardCopy),
            egui::Event::Paste(_) => Some(Command::ClipboardPaste),
            _ => None,
        })
    });
    이벤트.or(paste_pressed.then_some(Command::ClipboardPaste))
}

/// 마우스 옆의 뒤로·앞으로 버튼을 명령으로 바꾼다.
///
/// **왜 `shortcut_table`이 아닌가**: 그 표는 키 조합만 담는다. 이 둘은 키가 아니라 포인터
/// 입력이며, `WM_XBUTTONDOWN`의 XBUTTON1·XBUTTON2가 winit의 `MouseButton::Back`·`Forward`를
/// 거쳐 `PointerButton::Extra1`·`Extra2`로 들어온다 — `consume_shortcut` 경로에 실리지 않는다.
///
/// **길이 둘이다**: 옆 버튼을 `WM_XBUTTONDOWN`으로 보내는 마우스는 egui까지 포인터 입력으로
/// 오지만, **`WM_APPCOMMAND`(브라우저 뒤로·앞으로)로 보내는 마우스**는 egui에 아무것도 남기지
/// 않아 창이 직접 받아 온다(`app_nav` — `ui::shell_host::take_app_nav`). 2026-09-03에 이 PC의
/// 마우스가 뒤엣것임이 실측돼 두 길을 함께 둔다. **둘이 겹쳐 두 번 나가지 않는다** — winit이
/// `WM_XBUTTONDOWN`을 처리하고 끝내므로 그 마우스에서는 `WM_APPCOMMAND`가 생기지 않는다.
///
/// **키 소유(`KeyOwner`)도 포커스도 보지 않는다**: 뒤로·앞으로는 고른 항목이 아니라 보고 있는
/// 위치에 하는 일이라 어느 영역이 키를 쥐었는지와 무관하고, 주소창에 글자를 넣던 중에 눌러도
/// 탐색기와 같이 그대로 듣는다. 대상은 활성 패널이며 `Alt+←`·`Alt+→`와 같은 길로 나간다
pub fn poll_mouse_nav(ctx: &egui::Context, app_nav: Option<AppNav>) -> Option<Command> {
    let 포인터 = ctx.input(|input| {
        if input.pointer.button_pressed(egui::PointerButton::Extra1) {
            Some(Command::Back)
        } else if input.pointer.button_pressed(egui::PointerButton::Extra2) {
            Some(Command::Forward)
        } else {
            None
        }
    });
    포인터.or(app_nav.map(|nav| match nav {
        AppNav::Back => Command::Back,
        AppNav::Forward => Command::Forward,
    }))
}

/// 팝업이 화면 밖으로 나가지 않게 시작점을 안으로 당긴다 (quality 리뷰 m1).
///
/// 화면보다 큰 팝업이면 왼쪽·위쪽 모서리를 우선한다 — 아래가 잘려도 첫 줄은 보인다.
///
/// **패널과 트리가 함께 쓴다** — 패널의 원격 목록 메뉴와 트리의 즐겨찾기 메뉴가 같은 보정을
/// 받아야 해서, 어느 한쪽에 두지 않고 명령만 값으로 돌려주는 이 모듈에 둔다 (plan D6)
pub(crate) fn clamp_menu_pos(screen: egui::Rect, at: egui::Pos2, size: egui::Vec2) -> egui::Pos2 {
    egui::pos2(
        at.x.min(screen.right() - size.x).max(screen.left()),
        at.y.min(screen.bottom() - size.y).max(screen.top()),
    )
}

/// 하위 메뉴의 시작점 — 부모 오른쪽에 붙이되 **화면 오른쪽을 넘으면 부모 왼쪽으로 뒤집는다**.
///
/// `clamp_menu_pos`만 쓰면 넘친 만큼 안으로 당겨져 하위 메뉴가 부모를 덮는다(2026-09-29 보고).
/// 왼쪽에도 자리가 없으면 종전처럼 화면 안으로 당긴다 — 세로는 언제나 `clamp_menu_pos`가 맞춘다
pub(crate) fn submenu_pos(
    screen: egui::Rect,
    parent_x: egui::Rangef,
    top: f32,
    size: egui::Vec2,
) -> egui::Pos2 {
    let right = parent_x.max;
    let x = if right + size.x > screen.right() && parent_x.min - size.x >= screen.left() {
        parent_x.min - size.x
    } else {
        right
    };
    clamp_menu_pos(screen, egui::pos2(x, top), size)
}

/// 팝업 **프레임**이 안쪽 내용 밖에 더 차지하는 크기 — 화면 밖 보정에 더한다.
///
/// 안쪽 여백은 `Frame::menu`가 스타일에서 읽어 가는 그대로(`spacing.menu_margin`)를 읽는다.
///
/// **테두리 두께는 스타일이 아니라 `theme::MENU_FRAME_STROKE`다** — 세 메뉴가 `Frame::menu`의
/// 테두리를 각자 그 값으로 덮어쓰기 때문이다(`.stroke(...)`). 스타일 쪽을 읽으면 지금은
/// 우연히 같은 1px이라 맞지만, 한쪽만 바뀌는 날 조용히 어긋난다.
///
/// **그림자는 세지 않는다** — 그것은 프레임 **밖에** 번지는 그리기라 자리를 차지하지 않고,
/// 화면 끝에서 잘려도 메뉴 내용이 가려지지 않는다.
///
/// 종전에는 두 메뉴가 각자 `8.0`이라는 어림값을 적고 있었다(`remote_menu::FRAME_PAD`·
/// `tree::MENU_FRAME_PAD`). 값이 실제와 어긋나면 메뉴가 화면 끝에서 잘리거나 쓸데없이
/// 안으로 당겨진다
pub(crate) fn menu_frame_pad(style: &egui::Style) -> egui::Vec2 {
    let margin = style.spacing.menu_margin;
    let stroke = theme::MENU_FRAME_STROKE * 2.0;
    egui::vec2(
        (margin.left + margin.right) as f32 + stroke,
        (margin.top + margin.bottom) as f32 + stroke,
    )
}
