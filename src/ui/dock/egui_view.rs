use super::*;
use eframe::egui;

// ── 아이콘 (인벤토리 #33~#34) — 탭 문구 #29~#32는 카탈로그로 옮겼다 ──
/// 큐 패널 우측 버튼 (인벤토리 #33) · 로그 패널 우측 버튼 (인벤토리 #34).
///
/// **아이콘 글꼴(phosphor)에서 가져온다** — 원본 HTML의 글리프(`⏸`·`✕`·`▼`·`⧉`)를 그대로 쓰면
/// 이 앱의 글꼴(맑은 고딕 + phosphor)에 그 부호점이 없어 **두부(`?`)로 보인다**
/// (2026-08-05 화면 확인 — 같은 함정을 메뉴 화살표에서도 겪었다)
pub(super) const ICON_PAUSE: &str = egui_phosphor::regular::PAUSE;
/// 멈춘 뒤에는 **다시 시작**을 뜻하는 모양으로 바뀐다 — 멈춘 상태에서 일시 정지 표시를
/// 그대로 두면 아이콘도 툴팁도 지금 상태와 어긋난다
pub(super) const ICON_PLAY: &str = egui_phosphor::regular::PLAY;
pub(super) const ICON_CLEAR: &str = egui_phosphor::regular::BROOM;
pub(super) const ICON_COLLAPSE: &str = egui_phosphor::regular::CARET_DOWN;
pub(super) const ICON_COPY: &str = egui_phosphor::regular::COPY;

/// 탭 스트립을 그린다. 본문은 호출부가 남은 자리에 그린다.
///
/// 돌려주는 값은 **사용자가 누른 것**이며 상태 변경(탭 전환·접기)은 여기서 `state`에 바로 쓴다 —
/// 탭 전환까지 값으로 돌려주면 호출부가 그것을 다시 `state`에 옮겨 적어야 해 실수가 는다
pub fn show_strip(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    state: &mut DockState,
    view: &DockView<'_>,
) -> Option<DockAction> {
    ui.painter().rect_filled(rect, 0.0, theme::WINDOW_BG);
    let showing_log = state.panel == Some(DockPanel::Log);

    let counts = (
        view.queue.count(QueueFilter::All),
        view.queue.count(QueueFilter::Done),
        view.queue.count(QueueFilter::Error),
    );
    // 큐 탭 셋은 **같은 화면의 필터**이고 로그 탭만 다른 화면이다.
    // 원본은 로그를 필터 사이에 끼워 두었지만(`:1018-1022`), 성격이 다른 것이 가운데 서면
    // 넷이 같은 종류로 읽힌다 — 필터를 모으고 로그는 구분선 뒤로 보낸다 (2026-08-16 검토)
    let tabs = [
        (
            format!("{} ({})", crate::i18n::dock_queue(), counts.0),
            Some(QueueFilter::All),
        ),
        (
            format!("{} ({})", crate::i18n::dock_success(), counts.1),
            Some(QueueFilter::Done),
        ),
        (
            format!("{} ({})", crate::i18n::dock_failed(), counts.2),
            Some(QueueFilter::Error),
        ),
        (crate::i18n::dock_log().to_owned(), None),
    ];

    let mut left = rect.left();
    for (index, (label, filter)) in tabs.into_iter().enumerate() {
        // 필터 묶음과 로그 사이에 선을 하나 긋는다 — 종류가 다르다는 것을 자리로도 보인다
        if index > 0 && filter.is_none() {
            ui.painter().vline(
                left + TAB_DIVIDER_GAP / 2.0,
                (rect.top() + TAB_DIVIDER_INSET)..=(rect.bottom() - TAB_DIVIDER_INSET),
                egui::Stroke::new(1.0, theme::BORDER_CONTROL),
            );
            left += TAB_DIVIDER_GAP;
        }
        // 색을 여기서 굽지 않는다 — 갤리에 든 색은 아래 `galley`에 넘기는 색을 덮어써
        // 선택·hover 색이 화면에 나오지 않는다(`list_common`의 같은 함정 주석 참고).
        // 폭이 정해져야 탭 자리가 나오고 그래야 hover를 알 수 있어 색은 나중에 정해진다
        let text = ui.painter().layout_no_wrap(
            label,
            egui::FontId::proportional(TAB_FONT_PX),
            egui::Color32::PLACEHOLDER,
        );
        let width = text.size().x + TAB_PAD_X * 2.0;
        let tab = egui::Rect::from_min_size(
            egui::pos2(left, rect.top()),
            egui::vec2(width, STRIP_HEIGHT),
        );
        left += width;
        let active = match filter {
            Some(filter) => !showing_log && state.filter == filter,
            None => showing_log,
        };
        // id를 **라벨이 아니라 그 배후의 값**으로 잡는다 — 라벨에는 건수가 들어 있어
        // 누르는 사이에 전송이 끝나면 id가 바뀌어 클릭이 씹힌다 (T19 quality 리뷰 M2)
        let key = filter.map(|filter| filter as u8);
        let response = ui.interact(tab, ui.id().with(("dock_tab", key)), egui::Sense::click());
        if active {
            ui.painter().rect_filled(tab, 0.0, theme::SURFACE_BG);
        }
        // 선택된 탭만 흰색이다 — 성공·실패도 예외를 두지 않는다. 상태색(#7FD6A2·#FF8A8A)은
        // 선택 표시로 쓰기엔 옅어 어느 탭을 보고 있는지가 먼저 읽히지 않았다 (2026-08-18 보고)
        let color = if active {
            theme::TEXT_SELECTED
        } else if response.hovered() {
            theme::TEXT
        } else {
            theme::TEXT_MUTED
        };
        ui.painter().galley(
            egui::pos2(tab.left() + TAB_PAD_X, tab.center().y - text.size().y / 2.0),
            text,
            color,
        );
        if response.clicked() {
            match filter {
                Some(filter) => {
                    state.panel = Some(DockPanel::Queue);
                    // **바뀔 때만** 고른 것을 비운다 — 이 대입은 이미 활성인 탭을 다시 눌러도
                    // 실행되므로, 견주지 않으면 같은 탭 재클릭만으로 선택이 사라진다
                    if state.filter != filter {
                        state.filter = filter;
                        state.queue_selection.clear();
                        state.queue_anchor = None;
                    }
                }
                None => state.panel = Some(DockPanel::Log),
            }
        }
    }

    // 우측 아이콘 — 화면에 따라 구성이 다르다 (인벤토리 #33·#34).
    // 넷 다 아이콘뿐이라 **툴팁이 유일한 설명**이다
    let (pause_icon, pause_hint) = if view.queue.is_paused() {
        (ICON_PLAY, crate::i18n::dock_resume())
    } else {
        (ICON_PAUSE, crate::i18n::dock_pause())
    };
    let log_icons = [
        (
            ICON_COPY,
            ICON_FONT_PX,
            Some(DockAction::CopyLog),
            crate::i18n::dock_copy_log(),
        ),
        (
            ICON_COLLAPSE,
            CLOSE_FONT_PX,
            None,
            crate::i18n::dock_collapse(),
        ),
    ];
    let queue_icons = [
        (
            pause_icon,
            ICON_FONT_PX,
            Some(DockAction::TogglePause),
            pause_hint,
        ),
        (
            ICON_CLEAR,
            ICON_FONT_PX,
            Some(DockAction::ClearDone),
            crate::i18n::dock_clear_done(),
        ),
        (
            ICON_COLLAPSE,
            CLOSE_FONT_PX,
            None,
            crate::i18n::dock_collapse(),
        ),
    ];
    let icons: &[(&str, f32, Option<DockAction>, &str)] = if showing_log {
        &log_icons
    } else {
        &queue_icons
    };
    let mut action = None;
    let mut right = rect.right() - STRIP_PAD_RIGHT;
    // 오른쪽 끝부터 거꾸로 놓는다 — 원본의 순서(⏸ ✕ ▼)가 유지된다
    for (glyph, font_px, kind, hint) in icons.iter().rev() {
        let icon = egui::Rect::from_min_size(
            egui::pos2(right - ICON_SIZE, rect.center().y - ICON_SIZE / 2.0),
            egui::vec2(ICON_SIZE, ICON_SIZE),
        );
        right -= ICON_SIZE;
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(icon));
        let clicked = widgets::icon_button_styled(
            &mut child,
            glyph,
            icon.size(),
            theme::MENU_HOT,
            theme::TEXT_MUTED,
            *font_px,
        )
        .on_hover_text(*hint)
        .clicked();
        if clicked {
            match kind {
                Some(kind) => action = Some(*kind),
                // `▼`는 접기다 — 값으로 돌려주지 않고 여기서 닫는다
                None => state.panel = None,
            }
        }
    }
    action
}
