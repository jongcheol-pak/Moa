use super::*;
use eframe::egui;

/// 창 자체에 대한 요청 — 실행(`ViewportCommand` 전송)은 `ui::app`이 한다
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowRequest {
    Minimize,
    ToggleMaximize,
    Close,
    /// 이 프레임부터 OS에 창 끌기를 맡긴다
    Drag,
    /// 이 프레임부터 OS에 창 크기 조절을 맡긴다
    Resize(egui::ResizeDirection),
}

/// 타이틀바가 이번 프레임에 낸 요청. 창 조작과 앱 명령은 서로 독립이다.
///
/// **`Eq`를 파생하지 않는다** — 폭이 `f32`라 성립하지 않는다(부동소수는 자기 자신과
/// 같지 않은 값이 있다). 이 타입을 같은지 견주는 곳은 없고 시험은 필드별로 단언한다
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TitlebarOutcome {
    pub command: Option<Command>,
    pub window: Option<WindowRequest>,
    /// 이번 프레임에 우측 버튼군이 실제로 차지한 폭 — **배지가 있으면 그만큼 넓다**.
    ///
    /// `ui::app`이 이 값을 같은 프레임의 `show_resize_handles`에 넘긴다. 한 프레임 늦게
    /// 넘기면(직전 값을 기억해 두면) 언어를 바꾼 첫 프레임에 판정이 어긋난다
    pub right_group_width: f32,
}

/// 타이틀바 한 줄을 그리고 이번 프레임의 요청을 돌려준다.
///
/// `title`은 활성 워크스페이스 이름이다 — 작업 표시줄에 뜨는 OS 창 제목(앱 이름,
/// `i18n::app_name`)과는 별개다(D8). 좌우 버튼을 뺀 폭에서 넘치면 egui가 말줄임한다
pub fn show_titlebar(
    ui: &mut egui::Ui,
    title: &str,
    state: TitlebarState,
    icon: Option<egui::TextureId>,
    badge: UpdateBadge,
) -> TitlebarOutcome {
    let mut outcome = TitlebarOutcome::default();
    let bar = ui.max_rect();
    // 배지 폭을 **먼저 재서** 아래 세 자리가 같은 값을 쓰게 한다 (D13)
    let right_group = RIGHT_GROUP_BASE + update_badge_width(ui, badge);
    outcome.right_group_width = right_group;

    // 끌기 판정은 버튼이 놓인 좌·우 끝을 **뺀 빈 영역**에서만 한다.
    // 바 전체를 잡으면 버튼 위에서 끌었을 때 끌기 신호가 함께 나간다 — egui는 클릭 위젯과
    // 끌기 위젯을 동시에 히트로 잡기 때문이다(`hit_test`). 그러면 OS 창 이동 루프가 열리면서
    // 그 프레임의 버튼 클릭이 삼켜진다
    let drag_left = bar.min.x + LEFT_GROUP_WIDTH;
    let drag_right = (bar.max.x - right_group).max(drag_left);
    let drag_area = egui::Rect::from_min_max(
        egui::pos2(drag_left, bar.min.y),
        egui::pos2(drag_right, bar.max.y),
    );
    let drag = ui.interact(
        drag_area,
        ui.id().with("titlebar_drag"),
        egui::Sense::click_and_drag(),
    );
    // 트리플클릭도 함께 받는다 — 앞선 클릭에서 0.6초 안에 든 더블클릭을 egui가 트리플로
    // 세어 `double_clicked()`가 서지 않는다 (`ui::list_grid`의 같은 자리 주석)
    if drag.double_clicked() || drag.triple_clicked() {
        outcome.window = Some(WindowRequest::ToggleMaximize);
    } else if drag.drag_started() {
        // 누른 것만으로는 끌지 않는다 — 포인터가 실제로 움직여 egui가 끌기로 판정한
        // 프레임에만 요청한다. 누르자마자(`is_pointer_button_down_on`) 보내면 클릭·더블클릭에서도
        // OS 창 이동 루프가 열려, 손이 미세하게 흔들린 만큼 창이 따라 움직인 뒤 최대화가
        // 겹쳐 화면이 떨리며 바뀐다. 시작 프레임 한 번이면 충분하다 —
        // 그 뒤 창 이동은 OS 루프가 맡는다 (D4)
        outcome.window = Some(WindowRequest::Drag);
    }

    // 좌우 클로저는 각자 자기 결과만 돌려준다 — 하나의 `outcome`을 양쪽에서 빌릴 수 없다
    let (left_command, (window, right_command)) = egui::Sides::new().height(TITLEBAR_HEIGHT).show(
        ui,
        |ui| show_left(ui, state, icon),
        |ui| show_right(ui, state, badge),
    );
    // 좌우에서 동시에 명령이 나올 수는 없다(한 프레임에 두 버튼을 누를 수 없다)
    outcome.command = left_command.or(right_command);
    // 버튼을 눌렀으면 그 요청이 배경 끌기보다 우선한다
    if window.is_some() {
        outcome.window = window;
    }

    // 제목은 좌우 버튼군 배치와 무관하게 **바 한가운데**에 둔다. 최대 폭은 좌우 중
    // 넓은 쪽(우측 버튼군)을 양쪽에서 뺀 값이라야 가운데 정렬과 버튼 비침범이 함께 성립한다 (D14)
    let title_width = (bar.width() - 2.0 * right_group).max(0.0);
    let title_rect =
        egui::Rect::from_center_size(bar.center(), egui::vec2(title_width, TITLEBAR_HEIGHT));
    ui.put(
        title_rect,
        egui::Label::new(
            egui::RichText::new(title)
                .size(TITLE_FONT_PX)
                .color(theme::TEXT),
        )
        .truncate()
        .selectable(false),
    );

    // 타이틀바와 그 아래 본문을 가르는 구분선. egui Panel의 기본 구분선(전역 visuals 색)이 아니라
    // 여기서 직접 그린다 — 그 색은 다른 패널 구분선과 공유돼, 이 선만 조정할 수 없기 때문이다.
    // 바 **안쪽 끝**에 그린다(중심을 반 두께만큼 올린다) — 경계 밖은 패널 클립에 잘린다
    ui.painter().hline(
        bar.x_range(),
        bar.max.y - SEPARATOR_THICKNESS / 2.0,
        egui::Stroke::new(SEPARATOR_THICKNESS, theme::PANE_BORDER),
    );

    outcome
}

/// 앱 아이콘 — 워크스페이스 토글 왼쪽에 놓이는 표시 전용 그림(누를 수 없다).
/// 줄 높이만큼 자리를 잡고 그 안에서 세로 가운데에 그린다.
///
/// **아이콘이 없어도 자리는 잡는다** — 그래야 토글 버튼 위치가 `LEFT_GROUP_WIDTH`와
/// 어긋나지 않는다(그 값이 창 끌기·크기 조절이 비켜야 할 구간을 정한다)
pub(super) fn show_app_icon(ui: &mut egui::Ui, icon: Option<egui::TextureId>) {
    ui.add_space(APP_ICON_GAP);
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(APP_ICON_SIZE, TITLEBAR_HEIGHT),
        egui::Sense::hover(),
    );
    if let Some(icon) = icon {
        ui.painter().image(
            icon,
            egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(APP_ICON_SIZE)),
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
    }
    ui.add_space(APP_ICON_GAP);
}

/// 좌측 — 워크스페이스 목록 표시 토글.
/// 사이드바가 접히면 그 안의 접기 버튼도 함께 사라지므로, 다시 펼 수 있는 자리가 여기다
pub(super) fn show_left(
    ui: &mut egui::Ui,
    state: TitlebarState,
    icon: Option<egui::TextureId>,
) -> Option<Command> {
    ui.add_space(LEFT_MARGIN);
    show_app_icon(ui, icon);
    let hint = if state.sidebar_collapsed {
        crate::i18n::titlebar_show_workspaces()
    } else {
        crate::i18n::titlebar_hide_workspaces()
    };
    icon_button(
        ui,
        egui_phosphor::regular::SIDEBAR_SIMPLE,
        egui::vec2(BUTTON_SIZE, TITLEBAR_HEIGHT),
        theme::CONTROL_HOT,
    )
    .on_hover_text(hint)
    .clicked()
    .then_some(Command::ToggleSidebar)
}

/// 우측 — 설정 버튼과 최소화·최대화·닫기.
/// `Sides`의 오른쪽 영역은 오른쪽부터 채워지므로 **닫기를 먼저** 추가해야
/// 화면에서 왼→오 순서가 설정·최소화·최대화·닫기가 된다.
///
/// 창 조작과 명령을 함께 돌려주는 것은 설정 메뉴가 이쪽에 있기 때문이다 —
/// 그 메뉴는 창을 건드리지 않고 `Command`를 낸다
pub(super) fn show_right(
    ui: &mut egui::Ui,
    state: TitlebarState,
    badge: UpdateBadge,
) -> (Option<WindowRequest>, Option<Command>) {
    let mut request = None;
    let mut command = None;
    if caption_button(ui, egui_phosphor::regular::X, theme::CLOSE_HOT)
        .on_hover_text(crate::i18n::close())
        .clicked()
    {
        request = Some(WindowRequest::Close);
    }
    // 최대화된 창에서는 되돌리기가 다음 동작이므로 아이콘·안내를 함께 바꾼다
    let (restore_icon, restore_hint) = if state.maximized {
        (
            egui_phosphor::regular::CORNERS_IN,
            crate::i18n::titlebar_restore(),
        )
    } else {
        (
            egui_phosphor::regular::SQUARE,
            crate::i18n::titlebar_maximize(),
        )
    };
    if caption_button(ui, restore_icon, theme::CONTROL_HOT)
        .on_hover_text(restore_hint)
        .clicked()
    {
        request = Some(WindowRequest::ToggleMaximize);
    }
    if caption_button(ui, egui_phosphor::regular::MINUS, theme::CONTROL_HOT)
        .on_hover_text(crate::i18n::titlebar_minimize())
        .clicked()
    {
        request = Some(WindowRequest::Minimize);
    }
    show_settings_menu(ui, &mut command, update_menu_enabled(badge));
    // 배지는 설정 버튼 **뒤에** 더한다 — 이 영역은 오른쪽부터 채워지므로 나중에 더한 것이
    // 화면에서 더 왼쪽에 선다
    if let Some(badge_command) = show_update_badge(ui, badge) {
        command = Some(badge_command);
    }
    (request, command)
}

/// 업데이트 배지 (FR-62) — 새 판이 있으면 `↓ 업데이트`, 받는 중이면 도는 표시와
/// `다운로드 중...`을 설정 버튼 왼쪽에 세운다.
///
/// **받는 중에는 누를 수 없다** — 두 번 누르면 두 번 받는다
pub(super) fn show_update_badge(ui: &mut egui::Ui, badge: UpdateBadge) -> Option<Command> {
    if !badge.visible {
        return None;
    }
    let width = update_badge_width(ui, badge);
    let sense = if badge.downloading {
        egui::Sense::hover()
    } else {
        egui::Sense::click()
    };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, TITLEBAR_HEIGHT), sense);
    // **받는 중에는 hover 배경을 칠하지 않는다** — 누를 수 없는데 눌릴 것처럼 보이면
    // 반응이 없는 것이 고장으로 읽힌다(`Sense::hover()`도 hover 자체는 참이 된다).
    //
    // **`widgets::hover_backdrop`을 쓰지 않는다** — 그것은 짧은 변을 한 변으로 삼아
    // 정사각형을 그리는 아이콘 버튼용이라, 폭이 높이의 두세 배인 이 배지에서는 가운데
    // 36px만 칠해져 글자가 배경 밖으로 삐져나온다(2026-08-22 사용자 보고).
    // 자리를 그대로 칠하되 모서리 반경은 같은 값을 써 다른 버튼과 같은 표식으로 보인다
    if !badge.downloading && response.hovered() {
        ui.painter().rect_filled(
            rect,
            crate::ui::widgets::HOVER_CORNER_RADIUS,
            theme::CONTROL_HOT,
        );
    }

    let (icon, label) = badge_parts(badge);
    let font = egui::FontId::proportional(TITLE_FONT_PX);
    let icon_width = text_width(ui, icon, &font);
    // 아이콘과 글자를 한 덩어리로 보고 그 덩어리를 가운데 놓는다
    let label_width = text_width(ui, &label, &font);
    let content_left = rect.center().x - (icon_width + BADGE_ICON_GAP + label_width) / 2.0;
    let icon_center = egui::pos2(content_left + icon_width / 2.0, rect.center().y);
    if badge.downloading {
        draw_spinner(ui, icon, icon_center, &font);
    } else {
        ui.painter().text(
            icon_center,
            egui::Align2::CENTER_CENTER,
            icon,
            font.clone(),
            theme::TEXT,
        );
    }
    ui.painter().text(
        egui::pos2(content_left + icon_width + BADGE_ICON_GAP, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        font,
        theme::TEXT,
    );

    response.clicked().then_some(Command::StartUpdate)
}

/// 받는 중을 알리는 도는 아이콘 (시각 요소 분해 — `CIRCLE_NOTCH` + 회전).
///
/// **도는 것 자체가 「아직 끝나지 않았다」는 신호다** — 멈춰 있으면 굳은 화면으로 보인다.
/// 시간으로 각도를 내고 다음 프레임을 청해 계속 돌게 한다(그 사이 다른 것이 화면을
/// 갱신하지 않아도 이 아이콘은 움직여야 한다)
pub(super) fn draw_spinner(ui: &egui::Ui, icon: &str, center: egui::Pos2, font: &egui::FontId) {
    // 한 바퀴에 1초 — 더 빠르면 어지럽고 더 느리면 멈춘 것처럼 보인다
    const TURN_SECONDS: f64 = 1.0;
    let time = ui.input(|input| input.time);
    let angle = ((time % TURN_SECONDS) / TURN_SECONDS) as f32 * std::f32::consts::TAU;
    let galley = ui
        .painter()
        .layout_no_wrap(icon.to_owned(), font.clone(), theme::TEXT);
    ui.painter().add(
        egui::epaint::TextShape::new(text_top_left(center, galley.size()), galley, theme::TEXT)
            .with_angle_and_anchor(angle, egui::Align2::CENTER_CENTER),
    );
    ui.ctx().request_repaint();
}

/// 글자 덩어리를 `center`에 **가운데 맞춰** 놓으려면 좌상단을 어디에 두어야 하는가.
///
/// **`TextShape::pos`는 가운데가 아니라 글자의 좌상단이다** — 중심 좌표를 그대로 넘기면
/// 글자가 그만큼 오른쪽 아래로 밀려 그려진다(2026-08-22 사용자 보고: 도는 아이콘이 문구보다
/// 아래에 떴다). `with_angle_and_anchor`는 **회전 축**만 정할 뿐 이 해석을 바꾸지 않는다 —
/// `painter().text(…, Align2::CENTER_CENTER, …)`가 안에서 해 주던 보정을 직접 해야 한다
pub(super) fn text_top_left(center: egui::Pos2, size: egui::Vec2) -> egui::Pos2 {
    center - size / 2.0
}

/// 배지에 그릴 아이콘과 글자 — 받는 중인지에 따라 갈린다.
///
/// 아이콘은 **phosphor에서만** 가져온다(AGENTS 규약 — 다른 글리프는 두부가 된다)
pub(super) fn badge_parts(badge: UpdateBadge) -> (&'static str, String) {
    if badge.downloading {
        let label = match badge.percent {
            Some(percent) => crate::i18n::dynamic::update_downloading_percent(percent),
            // 전체 크기를 모르면 보일 비율이 없다 — 종전 문구 그대로다 (D1)
            None => crate::i18n::update_downloading().to_owned(),
        };
        (egui_phosphor::regular::CIRCLE_NOTCH, label)
    } else {
        (
            egui_phosphor::regular::ARROW_CIRCLE_DOWN,
            crate::i18n::update_available().to_owned(),
        )
    }
}

/// 배지가 차지하는 폭 — **그 자리에서 잰다**(설정 메뉴 폭과 같은 방식).
///
/// 배지가 없으면 0이라 우측 버튼군 폭이 종전 그대로가 된다.
/// 고정 상수로 두지 않는 이유는 문구가 언어(`업데이트`/`Update`)와 사용자 글꼴(FR-48)에
/// 따라 달라지기 때문이다 — 상수로 박으면 어느 조합에서 글자가 잘리는지 추정에 기대게 된다
pub fn update_badge_width(ui: &egui::Ui, badge: UpdateBadge) -> f32 {
    if !badge.visible {
        return 0.0;
    }
    let (icon, label) = badge_parts(badge);
    let font = egui::FontId::proportional(TITLE_FONT_PX);
    text_width(ui, icon, &font) + BADGE_ICON_GAP + text_width(ui, &label, &font) + BADGE_PAD_X * 2.0
}

/// 글자가 차지하는 가로 폭
pub(super) fn text_width(ui: &egui::Ui, text: &str, font: &egui::FontId) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_owned(), font.clone(), theme::TEXT)
        .size()
        .x
}

/// 설정 메뉴 — 다섯 항목이 모두 동작한다
/// (FR-22·FR-47·FR-57·FR-58·**FR-62·FR-63**).
///
/// 다섯 항목을 배열+반복으로 묶지 않은 이유: 각 항목이 곧 서로 다른 화면·동작으로 갈라질
/// 자리라, 지금 묶으면 채우는 순간 다시 풀어야 한다
pub(super) fn show_settings_menu(
    ui: &mut egui::Ui,
    out: &mut Option<Command>,
    update_enabled: bool,
) {
    let response = icon_button(
        ui,
        egui_phosphor::regular::GEAR,
        egui::vec2(BUTTON_SIZE, TITLEBAR_HEIGHT),
        theme::CONTROL_HOT,
    )
    .on_hover_text(crate::i18n::settings_title());
    egui::Popup::menu(&response).show(|ui| {
        theme::menu_style(ui);
        ui.set_width(settings_menu_width(ui));
        if ui.button(crate::i18n::settings_title()).clicked() {
            *out = Some(Command::OpenAppSettings);
            ui.close();
        }
        // 활성 조건은 `update_menu_enabled`가 정한다.
        // `릴리즈 노트`는 이 조건이 없다 — 브라우저를 여는 것뿐이라 설치본과 무관하다(FR-63)
        if ui
            .add_enabled(
                update_enabled,
                egui::Button::new(crate::i18n::titlebar_updates()),
            )
            .clicked()
        {
            *out = Some(Command::CheckUpdate);
            ui.close();
        }
        if ui.button(crate::i18n::titlebar_release_notes()).clicked() {
            *out = Some(Command::OpenReleaseNotes);
            ui.close();
        }
        ui.separator();
        if ui.button(crate::i18n::titlebar_licenses()).clicked() {
            *out = Some(Command::OpenLicenses);
            ui.close();
        }
        if ui.button(crate::i18n::titlebar_about()).clicked() {
            *out = Some(Command::OpenAbout);
            ui.close();
        }
    });
}

/// 설정 메뉴 폭 — 다섯 라벨 중 가장 넓은 것에 맞춰 **그 자리에서 잰다**.
///
/// **폭을 주지 않으면 언어를 바꾼 뒤 항목이 두 줄로 접힌다** — `egui::Area`는 직전 프레임의
/// 크기를 기억해 다음 프레임의 레이아웃 한계로 쓰므로(`egui`의 `containers/area.rs`),
/// 한국어 폭 안에서 더 긴 영어 라벨(`Open source licenses`)이 줄바꿈된 채 굳는다.
/// 처음부터 영어로 켜면 기억된 크기가 없어 한 줄로 잡히던 것이 그 증거다 (2026-08-19 사용자 보고).
///
/// 고정 상수 대신 재는 이유: 화면 글꼴은 맑은 고딕이고 사용자가 바꿀 수도 있어(FR-48)
/// 상수로 박으면 그 값이 맞는지 추정에 기대게 된다. 여기서 재면 어떤 글꼴·언어에서도
/// 라벨이 그대로 든다 (`remote_states::badge_width`가 같은 방식을 쓴다).
///
/// **다섯 라벨을 여기서만 모은다** — 그리는 쪽은 항목마다 동작이 달라 배열로 묶지 않는다
pub(super) fn settings_menu_width(ui: &egui::Ui) -> f32 {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let widest = [
        crate::i18n::settings_title(),
        crate::i18n::titlebar_updates(),
        crate::i18n::titlebar_release_notes(),
        crate::i18n::titlebar_licenses(),
        crate::i18n::titlebar_about(),
    ]
    .into_iter()
    .map(|label| {
        ui.painter()
            .layout_no_wrap(label.to_owned(), font.clone(), theme::TEXT)
            .size()
            .x
    })
    .fold(0.0_f32, f32::max);
    (widest + SETTINGS_MENU_PADDING).max(SETTINGS_MENU_MIN_WIDTH)
}

/// 창 가장자리 크기 조절 (FR-22) — 매 프레임 포인터 위치를 보고 커서를 바꾸며,
/// 가장자리에서 왼쪽 버튼이 눌리면 OS에 크기 조절을 넘긴다.
///
/// 최대화 상태에서는 아무것도 하지 않는다 — 그 상태의 창은 크기를 바꿀 수 없다.
/// 가장자리 4px는 그 아래 위젯보다 크기 조절이 우선한다(그러지 않으면 창 끝에 닿는
/// 목록·스플리터 때문에 크기를 잡을 자리가 사라진다)
pub fn show_resize_handles(
    ctx: &egui::Context,
    maximized: bool,
    right_group_width: f32,
) -> Option<WindowRequest> {
    if maximized {
        return None;
    }
    let pointer = ctx.pointer_latest_pos()?;
    let window = ctx.viewport_rect();
    let direction = resize_direction(pointer, window, RESIZE_MARGIN)?;
    // 위쪽 **변**이 타이틀바 버튼과 겹치는 구간은 버튼에 양보한다 — 그러지 않으면 버튼 위쪽
    // 4px를 누른 순간 크기 조절 루프가 열려 그 클릭이 삼켜진다(끌기 영역을 좁힌 것과 같은 이유).
    // 모서리는 양보하지 않는다: 거기까지 내주면 대각선으로 창을 잡을 자리가 사라진다
    if direction == egui::ResizeDirection::North
        && over_titlebar_button(pointer.x, window, right_group_width)
    {
        return None;
    }
    ctx.set_cursor_icon(resize_cursor(direction));
    // 누른 **직후**에 넘겨야 OS 크기 조절 루프가 열린다 (`BeginResize` 계약)
    let pressed = ctx.input(|input| input.pointer.primary_pressed());
    pressed.then_some(WindowRequest::Resize(direction))
}

/// 포인터가 창 가장자리 어느 쪽에 있는지 판정한다. 없으면 `None`(창 안쪽).
///
/// **모서리를 변보다 먼저 본다** — 두 변이 겹치는 자리에서 변으로 판정하면
/// 대각선 크기 조절을 할 수 없다
pub(super) fn resize_direction(
    pointer: egui::Pos2,
    window: egui::Rect,
    margin: f32,
) -> Option<egui::ResizeDirection> {
    if !window.contains(pointer) {
        return None;
    }
    let left = pointer.x - window.min.x <= margin;
    let right = window.max.x - pointer.x <= margin;
    let top = pointer.y - window.min.y <= margin;
    let bottom = window.max.y - pointer.y <= margin;
    let direction = match (left, right, top, bottom) {
        (true, _, true, _) => egui::ResizeDirection::NorthWest,
        (_, true, true, _) => egui::ResizeDirection::NorthEast,
        (true, _, _, true) => egui::ResizeDirection::SouthWest,
        (_, true, _, true) => egui::ResizeDirection::SouthEast,
        (true, ..) => egui::ResizeDirection::West,
        (_, true, ..) => egui::ResizeDirection::East,
        (_, _, true, _) => egui::ResizeDirection::North,
        (.., true) => egui::ResizeDirection::South,
        _ => return None,
    };
    Some(direction)
}

/// 타이틀바 버튼이 놓인 좌·우 구간인가 — 위쪽 변 크기 조절이 이 구간을 비켜준다
pub(super) fn over_titlebar_button(x: f32, window: egui::Rect, right_group_width: f32) -> bool {
    x - window.min.x < LEFT_GROUP_WIDTH || window.max.x - x < right_group_width
}

/// 방향에 맞는 마우스 커서
pub(super) fn resize_cursor(direction: egui::ResizeDirection) -> egui::CursorIcon {
    match direction {
        egui::ResizeDirection::North => egui::CursorIcon::ResizeNorth,
        egui::ResizeDirection::South => egui::CursorIcon::ResizeSouth,
        egui::ResizeDirection::East => egui::CursorIcon::ResizeEast,
        egui::ResizeDirection::West => egui::CursorIcon::ResizeWest,
        egui::ResizeDirection::NorthEast => egui::CursorIcon::ResizeNorthEast,
        egui::ResizeDirection::NorthWest => egui::CursorIcon::ResizeNorthWest,
        egui::ResizeDirection::SouthEast => egui::CursorIcon::ResizeSouthEast,
        egui::ResizeDirection::SouthWest => egui::CursorIcon::ResizeSouthWest,
    }
}

/// 캡션 버튼 하나 — 최소화·최대화·닫기가 같은 폭·같은 그리기 규칙을 쓴다
pub(super) fn caption_button(
    ui: &mut egui::Ui,
    icon: &str,
    hover_fill: egui::Color32,
) -> egui::Response {
    icon_button(
        ui,
        icon,
        egui::vec2(CAPTION_WIDTH, TITLEBAR_HEIGHT),
        hover_fill,
    )
}
