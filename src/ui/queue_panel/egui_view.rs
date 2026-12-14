use super::*;
use eframe::egui;

/// 상태 열의 문구와 색 (인벤토리 #45~#48).
///
/// 실패는 **서버가 준 사유를 그대로** 보인다 — 우리가 다듬으면 사용자가 서버 관리자에게
/// 전할 말이 사라진다
pub fn state_text(item: &TransferItem, retry_limit: u32) -> (String, egui::Color32) {
    // 자동 재시도로 다시 도는 중이면 몇 번째인지 붙인다 (FR-37) — 붙이지 않으면 사용자는
    // 같은 전송이 왜 두 번 도는지 알 수 없다. `attempts`는 **실패한** 횟수이므로
    // 지금 도는 것은 그다음 시도다
    let retry = if item.attempts > 0 && item.state.is_pending() {
        format!(
            " · {}",
            crate::i18n::dynamic::transfer_retrying(item.attempts, retry_limit)
        )
    } else {
        String::new()
    };
    match &item.state {
        TransferState::Wait => (
            format!("{}{retry}", crate::i18n::queue_state_pending()),
            theme::TEXT_MUTED,
        ),
        TransferState::Active { speed, .. } => {
            let speed = if *speed > 0 {
                format!(" · {}", format_speed(*speed))
            } else {
                String::new()
            };
            (
                format!("{}{speed}{retry}", crate::i18n::queue_state_active()),
                theme::ACCENT,
            )
        }
        TransferState::Done => (crate::i18n::queue_state_done().to_owned(), theme::OK_TEXT),
        TransferState::Error { message } => (message.clone(), theme::ERROR),
        // 사용자가 그만둔 것은 실패와 색을 나눈다 — 서버가 거부한 것이 아니라 우리가 멈춘 것이다
        TransferState::Cancelled => (
            crate::i18n::queue_state_cancelled().to_owned(),
            theme::TEXT_MUTED,
        ),
    }
}

/// `이유` 열의 글과 색 — **끝내지 못한 사유만 적는다** (실패 탭).
///
/// 이 열은 실패 탭에만 서므로 다른 상태가 올 일이 없지만, 와도 빈칸이 맞다(사유가 없는 것과
/// 「완료」는 다르다). **취소는 서버가 준 문자열이 없어 우리가 적고**, 서버가 거부한 것과
/// 구별되게 색도 가른다 — 같은 탭에 섞여 있으므로 한눈에 갈려야 한다
pub fn reason_text(state: &TransferState) -> (String, egui::Color32) {
    match state {
        TransferState::Error { message } => (message.clone(), theme::ERROR),
        TransferState::Cancelled => (
            crate::i18n::queue_reason_user_cancelled().to_owned(),
            theme::TEXT_MUTED,
        ),
        _ => (String::new(), theme::ERROR),
    }
}

/// 진행 막대 채움 색 — 상태별로 갈린다 (`:701`)
pub(super) fn bar_color(state: &TransferState) -> egui::Color32 {
    match state {
        TransferState::Error { .. } => theme::ERROR,
        TransferState::Done => theme::OK_BAR,
        _ => theme::ACCENT,
    }
}

/// 연결별 탭의 점 색 — **실패한 연결만 빨강**이고 그 밖(연결 중·연결됨·연결 없음)은 초록이다.
///
/// 원본 `:728`이 `phase === "error"`만 빨강으로 가른다. 연결 객체의 유무로 가르면 실패한
/// 사이트가 초록으로, 정상 종료한 사이트가 빨강으로 뒤집힌다
pub(super) fn site_dot_color(failed: &[SiteId], site: SiteId) -> egui::Color32 {
    if failed.contains(&site) {
        theme::ERROR
    } else {
        theme::OK_DOT
    }
}

/// 클릭 하나가 선택을 어떻게 바꾸는가 — **파일 목록과 같은 규칙**이다
/// (`ui::file_list::select` — `Shift`는 기준점부터 범위, `Ctrl`은 토글, 맨클릭은 단독).
///
/// **상태를 고치지 않고 값을 돌려준다** — 이 모듈은 큐도 도크 상태도 직접 쓰지 않으며,
/// 대입은 `show_queue` 한 자리에서 한다. 기준점을 자리 번호가 아니라 `TransferId`로 드는
/// 이유는 목록이 프레임마다 다시 걸러지기 때문이다(번호로 들면 거르개가 바뀔 때 어긋난다).
pub fn select_rows(
    selection: &HashSet<TransferId>,
    anchor: Option<TransferId>,
    items: &[&TransferItem],
    index: usize,
    modifiers: egui::Modifiers,
) -> (HashSet<TransferId>, Option<TransferId>) {
    let Some(clicked) = items.get(index).map(|item| item.id) else {
        return (selection.clone(), anchor);
    };
    // 기준점이 지금 목록에 없으면 범위를 지을 수 없다 — 단독 선택으로 떨어진다
    let anchor_index = anchor.and_then(|id| items.iter().position(|item| item.id == id));
    if modifiers.shift
        && let Some(from) = anchor_index
    {
        let (lo, hi) = if from <= index {
            (from, index)
        } else {
            (index, from)
        };
        // **기준점은 그대로 둔다** — 파일 목록과 같게, 범위를 늘렸다 줄였다 할 수 있어야 한다
        return (items[lo..=hi].iter().map(|item| item.id).collect(), anchor);
    }
    let mut next = selection.clone();
    if modifiers.ctrl {
        if !next.remove(&clicked) {
            next.insert(clicked);
        }
    } else {
        next.clear();
        next.insert(clicked);
    }
    (next, Some(clicked))
}

/// 큐 표를 그린다 (인벤토리 #35~#48)
pub fn show_queue(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    state: &mut DockState,
    view: &DockView<'_>,
    sites: &SiteStore,
    today: Option<LocalTime>,
    retry_limit: u32,
) -> Option<QueueAction> {
    let site_row = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), SITE_ROW_HEIGHT));
    show_site_tabs(ui, site_row, state, view, sites, true);

    let header = egui::Rect::from_min_size(
        egui::pos2(rect.left(), site_row.bottom()),
        egui::vec2(rect.width(), HEADER_HEIGHT),
    );
    // **열 구성은 지금 고른 탭이 정한다** (FR-36) — `DockState`가 이미 그 값을 들고 있어
    // 화면이 따로 탭 종류를 알 필요가 없다.
    // **`columns_for`가 아니라 `visible`을 쓴다** — 사용자가 끈 열과 바꾼 차례가 여기 반영된다
    let filter = state.filter;
    let kinds = state.columns.visible(filter);
    let widths = state.columns.effective(filter, rect.width());
    let guide_x = show_header(ui, header, &kinds, &widths, &mut state.columns, filter);

    let body = egui::Rect::from_min_max(
        egui::pos2(rect.left(), header.bottom()),
        egui::pos2(rect.right(), rect.bottom()),
    );
    // 가이드 선은 행을 다 그린 뒤에 긋는다 (`show_header` 주석) — 빈 목록 갈래에서도 그어야
    // 끌던 손이 허공에 뜨지 않으므로, 그리는 자리를 닫는 헬퍼로 둔다
    let draw_guide = |ui: &egui::Ui, bottom: f32| {
        if let Some(x) = guide_x {
            ui.painter().vline(
                x,
                header.top()..=bottom,
                egui::Stroke::new(1.0, theme::ACCENT),
            );
        }
    };
    let items = visible_items(view.queue, state.filter, state.site);
    // **죄기는 빈 목록 갈래보다 앞이다** — 뒤에 두면 목록이 통째로 빈 프레임에 돌지 않아
    // 고른 번호가 사라진 항목을 가리킨 채 남는다
    let (kept, anchor) = prune_selection(&state.queue_selection, state.queue_anchor, &items);
    state.queue_selection = kept;
    state.queue_anchor = anchor;
    // 보일 것이 없으면 그 사실을 적는다 (2026-08-16 검토) — 머리글만 남은 표는
    // 아직 아무것도 안 한 것인지 거른 결과가 없는 것인지 알려 주지 않는다
    if items.is_empty() {
        ui.painter().text(
            egui::pos2(body.center().x, body.top() + EMPTY_HINT_TOP),
            egui::Align2::CENTER_TOP,
            crate::i18n::queue_empty(),
            egui::FontId::proportional(FONT_PX),
            theme::TEXT_MUTED,
        );
        draw_guide(ui, body.bottom());
        return None;
    }
    // `전체 다시 시도`를 낼지 — 보이는 목록 전체를 본다(화면 밖 행도 대상이므로
    // 그려지는 범위가 아니라 거른 목록 전량에서 판정한다). **취소분도 대상이다** —
    // `retry`가 그것을 되살리므로 취소만 있는 목록에서도 눌러 일이 일어난다
    let has_retryable_in_view = items.iter().any(|item| item.state.is_retryable());
    let row_ctx = RowContext {
        kinds: &kinds,
        widths: &widths,
        sites,
        selection: &state.queue_selection,
        items: &items,
        today,
        has_retryable_in_view,
        retry_limit,
    };
    let mut action = None;
    let mut click = None;
    let mut secondary_on = None;
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(body)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    child.set_clip_rect(body);
    // 1만 건에서도 보이는 만큼만 그린다 (plan Edge Case)
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show_rows(&mut child, ROW_HEIGHT, items.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for index in range {
                if let Some(item) = items.get(index) {
                    let outcome = show_row(ui, item, index, &row_ctx);
                    if let Some(picked) = outcome.action {
                        action = Some(picked);
                    }
                    if let Some(picked) = outcome.click {
                        click = Some(picked);
                    }
                    if let Some(picked) = outcome.secondary_on {
                        secondary_on = Some(picked);
                    }
                }
            }
        });
    // **고른 것을 바꾸는 자리는 여기 하나다** — 행은 관측만 하고 값으로 올린다.
    // 선택 밖의 행을 우클릭하면 그 행을 단독 선택한다 (파일 목록과 같은 규칙 —
    // `ui::list_details`).
    //
    // **메뉴는 이 대입을 기다리지 않는다** — `context_menu`는 우클릭한 그 프레임에 바로
    // 그려지는데 이 대입은 행을 다 그린 뒤에 오므로, 그 프레임의 메뉴는 옛 선택을 보게 된다.
    // 그래서 행이 `effective_selection`으로 그 프레임의 대상을 국소로 계산한다
    if let Some(index) = secondary_on
        && let Some(item) = items.get(index)
        && !state.queue_selection.contains(&item.id)
    {
        state.queue_selection = std::iter::once(item.id).collect();
        state.queue_anchor = Some(item.id);
    }
    if let Some((index, modifiers)) = click {
        let (next, anchor) = select_rows(
            &state.queue_selection,
            state.queue_anchor,
            &items,
            index,
            modifiers,
        );
        state.queue_selection = next;
        state.queue_anchor = anchor;
    }
    draw_guide(ui, body.bottom());
    action
}

/// 연결별 탭 한 줄 (인벤토리 #35·#36) — **큐와 로그가 함께 쓴다**(도크에 줄은 하나다).
///
/// `show_counts`가 꺼지면 이름만 적는다 — 로그 화면에는 셀 대상이 없어 `(N)`이 붙으면
/// 그 수가 무엇의 개수인지 알 수 없다 (2026-08-18 사용자 결정)
pub fn show_site_tabs(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    state: &mut DockState,
    view: &DockView<'_>,
    sites: &SiteStore,
    show_counts: bool,
) {
    ui.painter().rect_filled(rect, 0.0, theme::SURFACE_BG);
    ui.painter().line_segment(
        [
            egui::pos2(rect.left(), rect.bottom() - 0.5),
            egui::pos2(rect.right(), rect.bottom() - 0.5),
        ],
        egui::Stroke::new(1.0, theme::BORDER_SUBTLE),
    );

    // `전체` 다음에 **큐에 항목이 있거나 지금 연결된** 사이트들이 온다.
    // 원본은 큐에서만 이름을 모으지만(`:722`), 그러면 연결만 하고 아직 아무것도 옮기지 않은
    // 서버가 탭에 없어 고를 수 없다 (2026-08-05 사용자 보고)
    // **멤버십과 건수를 따로 센다** — 멤버십까지 거르면 그 거르개에 항목이 없는 서버가
    // 탭에서 사라져, `성공` 탭에서 실패만 있는 서버를 고를 수 없게 된다
    let members = view.queue.counts_by_site(QueueFilter::All);
    let counts = view.queue.counts_by_site(state.filter);
    let mut order: Vec<SiteId> = sites
        .sites()
        .iter()
        .map(|record| record.id)
        .filter(|id| members.contains_key(id) || view.connected.contains(id))
        .collect();
    // 저장소에 없는 사이트의 항목도 빠뜨리지 않는다(지운 사이트의 잔여 전송)
    let mut extra: Vec<SiteId> = members
        .keys()
        .copied()
        .chain(view.connected.iter().copied())
        .filter(|id| !order.contains(id))
        .collect();
    extra.dedup();
    extra.sort();
    order.append(&mut extra);

    let mut left = rect.left() + SITE_ROW_PAD_X;
    // 건수는 지금 고른 거르개를 따른다 — `전체` 탭도 큐 전량이 아니라 그 거르개의 수다
    let label_with_count = |name: &str, count: usize| {
        if show_counts {
            format!("{name} ({count})")
        } else {
            name.to_owned()
        }
    };
    let all_label = label_with_count(
        crate::i18n::queue_filter_all(),
        view.queue.count(state.filter),
    );
    let tabs: Vec<(Option<SiteId>, String)> = std::iter::once((None, all_label))
        .chain(order.into_iter().map(|id| {
            let name = sites
                .get(id)
                .map(|record| record.name.clone())
                .unwrap_or_else(|| crate::i18n::dynamic::queue_site_fallback(id.0));
            (
                Some(id),
                label_with_count(&name, *counts.get(&id).unwrap_or(&0)),
            )
        }))
        .collect();

    for (site, label) in tabs {
        // 색은 굽지 않고 그릴 때 정한다 — 구워 두면 아래 `galley`의 색이 무시된다
        // (도크 탭과 같은 함정. `list_common`의 주석 참고)
        let text = ui.painter().layout_no_wrap(
            label,
            egui::FontId::proportional(FONT_PX),
            egui::Color32::PLACEHOLDER,
        );
        // `전체`는 점이 없다 (인벤토리 #35) — 그만큼 폭도 줄어든다
        let dot_width = if site.is_some() {
            SITE_DOT + SITE_TAB_INNER_GAP
        } else {
            0.0
        };
        let width = SITE_TAB_PAD_X * 2.0 + dot_width + text.size().x;
        let tab = egui::Rect::from_min_size(
            egui::pos2(left, rect.top()),
            egui::vec2(width, SITE_ROW_HEIGHT),
        );
        left += width + SITE_TAB_GAP;
        let active = state.site == site;
        let response = ui.interact(
            tab,
            ui.id().with(("queue_site", site.map(|id| id.0))),
            egui::Sense::click(),
        );
        if active {
            ui.painter().rect_filled(tab, 0.0, theme::HEADER_BG);
            ui.painter().rect_filled(
                egui::Rect::from_min_size(
                    egui::pos2(tab.left(), tab.bottom() - SITE_TAB_EDGE),
                    egui::vec2(tab.width(), SITE_TAB_EDGE),
                ),
                0.0,
                theme::ACCENT,
            );
        }
        let mut text_left = tab.left() + SITE_TAB_PAD_X;
        if let Some(id) = site {
            ui.painter().circle_filled(
                egui::pos2(text_left + SITE_DOT / 2.0, tab.center().y),
                SITE_DOT / 2.0,
                site_dot_color(view.failed, id),
            );
            text_left += SITE_DOT + SITE_TAB_INNER_GAP;
        }
        ui.painter().galley(
            egui::pos2(text_left, tab.center().y - text.size().y / 2.0),
            text,
            if active {
                theme::TEXT_SELECTED
            } else if response.hovered() {
                theme::TEXT
            } else {
                theme::TEXT_MUTED
            },
        );
        if response.clicked() && state.site != site {
            // 도크 탭과 같은 규칙 — **바뀔 때만** 비운다. 보이는 목록이 통째로 갈리므로
            // 고른 것을 남겨 둘 뜻이 없다
            state.site = site;
            state.queue_selection.clear();
            state.queue_anchor = None;
        }
    }
}

/// 머리글 (인벤토리 #37~#43) — 열 경계에 구분선을 긋고 그 위에서 폭을 조절한다.
///
/// 돌려주는 값은 **지금 끌고 있는 경계의 x**다. 그 선은 여기서 긋지 않는다 —
/// 머리글이 본문 행보다 먼저 그려져 행 배경(`ROW_HOT`·얼룩)이 같은 레이어에서 덮어 버린다.
/// 호출부가 행을 다 그린 뒤에 긋는다
pub(super) fn show_header(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    kinds: &[QueueColumnKind],
    widths: &[f32],
    columns: &mut QueueColumns,
    filter: QueueFilter,
) -> Option<f32> {
    ui.painter().rect_filled(rect, 0.0, theme::HEADER_BG);

    // 각 열의 왼쪽 끝 — 차례 드래그가 「어느 열 위인가」를 재는 데 쓴다
    let mut offsets = Vec::with_capacity(kinds.len());
    let mut left = rect.left();
    for index in 0..kinds.len() {
        offsets.push(left);
        left += widths.get(index).copied().unwrap_or_default();
    }

    // 이번 프레임에 **놓인** 열 — 고리를 다 돈 뒤에 반영한다(고리 안에서 차례를 바꾸면
    // 이미 계산해 둔 `widths`·`offsets`와 어긋난 채로 나머지 열을 그리게 된다).
    //
    // **열 메뉴의 끄고 켜기는 이 규칙 밖이다** — `queue_column_menu_popup`이 고른 즉시
    // `columns`를 고친다. 그래도 안전한 이유는 이번 프레임이 쓰는 `kinds`·`widths`가 이미
    // 떠 온 지역 사본이라 화면이 갈리지 않고, 바뀐 결과는 다음 프레임이 받기 때문이다
    let mut dropped: Option<(usize, usize)> = None;
    let mut reorder_guide = None;
    for (slot, kind) in kinds.iter().enumerate() {
        let width = widths.get(slot).copied().unwrap_or_default();
        let cell = egui::Rect::from_min_size(
            egui::pos2(offsets[slot], rect.top()),
            egui::vec2(width, rect.height()),
        );
        // **`click_and_drag`인 이유**(D5): 머리글 가운데를 끌면 열 차례가 바뀐다. 경계 근처는
        // 아래에서 **더 나중에** 등록하는 폭 조절 핸들이 가져가므로 둘이 겹치지 않는다
        let resp = ui.interact(
            cell,
            ui.id().with(("queue_head", kind.as_key())),
            egui::Sense::click_and_drag(),
        );
        // 열이 하나뿐이면 옮길 자리가 없다
        if kinds.len() > 1
            && (resp.dragged() || resp.drag_stopped())
            && let Some(pointer) = ui.ctx().pointer_interact_pos()
            && let Some(target) = slot_at_x(&offsets, widths, pointer.x)
            && target != slot
        {
            // 왼쪽으로 끌면 그 열의 왼쪽 경계에, 오른쪽으로 끌면 오른쪽 경계에 놓인다
            reorder_guide = Some(if target < slot {
                offsets[target]
            } else {
                offsets[target] + widths.get(target).copied().unwrap_or_default()
            });
            if resp.drag_stopped() {
                dropped = Some((slot, target));
            }
        }
        queue_column_menu_popup(&resp, columns, filter);
        ui.painter().text(
            egui::pos2(offsets[slot] + CELL_PAD_X, rect.center().y),
            egui::Align2::LEFT_CENTER,
            kind.header(),
            egui::FontId::proportional(FONT_PX),
            theme::HEADER_TEXT,
        );
    }

    if let Some((from, to)) = dropped {
        columns.reorder(filter, from, to);
    }

    // 평소에도 경계가 보여야 어디를 잡을지 알 수 있다 (2026-08-18 사용자 보고).
    // 마지막 열의 오른쪽 끝에는 긋지 않는다 — 그것은 표 바깥 경계다.
    // **머리글 셀보다 나중에 등록한다** — egui는 겹칠 때 나중 위젯을 위로 보므로,
    // 경계 위에서 누른 것이 차례 드래그로 새지 않는다 (D5)
    let mut boundary = rect.left();
    let mut dragging = None;
    for (slot, width) in widths
        .iter()
        .take(widths.len().saturating_sub(1))
        .enumerate()
    {
        boundary += width;
        ui.painter().vline(
            boundary,
            rect.top()..=rect.bottom(),
            egui::Stroke::new(1.0, theme::BORDER_SUBTLE),
        );
        let handle = egui::Rect::from_min_size(
            egui::pos2(boundary - HANDLE_WIDTH / 2.0, rect.top()),
            egui::vec2(HANDLE_WIDTH, rect.height()),
        );
        let response = ui.interact(
            handle,
            ui.id().with(("queue_col_handle", slot)),
            egui::Sense::click_and_drag(),
        );
        if response.hovered() || response.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        if response.dragged() {
            columns.apply_drag(filter, slot, response.drag_delta().x);
            dragging = Some(boundary);
        }
    }
    // 차례를 바꾸는 중이면 놓일 자리에 선을 긋는다 — 폭 조절 가이드와 색이 같아도
    // 둘이 동시에 서는 일은 없다(경계를 잡으면 차례 드래그가 서지 않는다)
    if let Some(x) = reorder_guide {
        ui.painter().vline(
            x,
            rect.top()..=rect.bottom(),
            egui::Stroke::new(widgets::INSERT_LINE_HEIGHT, theme::ACCENT),
        );
    }
    dragging
}

/// 머리글 우클릭 — 열을 끄고 켠다 (FR-36).
///
/// 고른 열은 그 자리에서 반영한다 — `list_details`가 결과를 `DetailsOutcome`으로 올려
/// 보내는 것과 달리, 큐 표는 열 상태(`QueueColumns`)를 이미 손에 쥐고 있어 거쳐 갈
/// 이유가 없다
pub(super) fn queue_column_menu_popup(
    response: &egui::Response,
    columns: &mut QueueColumns,
    filter: QueueFilter,
) {
    let mut toggled = None;
    // **`visible`이 아니라 `columns_for`(그 탭의 전체 열)를 넘긴다 — 이 기능의 급소다.**
    // 보이는 것만 넘기면 끈 열이 메뉴에서 사라져 **다시 켤 길이 없어지고**, 그 상태가 세션에
    // 저장되므로 재시작해도 돌아오지 않는다(2026-09-07 완료 리뷰가 실제로 그 결함을 잡았다).
    // 파일 목록 쪽 열 메뉴도 같은 이유로 `ALL_COLUMNS` 전체를 돈다.
    //
    // **이 한 줄에는 시험이 없다** — 팝업은 우클릭이 있어야 열려 egui 시험에서 재현할 수
    // 없다(대장 등재). 여기를 고칠 때는 눈으로 확인한다
    let kinds = columns_for(filter);
    let hidden = columns.hidden_kinds(filter);
    egui::Popup::context_menu(response).show(|ui| {
        theme::menu_style(ui);
        crate::ui::menu::queue_column_menu_items(ui, kinds, &hidden, &mut toggled);
    });
    if let Some(kind) = toggled {
        columns.toggle(filter, kind);
    }
}

/// 항목 한 줄
/// 한 칸을 그린다 — **열 종류가 무엇을 적을지 정한다** (FR-36).
///
/// 자리 번호로 갈랐다면 탭마다 같은 번호가 다른 열을 가리켜, 성공 탭의 여섯째 칸에
/// 진행 막대가 그려지는 식으로 어긋난다
pub(super) fn draw_cell(
    ui: &mut egui::Ui,
    kind: QueueColumnKind,
    at: egui::Rect,
    item: &TransferItem,
    sites: &SiteStore,
    today: Option<LocalTime>,
    retry_limit: u32,
) {
    /// 길면 끝을 줄여 그린다 (plan Edge Case) — 경로·사유가 칸을 넘는 것이 흔하다
    fn elided(ui: &egui::Ui, at: egui::Rect, text: String, color: egui::Color32) {
        // 색을 갤리에 구워 넣는다 — 그리면서 넘기는 색은 갤리가 기본색이면 무시된다(T20 리뷰)
        let galley = elided_galley_colored(
            ui.painter(),
            text,
            egui::FontId::proportional(FONT_PX),
            at.width(),
            color,
        );
        ui.painter().galley(
            egui::pos2(at.left(), at.center().y - galley.size().y / 2.0),
            galley,
            color,
        );
    }

    match kind {
        QueueColumnKind::Direction => {
            let (glyph, glyph_color) = widgets::direction_mark(item.direction);
            ui.painter().text(
                egui::pos2(at.left(), at.center().y),
                egui::Align2::LEFT_CENTER,
                glyph,
                egui::FontId::proportional(FONT_PX),
                glyph_color,
            );
        }
        QueueColumnKind::Local => elided(
            ui,
            at,
            item.local.to_string_lossy().into_owned(),
            theme::HEADER_TEXT,
        ),
        QueueColumnKind::Remote => {
            elided(ui, at, item.remote.as_str().to_owned(), theme::HEADER_TEXT)
        }
        QueueColumnKind::Server => elided(
            ui,
            at,
            sites
                .get(item.site)
                .map(|record| record.name.clone())
                .unwrap_or_else(|| crate::i18n::dynamic::queue_site_fallback(item.site.0)),
            theme::TEXT_MUTED,
        ),
        QueueColumnKind::Size => {
            ui.painter().text(
                egui::pos2(at.left(), at.center().y),
                egui::Align2::LEFT_CENTER,
                format_size(item.size),
                egui::FontId::proportional(FONT_PX),
                theme::TEXT,
            );
        }
        QueueColumnKind::Progress => {
            let mut bar_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(egui::Rect::from_min_size(
                        egui::pos2(at.left(), at.center().y - BAR_HEIGHT / 2.0),
                        egui::vec2(BAR_WIDTH, BAR_HEIGHT),
                    ))
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
            );
            widgets::progress_bar(
                &mut bar_ui,
                egui::vec2(BAR_WIDTH, BAR_HEIGHT),
                item.progress(),
                bar_color(&item.state),
            );
        }
        QueueColumnKind::State => {
            let (text, color) = state_text(item, retry_limit);
            elided(ui, at, text, color);
        }
        QueueColumnKind::Time => {
            // 지금 시각을 모르면(시계를 읽지 못했다) 오늘 여부를 가릴 수 없다 —
            // 그때는 날짜를 늘 붙이는 쪽이 안전하다(없는 날짜를 지어내지 않는다)
            let today = today.unwrap_or(LocalTime {
                year: 0,
                month: 0,
                day: 0,
                hour: 0,
                minute: 0,
                second: 0,
            });
            elided(
                ui,
                at,
                format_time_range(item.started_at, item.finished_at, today),
                theme::TEXT_MUTED,
            );
        }
        QueueColumnKind::Reason => {
            let (text, color) = reason_text(&item.state);
            elided(ui, at, text, color);
        }
    }
}

/// 한 행이 이번 프레임에 **관측한 것** — 상태를 고치지 않고 값으로 올린다.
///
/// 셋을 한 값에 담는 이유: 대입이 `show_queue` 한 자리에서만 일어나야 하는데(그래야 클릭·
/// 우클릭·메뉴가 서로 다른 순서로 상태를 건드리지 않는다), 반환을 나누면 호출부가 세 갈래를
/// 따로 엮게 된다. 선례는 `ui::list_details`의 `outcome.select_request`·`outcome.action`이다
#[derive(Debug, Default)]
pub(super) struct RowOutcome {
    /// 왼쪽 버튼으로 누른 자리와 그때의 보조키 — `select_rows`가 받는다
    click: Option<(usize, egui::Modifiers)>,
    /// 오른쪽 버튼으로 누른 자리 — 선택 밖이면 그 행을 단독 선택한다 (파일 목록과 같은 규칙)
    secondary_on: Option<usize>,
    /// 메뉴에서 고른 조작
    action: Option<QueueAction>,
}

pub(super) fn show_row(
    ui: &mut egui::Ui,
    item: &TransferItem,
    index: usize,
    ctx: &RowContext<'_>,
) -> RowOutcome {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), ROW_HEIGHT),
        egui::Sense::click(),
    );
    // 칠하는 차례는 파일 목록과 같다 (`ui::list_details`) — 얼룩 → 선택 → hover이고
    // **선택이 hover를 이긴다**. 색도 그쪽과 같은 것을 쓴다(고른 행이 화면마다 다르면 안 된다)
    if ctx.selection.contains(&item.id) {
        ui.painter()
            .rect_filled(rect, 0.0, ui.visuals().selection.bg_fill);
    } else if response.hovered() {
        ui.painter().rect_filled(rect, 0.0, theme::ROW_HOT);
    } else if stripe(index) {
        ui.painter().rect_filled(rect, 0.0, theme::HEADER_BG);
    }

    let mut left = rect.left();
    for (slot, kind) in ctx.kinds.iter().enumerate() {
        let width = ctx.widths.get(slot).copied().unwrap_or_default();
        let at = egui::Rect::from_min_size(
            egui::pos2(left + CELL_PAD_X, rect.top()),
            egui::vec2((width - CELL_PAD_X * 2.0).max(0.0), rect.height()),
        );
        left += width;
        draw_cell(ui, *kind, at, item, ctx.sites, ctx.today, ctx.retry_limit);
    }

    let mut outcome = RowOutcome::default();
    if response.clicked() {
        outcome.click = Some((index, ui.input(|i| i.modifiers)));
    }
    if response.secondary_clicked() {
        outcome.secondary_on = Some(index);
    }

    // 항목을 다시 걸거나 지우는 길 — 디자인에 진입점이 없어 우클릭으로 둔다.
    // **대상은 고른 것 전부다** — 선택 밖의 행이면 그 행 하나다
    let mut action = None;
    response.context_menu(|ui| {
        theme::menu_style(ui);
        // **대상 계산은 메뉴가 열린 이 안에서만 돈다** — 밖에 두면 보이는 행마다 매 프레임
        // 목록을 훑게 되어, 수천 건을 골라 둔 채 스크롤하면 그리기가 밀린다
        let targets = effective_selection(ctx.selection, item, ctx.items);
        let ids: Vec<TransferId> = targets.iter().map(|item| item.id).collect();
        let states: Vec<TransferState> = targets.iter().map(|item| item.state.clone()).collect();
        for entry in row_menu_items(&states, ctx.has_retryable_in_view) {
            let (label, picked) = match entry {
                RowMenuItem::Retry => (crate::i18n::queue_retry(), QueueAction::Retry(ids.clone())),
                RowMenuItem::RetryAll => (crate::i18n::queue_retry_all(), QueueAction::RetryAll),
                RowMenuItem::Cancel => (
                    crate::i18n::queue_cancel(),
                    QueueAction::Cancel(ids.clone()),
                ),
                RowMenuItem::Remove => (
                    crate::i18n::queue_remove(),
                    QueueAction::Remove(ids.clone()),
                ),
                RowMenuItem::RemoveAll => (crate::i18n::queue_remove_all(), QueueAction::RemoveAll),
            };
            if ui.button(label).clicked() {
                action = Some(picked);
                ui.close();
            }
        }
    });
    outcome.action = action;
    outcome
}
