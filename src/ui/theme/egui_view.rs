use super::*;
use eframe::egui;

/// 창 배경·스플리터 틈
pub const WINDOW_BG: egui::Color32 = egui::Color32::from_rgb(0x1B, 0x1B, 0x1B);
/// 목록·트리·입력 컨트롤 배경
pub const SURFACE_BG: egui::Color32 = egui::Color32::from_rgb(0x1E, 0x1E, 0x1E);
/// 기본 글자색
pub const TEXT: egui::Color32 = egui::Color32::from_rgb(0xE8, 0xE8, 0xE8);
/// 목록 헤더 배경
pub const HEADER_BG: egui::Color32 = egui::Color32::from_rgb(0x25, 0x25, 0x25);
/// 목록 헤더 글자
pub const HEADER_TEXT: egui::Color32 = egui::Color32::from_rgb(0xC8, 0xC8, 0xC8);
/// 트리 연결선
pub const TREE_LINE: egui::Color32 = egui::Color32::from_rgb(0x45, 0x45, 0x45);
/// 버튼·컨트롤 기본 배경
pub const CONTROL_BG: egui::Color32 = egui::Color32::from_rgb(0x2A, 0x2A, 0x2A);
/// 버튼 hover 배경
pub const CONTROL_HOT: egui::Color32 = egui::Color32::from_rgb(0x38, 0x38, 0x38);
/// 버튼 눌림·선택 배경
pub const CONTROL_ACTIVE: egui::Color32 = egui::Color32::from_rgb(0x45, 0x45, 0x45);
/// 비활성 글자색
pub const TEXT_DIM: egui::Color32 = egui::Color32::from_rgb(0x6A, 0x6A, 0x6A);
/// 타이틀바 닫기 버튼 hover 배경 — Windows 11 캡션 닫기 버튼과 같은 빨강 (FR-22)
pub const CLOSE_HOT: egui::Color32 = egui::Color32::from_rgb(0xC4, 0x2B, 0x1C);
/// 끊긴 네트워크 드라이브의 연결 끊김 배지 — 트리 아이콘 오른쪽 아래에 겹치는 원 (FR-9).
///
/// `CLOSE_HOT`과 값이 같지만 뜻이 다른 자리라 이름을 따로 둔다(팔레트가 `OK_DOT`·`OK_TEXT`
/// 처럼 용도별 상수를 두는 관례와 같다) — `ERROR`(#FF6B6B)는 글자용이라 이 크기의 원에
/// 칠하면 연해서 탐색기 배지와 다르게 읽힌다
pub const OFFLINE_BADGE: egui::Color32 = egui::Color32::from_rgb(0xC4, 0x2B, 0x1C);
/// 분할 패널 경계선 — 패널마다 두르는 기본 테두리 (FR-1·FR-2)
pub const PANE_BORDER: egui::Color32 = egui::Color32::from_rgb(0x33, 0x33, 0x33);
/// 활성 패널 경계선 — 지금 입력을 받는 패널만 한 단계 밝게 두른다.
/// 버튼 상태색(`CONTROL_ACTIVE`)을 빌려 쓰지 않는 이유: 경계선과 버튼은 쓰임이 달라
/// 한쪽을 조정하면 다른 쪽이 함께 바뀐다
pub const PANE_BORDER_ACTIVE: egui::Color32 = egui::Color32::from_rgb(0x5A, 0x5A, 0x5A);
/// 탭의 폴더 아이콘 노랑 — 무채색이 아닌 두 상수 중 하나다(다른 하나는 위 `CLOSE_HOT`).
/// 탐색기 탭은 폴더를 가리키므로 색으로 종류가 드러나는 편이 낫고, 무채색 단계로는 표현할 수 없다
pub const FOLDER_ICON: egui::Color32 = egui::Color32::from_rgb(0xE8, 0xB3, 0x4D);

// ── 원격 연결 화면의 색 (디자인 README `### Colors` 1:1) ──
// 여기 값들은 **디자인 문서가 정본**이다 — 화면마다 비슷한 색을 새로 고르면 같은 상태가
// 자리마다 다른 색으로 보인다.
//
// 표의 색을 **한 번에 다 옮겨 둔다** — 지금 쓰이지 않는 것(강조 파랑·기본 버튼·웰 배경 등)은
// 사이트 관리자·전송 큐·서버 로그 화면(T12~T21)이 쓸 자리다. 화면마다 그때그때 상수를 더하면
// 같은 색이 파일마다 다른 이름으로 생겨 정본이 갈린다.

/// 강조 파랑 — 선택된 탭 밑줄·진행 막대·라디오 선택
pub const ACCENT: egui::Color32 = egui::Color32::from_rgb(0x4A, 0x9E, 0xFF);
/// 비교 표시의 행 배경색 (FR-79)
pub fn compare_fill(mark: crate::app::compare::Mark) -> egui::Color32 {
    match mark {
        crate::app::compare::Mark::OnlyHere => COMPARE_ONLY,
        crate::app::compare::Mark::Differs => COMPARE_DIFF,
    }
}
/// 두 패널 비교 — 이쪽에만 있는 행의 배경 (FR-79). `ACCENT`를 알파 40 으로 미리 곱한 값이다
pub const COMPARE_ONLY: egui::Color32 = egui::Color32::from_rgba_premultiplied(12, 25, 40, 40);
/// 두 패널 비교 — 양쪽에 있는데 다른 행의 배경 (FR-79). `WARN`을 알파 40 으로 미리 곱한 값이다
pub const COMPARE_DIFF: egui::Color32 = egui::Color32::from_rgba_premultiplied(36, 28, 12, 40);

/// 연결됨(성공) 계열 — 점 / 글자 / 채움 / 테두리
pub const OK_DOT: egui::Color32 = egui::Color32::from_rgb(0x4A, 0xDE, 0x80);
pub const OK_TEXT: egui::Color32 = egui::Color32::from_rgb(0x7F, 0xD6, 0xA2);
pub const OK_FILL: egui::Color32 = egui::Color32::from_rgb(0x16, 0x24, 0x1C);
pub const OK_BORDER: egui::Color32 = egui::Color32::from_rgb(0x2F, 0x6B, 0x4F);

/// 끝난 전송의 진행 막대 채움 — 같은 성공 계열이지만 배지가 아니라 전송 큐가 쓴다.
///
/// `OK_BORDER`와 값이 같지만 합치지 않는다 — 한쪽은 상태 배지의 테두리이고 이쪽은 막대의
/// 채움이라, 합치면 한쪽 색을 조정할 때 다른 쪽이 함께 끌려간다.
pub const OK_BAR: egui::Color32 = egui::Color32::from_rgb(0x2F, 0x6B, 0x4F);

/// 연결 중(경고) 계열 — 점·글자가 같은 색이다
pub const WARN: egui::Color32 = egui::Color32::from_rgb(0xE8, 0xB3, 0x4D);
pub const WARN_FILL: egui::Color32 = egui::Color32::from_rgb(0x24, 0x1F, 0x14);
pub const WARN_BORDER: egui::Color32 = egui::Color32::from_rgb(0x6B, 0x56, 0x2F);

/// 오류 계열 — 어두운 배경 위 글자는 `ERROR_TEXT`가 따로 있다
pub const ERROR: egui::Color32 = egui::Color32::from_rgb(0xFF, 0x6B, 0x6B);
pub const ERROR_TEXT: egui::Color32 = egui::Color32::from_rgb(0xFF, 0x8A, 0x8A);
pub const ERROR_FILL: egui::Color32 = egui::Color32::from_rgb(0x2A, 0x1A, 0x1A);
pub const ERROR_BORDER: egui::Color32 = egui::Color32::from_rgb(0x4A, 0x26, 0x26);

/// 입력·목록 웰 배경 — 사이트 관리자의 입력칸과 목록이 이 색 위에 앉는다
pub const WELL_BG: egui::Color32 = egui::Color32::from_rgb(0x15, 0x15, 0x15);

/// 행 hover / 메뉴 hover
pub const ROW_HOT: egui::Color32 = egui::Color32::from_rgb(0x2E, 0x2E, 0x2E);
pub const MENU_HOT: egui::Color32 = egui::Color32::from_rgb(0x38, 0x38, 0x38);
/// **되돌릴 수 없는 메뉴 한 줄**의 hover — 디자인 원본의 삭제 줄이 이 색이다(`:359`).
/// 값은 `CLOSE_HOT`과 같지만 쓰임이 달라 이름을 따로 둔다(그 상수의 주석과 같은 규칙)
pub const MENU_HOT_DANGER: egui::Color32 = egui::Color32::from_rgb(0xC4, 0x2B, 0x1C);

/// 테두리 — 옅은 것 / 컨트롤
pub const BORDER_SUBTLE: egui::Color32 = egui::Color32::from_rgb(0x2C, 0x2C, 0x2C);
pub const BORDER_CONTROL: egui::Color32 = egui::Color32::from_rgb(0x3A, 0x3A, 0x3A);

/// 사이드바 카드·사이트 행의 배경과 hover.
///
/// 워크스페이스 카드와 연결 섹션의 사이트 행이 **같은 hover 색**(`#282828`)을 쓴다 —
/// 사이드바 안에 색 정본이 둘로 갈리지 않게 여기에 둔다 (D20)
pub const CARD_BG: egui::Color32 = egui::Color32::from_rgb(0x23, 0x23, 0x23);
pub const CARD_HOT: egui::Color32 = egui::Color32::from_rgb(0x28, 0x28, 0x28);

/// 선택된 탭의 글자 — 탭 배경 차이가 옅어 기본 글자색(#E8E8E8)으로는 비선택(#9A9A9A)과
/// 잘 갈리지 않는다(2026-08-18 보고). 도크 탭과 전송 큐의 사이트 탭이 함께 쓴다
pub const TEXT_SELECTED: egui::Color32 = egui::Color32::WHITE;

/// 보조 글자 — 밝은 순서대로. `HEADER_TEXT`(#C8C8C8)·`TEXT_DIM`(#6A6A6A)이 그 사이를 메운다
pub const TEXT_BUTTON: egui::Color32 = egui::Color32::from_rgb(0xD8, 0xD8, 0xD8);
pub const TEXT_LOG: egui::Color32 = egui::Color32::from_rgb(0xB4, 0xB4, 0xB4);
pub const TEXT_MUTED: egui::Color32 = egui::Color32::from_rgb(0x9A, 0x9A, 0x9A);
pub const TEXT_FAINT: egui::Color32 = egui::Color32::from_rgb(0x8A, 0x8A, 0x8A);

/// 고정 다크 팔레트를 egui 컨텍스트에 적용한다.
/// egui 기본 다크를 토대로, 위 상수로 현행 앱과 같은 색을 덮어쓴다.
pub fn apply_dark(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = WINDOW_BG;
    visuals.window_fill = SURFACE_BG;
    visuals.extreme_bg_color = SURFACE_BG;
    visuals.faint_bg_color = HEADER_BG;
    visuals.override_text_color = Some(TEXT);

    // 위젯 상태별 배경 — 버튼·입력창이 현행 오너드로우와 같은 명도 단계를 갖게 한다
    visuals.widgets.noninteractive.bg_fill = SURFACE_BG;
    visuals.widgets.inactive.bg_fill = CONTROL_BG;
    visuals.widgets.hovered.bg_fill = CONTROL_HOT;
    visuals.widgets.active.bg_fill = CONTROL_ACTIVE;
    visuals.selection.bg_fill = CONTROL_ACTIVE;

    // 팝업 메뉴 모서리 — `Frame::menu`가 여기서 읽어 간다 (`MENU_CORNER_RADIUS` 참조)
    visuals.menu_corner_radius = egui::CornerRadius::same(MENU_CORNER_RADIUS);

    ctx.set_visuals(visuals);

    // egui의 디버그 경고 하나를 끈다 — 디버그 빌드에만 있는 옵션이라 cfg로 가른다.
    //
    // `warn_if_rect_changes_id`는 "같은 자리를 지난 프레임과 다른 위젯이 차지하면 id가
    // 불안정한 것"이라는 휴리스틱이고, 걸리면 그 위젯에 **2px 빨간 테두리**를 두른다.
    // 이 앱은 하단 도크를 여닫을 때마다 패널이 통째로 위아래로 밀리므로 자리를 물려받는
    // 위젯이 수십 개씩 생긴다 — 화면 대부분이 한 프레임 빨갛게 칠해졌다(사용자 보고).
    // 우리 위젯 id는 패널 id·탭 인덱스로 고정돼 있어 이 경고가 겨냥하는 불안정이 아니다
    #[cfg(debug_assertions)]
    ctx.all_styles_mut(|style| style.debug.warn_if_rect_changes_id = false);
}

/// 팝업 안의 한 줄에 메뉴 항목 토큰을 세운다 — **그 `Ui`와 자식에만** 적용된다.
///
/// 팝업을 여는 쪽이 클로저 첫 줄에서 부른다. 하위 메뉴(`SubMenuButton`이 여는 것)는 부모의
/// 스타일을 잇지 않는 별도 `Area`라 **거기서도 따로 불러야 한다**.
///
/// **전역(`apply_dark`)에 세우지 않는 이유**는 둘이다 — ① 앱 전체 버튼이 함께 커진다
/// ② egui가 팝업마다 자기 메뉴 스타일을 새로 입히므로(`Popup::menu` → `containers::menu::menu_style`)
/// 전역 값은 메뉴 안에서 덮여 **효과가 없다**. 그 위에 이 함수가 앱 값을 다시 덮는 순서다.
pub fn menu_style(ui: &mut egui::Ui) {
    let style = ui.style_mut();
    // 세로 여백은 0이다 — 행 높이는 아래 `interact_size.y`가 잡으므로, 여기에 값을 주면
    // 글자 높이에 더해져 28px를 넘는다
    style.spacing.button_padding = egui::vec2(MENU_ITEM_PAD_X, 0.0);
    style.spacing.interact_size.y = MENU_ITEM_HEIGHT;

    let corner = egui::CornerRadius::same(MENU_ITEM_CORNER_RADIUS);
    let widgets = &mut style.visuals.widgets;
    for state in [
        &mut widgets.noninteractive,
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.active,
        &mut widgets.open,
    ] {
        state.corner_radius = corner;
        // 눌리거나 얹혔을 때 항목이 커지지 않는다 — 커지면 좌우 여백이 그만큼 흔들린다.
        // egui 기본값도 0이지만 값에 기대지 않고 명시한다
        state.expansion = 0.0;
    }

    // 채움은 **얹힌·눌린·열린 세 상태만** 칠한다.
    //
    // `inactive`는 egui가 투명으로 세워 둔 것을 그대로 둔다 — 여기에 색을 주면 평상시에도
    // 모든 줄에 배경이 생겨 메뉴가 버튼 목록처럼 보인다.
    // `open`을 빠뜨리면 하위 메뉴가 열린 동안 그 부모 줄만 egui 기본색으로 남는다
    for state in [&mut widgets.hovered, &mut widgets.active, &mut widgets.open] {
        // egui는 버튼 프레임 채움으로 `weak_bg_fill`을 읽고 다른 위젯은 `bg_fill`을 읽는다
        state.weak_bg_fill = MENU_HOT;
        state.bg_fill = MENU_HOT;
    }
}
