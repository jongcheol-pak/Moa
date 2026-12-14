use super::*;
use eframe::egui;

/// 탭 하나를 구역별로 나눈 결과 — 그리기와 히트 판정이 같은 좌표를 쓰게 한다
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct TabParts {
    pub(super) icon: egui::Rect,
    /// 원격 탭의 연결 배지 자리 — 로컬 탭이면 `None`. 아이콘과 이름 **사이**다 (원본 `:99`)
    pub(super) badge: Option<egui::Rect>,
    pub(super) label: egui::Rect,
    pub(super) close: egui::Rect,
}

/// 탭 하나에서 이번 프레임에 일어난 일
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct TabHit {
    switch: bool,
    close: bool,
    /// 그려진 탭 영역 — 구분선을 어디에 그릴지 정하는 데 쓴다
    rect: egui::Rect,
}

/// 탭 스트립을 그리고 이번 프레임의 조작을 반환한다.
///
/// 탭이 많으면 왼쪽 영역이 가로로 스크롤되고, **메뉴 버튼은 오른쪽 끝에 고정**된다 —
/// 버튼까지 스크롤되면 탭이 늘어날수록 메뉴에 닿기 어려워진다 (split-4way plan D6)
pub fn show_tab_strip(
    ui: &mut egui::Ui,
    model: &TabsModel,
    remote: RemoteView<'_>,
    menu_state: PanelMenuState,
    targets: TransferTargets,
) -> TabStripOutcome {
    let mut outcome = TabStripOutcome::default();
    // 두 클로저가 `outcome`을 동시에 빌리지 않도록 필드를 나눠 넘긴다
    let TabStripOutcome {
        tab,
        open_site,
        command,
    } = &mut outcome;
    egui::Sides::new().shrink_left().height(STRIP_HEIGHT).show(
        ui,
        |ui| show_tabs(ui, model, remote, targets, tab, open_site),
        |ui| show_menu_button(ui, &menu_state, command),
    );
    // 사이드바에서 끌어온 사이트를 이 스트립에 놓으면 새 탭으로 연다 (FR-38·인벤토리 #15).
    // 스트립 전체가 드롭 대상이라 탭 사이 어디에 놓아도 받는다
    if let Some(site) = dropped_site(ui) {
        outcome.open_site = Some(site);
    }
    outcome
}

/// 이번 프레임에 이 스트립 위로 놓인 사이트 — 없으면 `None`.
///
/// egui의 드래그·드롭 페이로드를 쓴다: 사이드바가 `SiteId`를 실어 보내고 여기서 받는다.
/// 좌표를 직접 비교하지 않는 이유는, 스트립이 스크롤 안에 있어 화면 좌표가 흔들리기 때문이다
pub(super) fn dropped_site(ui: &egui::Ui) -> Option<SiteId> {
    let rect = ui.min_rect();
    let pointer = ui.ctx().pointer_interact_pos()?;
    if !rect.contains(pointer) {
        return None;
    }
    // 놓는 순간에만 받는다 — 끌고 지나가는 동안에는 아무 일도 일어나지 않는다
    if !ui.input(|i| i.pointer.any_released()) {
        return None;
    }
    egui::DragAndDrop::take_payload::<SiteId>(ui.ctx()).map(|site| *site)
}

/// 탭 목록과 새 탭 버튼 — 폭이 모자라면 가로로 스크롤된다.
///
/// 스크롤 막대는 그리지 않는다 — egui의 떠 있는 막대는 **내용 위에** 겹쳐 그려지는데,
/// 스트립은 높이가 `STRIP_HEIGHT` 한 줄뿐이라 막대가 탭 제목을 가로질러 덮는다.
/// 대신 세로 휠을 가로 스크롤로 넘겨(`always_scroll_the_only_direction`) 막대 없이도
/// 휠만으로 탭을 넘길 수 있게 한다 (브라우저·탐색기 탭과 같은 조작)
pub(super) fn show_tabs(
    ui: &mut egui::Ui,
    model: &TabsModel,
    remote: RemoteView<'_>,
    targets: TransferTargets,
    action: &mut Option<TabAction>,
    open_site: &mut Option<SiteId>,
) {
    // `ScrollArea`가 이 값을 부모 `Ui`에서 읽으므로 만들기 전에 세운다 (이 스트립 안에만 적용)
    ui.style_mut().always_scroll_the_only_direction = true;
    egui::ScrollArea::horizontal()
        .auto_shrink([false, true])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .show(ui, |ui| {
            // 탭끼리 붙어야 한 줄로 이어져 보인다 — 사이를 벌리면 다시 낱개 버튼처럼 보인다
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.horizontal(|ui| {
                let tabs = model.tabs();
                let active_index = model.active_index();
                for (index, tab) in tabs.iter().enumerate() {
                    let source = &tab.source;
                    let active = index == active_index;
                    // 원격 탭의 이름·프로토콜은 사이트 설정에서 그때그때 읽는다 —
                    // 탭이 사본을 들면 `이름 바꾸기(R)` 뒤에 탭만 옛 이름으로 남는다 (T7 결정)
                    let site = source.site().and_then(|id| remote.sites.get(id));
                    let title = source.title(site.map(|record| record.name.as_str()));
                    // 사이트가 지워진 원격 탭에는 배지를 그리지 않는다 — 프로토콜을 모르는 채
                    // 아무 값이나 보이면 화면이 서버에 대해 없는 말을 하게 된다
                    // (제목의 `알 수 없는 사이트`가 이미 그 상태를 알린다)
                    let badge = match source {
                        TabSource::Remote { phase, .. } => {
                            site.map(|record| (phase, record.protocol))
                        }
                        TabSource::Local(_) | TabSource::Zip { .. } => None,
                    };
                    let hit = show_tab(ui, index, &title, badge, active, tab_icon(tab.id, targets));
                    if hit.close {
                        *action = Some(TabAction::Close(index));
                    } else if hit.switch {
                        *action = Some(TabAction::Switch(index));
                    }
                    // 구분선은 **양옆이 모두 비활성일 때만** 그린다 —
                    // 활성 탭은 배경 자체가 경계 역할을 해서 선까지 그으면 지저분해진다.
                    // 마지막 탭 뒤에도 같은 규칙으로 하나 둔다 — 탭 줄과 `+`를 가르는 선이다
                    // (사용자 요청). 활성 탭 옆이면 여기서도 긋지 않는다
                    let next = index + 1;
                    let before_plus = next == tabs.len();
                    if !active && (before_plus || next != active_index) {
                        draw_separator(ui.painter(), hit.rect);
                    }
                }
                show_new_tab_menu(ui, remote, action, open_site);
            });
        });
}

/// `+` 버튼과 그 메뉴 — `새 탭`, 그리고 등록된 사이트를 새 탭으로 여는 줄들 (FR-33).
///
/// 종전에는 `+`가 곧바로 새 탭을 만들고 그 옆의 `▾`가 사이트 목록을 열었다. 버튼 두 개가
/// 나란히 서면 무엇이 무엇인지 눌러 봐야 알 수 있어, 진입점을 이 메뉴 하나로 합쳤다
/// (2026-08-19 사용자 요청). 여는 동작 자체는 그대로다 — 사이트 줄은 종전 `▾`와 같이
/// `open_site`로 나가 그 패널의 새 원격 탭이 된다.
///
/// **등록된 사이트가 없으면 `새 탭` 한 줄만 남는다** — 구분선과 빈 목록을 그리면
/// 무언가 빠진 것처럼 보인다
pub(super) fn show_new_tab_menu(
    ui: &mut egui::Ui,
    remote: RemoteView<'_>,
    action: &mut Option<TabAction>,
    open_site: &mut Option<SiteId>,
) {
    let response = widgets::icon_button_styled(
        ui,
        egui_phosphor::regular::PLUS,
        egui::vec2(NEW_TAB_WIDTH, STRIP_HEIGHT),
        theme::CONTROL_HOT,
        theme::TEXT,
        NEW_TAB_ICON_PX,
    )
    // 안내는 `새 탭`이 아니다 — 이 버튼은 탭을 만들지 않고 메뉴를 연다.
    // 메뉴 첫 항목과 같은 글자를 쓰면 누르는 즉시 탭이 생기는 것처럼 읽힌다
    .on_hover_text(crate::i18n::tabs_new_menu());
    egui::Popup::menu(&response).show(|ui| {
        theme::menu_style(ui);
        new_tab_menu_items(ui, remote, action, open_site);
    });
}

/// 새 탭 메뉴의 내용 — 팝업 껍데기와 나눠 두어 시험이 이 함수를 직접 그릴 수 있게 한다
/// (`Popup::menu`는 눌러야 열리는 두 단계라 시험에서 좌표를 흉내 내기 어렵다 —
/// 설정 대화가 같은 이유로 같은 형태를 쓴다)
pub(super) fn new_tab_menu_items(
    ui: &mut egui::Ui,
    remote: RemoteView<'_>,
    action: &mut Option<TabAction>,
    open_site: &mut Option<SiteId>,
) {
    ui.set_width(NEW_TAB_MENU_WIDTH);
    if ui.button(crate::i18n::tabs_new()).clicked() {
        *action = Some(TabAction::New);
        ui.close();
    }
    let mut first = true;
    for record in remote.sites.visible() {
        // 구분선은 사이트가 하나라도 있을 때 **한 번만** 긋는다
        if first {
            ui.separator();
            first = false;
        }
        if show_site_row(
            ui,
            &record.name,
            record.protocol.label(),
            remote.is_connected(record.id),
        ) {
            *open_site = Some(record.id);
            ui.close();
        }
    }
}

/// 메뉴의 사이트 한 줄 — 상태 점 · 이름 · 프로토콜. 눌렸으면 `true`.
///
/// `ui.button`을 쓰지 않는 이유: 한 줄에 점·이름·프로토콜 셋이 서로 다른 정렬로 앉아야
/// 하는데, 버튼 라벨 하나로는 그 배치를 만들 수 없다
pub(super) fn show_site_row(
    ui: &mut egui::Ui,
    name: &str,
    protocol: &str,
    connected: bool,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), theme::MENU_ITEM_HEIGHT),
        egui::Sense::click(),
    );
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, theme::MENU_ITEM_CORNER_RADIUS, theme::MENU_HOT);
    }
    let painter = ui.painter();
    let dot_center = egui::pos2(
        rect.left() + theme::MENU_ITEM_PAD_X + SITE_ROW_DOT / 2.0,
        rect.center().y,
    );
    painter.circle_filled(
        dot_center,
        SITE_ROW_DOT / 2.0,
        if connected {
            theme::OK_DOT
        } else {
            theme::TEXT_DIM
        },
    );

    // 프로토콜을 먼저 오른쪽에 붙여 이름이 길어도 밀려나지 않게 한다
    let proto = painter.layout_no_wrap(
        protocol.to_owned(),
        egui::FontId::proportional(SITE_PROTO_FONT_PX),
        theme::TEXT_MUTED,
    );
    let proto_left = rect.right() - theme::MENU_ITEM_PAD_X - proto.size().x;
    painter.galley(
        egui::pos2(proto_left, rect.center().y - proto.size().y / 2.0),
        proto,
        theme::TEXT_MUTED,
    );

    let name_left = dot_center.x + SITE_ROW_DOT / 2.0 + SITE_ROW_GAP;
    let name = painter.layout(
        name.to_owned(),
        egui::FontId::proportional(SITE_ROW_FONT_PX),
        theme::TEXT,
        (proto_left - SITE_ROW_GAP - name_left).max(0.0),
    );
    painter.galley(
        egui::pos2(name_left, rect.center().y - name.size().y / 2.0),
        name,
        theme::TEXT,
    );
    response.clicked()
}

/// 탭 하나를 그린다 — 폴더 아이콘·제목·닫기 ×가 한 영역 안에 들어간다.
///
/// 내부 요소는 위젯이 아니라 painter로 그린다. `icon_button` 같은 위젯을 쓰면
/// 자기 자리를 새로 잡아 탭 밖에 배치되고, 그 자리에서 탭 클릭도 삼켜진다
pub(super) fn show_tab(
    ui: &mut egui::Ui,
    index: usize,
    title: &str,
    badge: Option<(&TabPhase, Protocol)>,
    active: bool,
    icon: (&'static str, egui::Color32),
) -> TabHit {
    let text = elide(title);
    let font = egui::TextStyle::Button.resolve(ui.style());
    let text_width = ui
        .painter()
        .layout_no_wrap(text.clone(), font.clone(), theme::TEXT)
        .size()
        .x;
    // 배지는 제 폭을 먼저 떼어 간다 — 탭이 좁아지면 이름이 먼저 줄어든다 (plan Edge Case)
    let badge_width = badge.map_or(0.0, |(phase, protocol)| {
        remote_states::badge_width(ui, phase, protocol)
    });
    // 제목이 0폭이어도 아이콘·배지·닫기 구역은 남는다 (tab_parts의 전제)
    let width = min_width(badge_width) + text_width;
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, STRIP_HEIGHT), egui::Sense::click());
    let parts = tab_parts(rect, badge_width);

    // 활성 탭만 배경을 채운다 — 비활성은 스트립 배경 그대로 둔다.
    // **위쪽 두 모서리만** 둥글다: 아래는 같은 색 주소창 줄과 이어져야 해서 각져 있어야 한다
    // (둥글리면 그 자리에 배경색 틈이 생겨 탭이 줄에서 떠 보인다 — Windows 11 탐색기와 같은 모양)
    if active {
        let corner = egui::CornerRadius {
            nw: TAB_CORNER_RADIUS,
            ne: TAB_CORNER_RADIUS,
            sw: 0,
            se: 0,
        };
        ui.painter().rect_filled(rect, corner, theme::CONTROL_BG);
    }
    let (glyph, base_color) = icon;
    let icon_color = icon_color(base_color, badge);
    let painter = ui.painter();
    painter.text(
        parts.icon.center(),
        egui::Align2::CENTER_CENTER,
        glyph,
        egui::FontId::proportional(TAB_ICON_PX),
        icon_color,
    );
    painter.text(
        parts.label.left_center(),
        egui::Align2::LEFT_CENTER,
        &text,
        font,
        theme::TEXT,
    );
    if let (Some(rect), Some((phase, protocol))) = (parts.badge, badge) {
        remote_states::show_badge(ui, rect, phase, protocol);
    }

    // 닫기 구역은 탭 위에 얹힌 별도 위젯이다 — 나중에 등록해야 탭보다 클릭이 우선한다
    let close = ui.interact(
        parts.close,
        ui.id().with(("tab_close", index)),
        egui::Sense::click(),
    );
    if close.hovered() {
        widgets::hover_backdrop(ui.painter(), parts.close, theme::CONTROL_HOT);
    }
    ui.painter().text(
        parts.close.center(),
        egui::Align2::CENTER_CENTER,
        egui_phosphor::regular::X,
        egui::FontId::proportional(TAB_CLOSE_PX),
        theme::TEXT,
    );
    let close_clicked = close.clicked();
    close.on_hover_text(crate::i18n::tabs_close());

    // 닫기 자리를 누른 클릭은 전환으로 세지 않는다. 위 `interact`가 이미 가로채지만,
    // 히트 우선순위가 아니라 좌표로도 한 번 더 막는다 — 이 규칙이 깨지면
    // ×를 눌러도 탭만 바뀌는 회귀가 조용히 들어온다
    let clicked_on_close = response
        .interact_pointer_pos()
        .is_some_and(|pos| is_close_hit(&parts, pos));
    let switch = response.clicked() && !clicked_on_close;
    // 가운데 버튼 클릭으로도 닫는다 (브라우저 관례)
    let middle_close = response.middle_clicked();
    // 마우스를 올리면 줄임표 없는 탭 이름 전체가 보인다 (경로는 주소창이 보여 준다)
    response.on_hover_text(title);

    TabHit {
        switch,
        close: close_clicked || middle_close,
        rect,
    }
}

/// 아이콘을 얼마나 또렷하게 그릴지.
///
/// 연결된 원격 탭만 또렷하다 — 로컬 탭은 늘 또렷하다 (README §4). **전송 대상 아이콘도 같은
/// 규칙을 따른다**: 끊긴 서버는 올릴 수 있는 곳이 아니므로 그 화살표도 흐려야 한다
pub(super) fn icon_color(
    base: egui::Color32,
    badge: Option<(&TabPhase, Protocol)>,
) -> egui::Color32 {
    match badge {
        None | Some((TabPhase::Ok, _)) => base,
        Some(_) => base.gamma_multiply(DIM_ICON_ALPHA),
    }
}

/// 이 탭의 아이콘 자리에 무엇을 그릴지 (FR-54).
///
/// 전송 대상 탭은 폴더 대신 **방향 화살표**를 단다 — 큐 화면이 이미 쓰는 것과 같은 글리프·색이라
/// (`widgets::direction_mark`) "받는 곳"·"올리는 곳"의 뜻이 화면마다 갈리지 않는다.
/// 색이 폴더의 노랑에서 벗어나므로 여러 탭 중 대상이 한눈에 띈다
pub(super) fn tab_icon(id: TabId, targets: TransferTargets) -> (&'static str, egui::Color32) {
    if targets.download == Some(id) {
        widgets::direction_mark(TransferDirection::Download)
    } else if targets.upload == Some(id) {
        widgets::direction_mark(TransferDirection::Upload)
    } else {
        (egui_phosphor::regular::FOLDER, theme::FOLDER_ICON)
    }
}

/// 탭 영역을 아이콘·(배지)·제목·닫기 구역으로 나눈다.
///
/// **폭이 `min_width(badge_width)` 이상임을 전제한다**(호출부가 보장) — 여기서 다시 늘리면
/// 반환 구역이 입력 영역을 벗어나 "닫기 구역은 탭 안에 있다"는 계약이 깨진다
pub(super) fn tab_parts(rect: egui::Rect, badge_width: f32) -> TabParts {
    let icon = egui::Rect::from_min_size(
        egui::pos2(rect.left() + TAB_PAD_LEFT, rect.top()),
        egui::vec2(TAB_ICON_WIDTH, rect.height()),
    );
    let close = egui::Rect::from_min_size(
        egui::pos2(rect.right() - TAB_PAD_RIGHT - TAB_CLOSE_WIDTH, rect.top()),
        egui::vec2(TAB_CLOSE_WIDTH, rect.height()),
    );
    // 배지는 아이콘과 제목 사이에 앉는다 (원본 `:99` — 제목 오른쪽이 아니다)
    let (badge, label_left) = if badge_width > 0.0 {
        let badge = egui::Rect::from_min_size(
            egui::pos2(icon.right() + BADGE_MARGIN, rect.top()),
            egui::vec2(badge_width, rect.height()),
        );
        (Some(badge), badge.right() + BADGE_MARGIN)
    } else {
        (None, icon.right() + TAB_ICON_GAP)
    };
    // 제목은 닫기 구역에 닿기 전에 끝난다 — 붙어 있으면 ✕가 글자에 얹힌 것처럼 보인다 (사용자 요청)
    let label_right = (close.left() - TAB_LABEL_CLOSE_GAP).max(label_left);
    let label = egui::Rect::from_min_max(
        egui::pos2(label_left, rect.top()),
        egui::pos2(label_right, rect.bottom()),
    );
    TabParts {
        icon,
        badge,
        label,
        close,
    }
}

/// 포인터가 닫기 구역 안인가 — 닫기가 탭 전환보다 우선한다는 규칙의 정본
pub(super) fn is_close_hit(parts: &TabParts, pos: egui::Pos2) -> bool {
    parts.close.contains(pos)
}

/// 비활성 탭 사이 구분선 — 탭 오른쪽 경계에 세로로 짧게 긋는다
pub(super) fn draw_separator(painter: &egui::Painter, tab: egui::Rect) {
    let half = tab.height() * SEPARATOR_RATIO / 2.0;
    let center = tab.center().y;
    painter.vline(
        tab.right(),
        center - half..=center + half,
        egui::Stroke::new(1.0, theme::TREE_LINE),
    );
}

/// 패널 메뉴 버튼 — 누르면 보기·분할·새로 고침·새 파일/폴더·닫기 메뉴가 뜬다 (FR-26).
///
/// `MenuButton`을 쓰지 않는 이유: 그것은 `Button` 위젯을 요구해 프레임을 함께 그린다.
/// 타이틀바 설정 버튼과 같이 아이콘 버튼에 팝업만 붙인다.
/// **아이콘은 분할 도형 그대로 둔다** — 사용자가 이미 이 자리를 메뉴 진입점으로 쓰고 있어
/// 모양이 바뀌면 찾지 못한다 (plan D10)
pub(super) fn show_menu_button(
    ui: &mut egui::Ui,
    state: &PanelMenuState,
    command: &mut Option<Command>,
) {
    let response = widgets::icon_button(
        ui,
        "",
        egui::vec2(STRIP_HEIGHT, STRIP_HEIGHT),
        theme::CONTROL_HOT,
    )
    .on_hover_text(crate::i18n::tabs_menu());
    draw_split_icon(ui.painter(), response.rect);
    egui::Popup::menu(&response).show(|ui| {
        theme::menu_style(ui);
        menu::panel_menu_items(ui, state, command);
    });
}

/// 메뉴 버튼 아이콘 — 사각형 테두리와 세로 중앙선(분할을 뜻하던 도형을 그대로 쓴다).
/// 글리프(`◫`)를 쓰지 않는 이유: 폰트에 그 문자가 없으면 두부(□)로 보이는데,
/// 폰트 지원 여부는 화면을 띄우기 전에는 알 수 없다 (split-4way plan D8)
pub(super) fn draw_split_icon(painter: &egui::Painter, rect: egui::Rect) {
    let icon = egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(SPLIT_ICON_SIZE));
    let stroke = egui::Stroke::new(SPLIT_ICON_STROKE, theme::TEXT);
    painter.rect_stroke(icon, 0.0, stroke, egui::StrokeKind::Inside);
    painter.vline(icon.center().x, icon.y_range(), stroke);
}
