use super::*;
use eframe::egui;

/// 자세히 보기를 그린다.
///
/// 헤더와 행을 **하나의 `ScrollArea::both()` 안에** 넣는다 — 따로 두면 가로 스크롤 시
/// 머리글과 본문의 x가 어긋난다. 대신 세로 스크롤에서도 머리글이 함께 올라간다
/// (세로만 고정하려면 두 영역의 오프셋을 수동 동기화해야 해 이번 범위 밖 — plan Deferred)
pub fn show<R: ListRow>(
    ui: &mut egui::Ui,
    input: DetailsInput<'_, R>,
    icons: &mut IconCache,
    textures: &mut IconTextures,
    sizes: &mut DirSizes<'_>,
) -> DetailsOutcome {
    let mut outcome = DetailsOutcome::default();
    let himl = icons.himl();
    let ctx = ui.ctx().clone();
    let row_count = input.entries.len();
    let DetailsInput {
        dir,
        show_extensions,
        entries,
        type_names,
        icon_indices,
        selection,
        mut rename,
        cut_marks,
        sort_key,
        ascending,
        columns,
        is_remote,
        column_flags,
        local_paths,
        scroll_to,
        compare,
    } = input;
    // 보일 열은 패널 종류와 토글로 정해진다 — 로컬 패널에는 권한·소유자가 아예 없다
    let visible = columns.visible(is_remote, column_flags);

    let mut scroll = egui::ScrollArea::both().auto_shrink([false, false]);
    if let Some(index) = scroll_to {
        // 그 행을 위에서 몇 줄 아래에 둔다 — 맨 위에 붙이면 머리글 바로 밑이라 눈에 덜 띈다
        let rows_above = 3.0;
        let offset = (index as f32 - rows_above).max(0.0) * ROW_HEIGHT;
        scroll = scroll.vertical_scroll_offset(offset);
    }
    let output = scroll.show_viewport(ui, |ui, viewport| {
        // 뷰포트 폭은 **스크롤 영역 안에서** 잰다 — 바깥의 `available_width`는 세로 스크롤 막대
        // 폭을 빼지 않아, 그만큼 마지막 열이 넓어져 늘 가로 스크롤이 생긴다
        let widths = columns.effective(&visible, viewport.width());
        let offsets = x_offsets(&widths);
        let content_width = widths.iter().sum::<f32>();
        let content_height = HEADER_HEIGHT + row_count as f32 * ROW_HEIGHT;
        // 콘텐츠 전체를 한 번에 잡는다 — 스크롤 막대의 범위가 이 크기에서 나온다
        let (_, content) =
            ui.allocate_space(egui::vec2(content_width, content_height.max(HEADER_HEIGHT)));
        let (left, top) = (content.left(), content.top());

        show_header(
            ui,
            HeaderInput {
                columns,
                visible: &visible,
                widths: &widths,
                offsets: &offsets,
                left,
                top,
                sort_key,
                ascending,
                is_remote,
                column_flags,
            },
            &mut outcome,
        );

        // 보이는 행만 그린다(가상 스크롤) — 헤더가 차지한 높이를 뺀 뒤 행 높이로 나눈다
        let first = ((viewport.top() - HEADER_HEIGHT) / ROW_HEIGHT)
            .floor()
            .max(0.0) as usize;
        let last =
            (((viewport.bottom() - HEADER_HEIGHT) / ROW_HEIGHT).ceil() as usize + 1).min(row_count);
        // 이름 칸의 자리 — 편집 입력칸을 얹는 데 쓴다. 보이는 행과 화면 밖으로 밀린
        // 편집 행이 **같은 계산**을 써야 스크롤 중에 입력칸이 튀지 않는다
        let name_slot = visible.iter().position(|kind| *kind == ColumnKind::Name);
        let name_cell_rect = |index: usize| -> Option<egui::Rect> {
            let slot = name_slot?;
            let width = widths[slot] - NAME_X - CELL_PAD;
            if width <= 0.0 {
                return None;
            }
            let row_top = top + HEADER_HEIGHT + index as f32 * ROW_HEIGHT;
            Some(egui::Rect::from_min_size(
                egui::pos2(left + offsets[slot] + NAME_X, row_top + EDIT_INSET_Y),
                egui::vec2(width, ROW_HEIGHT - EDIT_INSET_Y * 2.0),
            ))
        };
        let font = egui::TextStyle::Body.resolve(ui.style());
        let mut editor_drawn = false;
        let stripe = ui.visuals().faint_bg_color;
        let hover_bg = ui.visuals().widgets.hovered.bg_fill;
        let sel_bg = ui.visuals().selection.bg_fill;
        for index in first..last {
            let row_top = top + HEADER_HEIGHT + index as f32 * ROW_HEIGHT;
            let rect = egui::Rect::from_min_size(
                egui::pos2(left, row_top),
                egui::vec2(content_width, ROW_HEIGHT),
            );
            let resp = ui.interact(
                rect,
                ui.id().with(("row", index)),
                egui::Sense::click_and_drag(),
            );
            if resp.drag_started() {
                outcome.drag_started = Some(index);
            }
            if resp.clicked() {
                outcome.select_request =
                    Some((index, crate::ui::egui_view::mods(ui.input(|i| i.modifiers))));
            }
            // **세 번째 클릭까지 열기로 본다** — egui는 앞선 클릭에서 0.6초
            // (`max_double_click_delay`의 두 배) 안에 든 더블클릭을 트리플클릭으로 세고,
            // 그때는 `double_clicked()`가 서지 않는다(egui `input_state`의 클릭 수 계산).
            // 메뉴 항목을 고른 직후처럼 바로 앞에 클릭이 있으면 이어지는 더블클릭이 죽는다.
            // 파일 목록에 트리플클릭으로 하는 일은 따로 없어 둘을 같이 받아도 겹치지 않는다
            if resp.double_clicked() || resp.triple_clicked() {
                outcome.action = FileListAction::Open(index);
            }
            if resp.secondary_clicked()
                && let Some(pos) = resp.interact_pointer_pos()
            {
                // 선택되지 않은 행을 우클릭하면 그 행을 단독 선택한 뒤 메뉴를 연다
                if !selection.contains(&index) {
                    outcome.select_request = Some((index, crate::ui::geom::Modifiers::NONE));
                }
                outcome.action = FileListAction::Context {
                    index: Some(index),
                    pos: crate::ui::egui_view::point(pos),
                };
            }
            if !ui.is_rect_visible(rect) {
                continue;
            }

            let painter = ui.painter();
            if index % 2 == 1 {
                painter.rect_filled(rect, 0.0, stripe);
            }
            // 비교 표시는 선택·hover 아래에 깐다 — 골라도 어느 쪽이었는지 비친다 (FR-79)
            if let Some(mark) = compare.get(index).copied().flatten() {
                painter.rect_filled(rect, 0.0, theme::compare_fill(mark));
            }
            if selection.contains(&index) {
                painter.rect_filled(rect, 0.0, sel_bg);
            } else if resp.hovered() {
                painter.rect_filled(rect, 0.0, hover_bg);
            }

            let entry = &entries[index];
            let y = rect.center().y;
            // 숨김·시스템 항목은 아이콘과 글자를 함께 흐리게 그린다 (FR-13 — 탐색기와 같은 표시)
            let dimmed = entry.is_dimmed();
            // 잘라내기로 담긴 항목도 흐리게 (FR-64). **표시가 하나도 없으면 경로를 짓지
            // 않는다** — 그 문자열 만들기가 보이는 행마다 붙는데 대부분의 프레임에서 헛일이다
            let cut =
                local_paths && !cut_marks.is_empty() && cut_marks.contains(&entry.path_in(dir));
            let text_color =
                cut_text_color(cut).unwrap_or_else(|| dim_if_hidden(theme::TEXT, dimmed));
            let editing = rename.as_ref().is_some_and(|edit| edit.index == index);
            // 보이는 행에 한해 아이콘 인덱스를 조회한다 — 규칙은 격자 보기와 같다
            let icon_index = crate::ui::list_grid::resolve_icon(
                dir,
                entry,
                index,
                icon_indices,
                icons,
                local_paths,
            );
            if let Some(tex) = textures.get(&ctx, himl, icon_index) {
                let icon_rect = egui::Rect::from_min_size(
                    egui::pos2(left + ICON_X, y - ICON_SIZE / 2.0),
                    egui::vec2(ICON_SIZE, ICON_SIZE),
                );
                // painter를 다시 얻는다 — textures가 ui를 빌리는 사이 앞의 painter가 무효화된다
                ui.painter().image(
                    tex.id(),
                    icon_rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    cut_icon_tint(cut)
                        .unwrap_or_else(|| dim_if_hidden(egui::Color32::WHITE, dimmed)),
                );
            }

            let painter = ui.painter();
            for (slot, kind) in visible.iter().enumerate() {
                // 편집 중인 행의 이름은 그리지 않는다 — 그 자리에 입력칸이 놓인다
                if editing && *kind == ColumnKind::Name {
                    continue;
                }
                // 로컬 폴더의 크기는 워커가 잰 값이다 (FR-71) — 모르면 빈칸으로 두고 요청에 담는다
                let text = if *kind == ColumnKind::Size
                    && local_paths
                    && entry.is_dir()
                    && !entry.is_parent()
                {
                    folder_size_text(entry.path_in(dir), sizes)
                } else {
                    cell_text(entry, &type_names[index], *kind, show_extensions)
                };
                // 이름 열만 아이콘 자리를 비켜 시작한다
                let leading = if *kind == ColumnKind::Name {
                    NAME_X
                } else {
                    CELL_PAD
                };
                let x = left + offsets[slot] + leading;
                let width = widths[slot] - leading - CELL_PAD;
                if text.is_empty() || width <= 0.0 {
                    continue;
                }
                let galley = elided_galley_colored(painter, text, font.clone(), width, text_color);
                painter.galley(egui::pos2(x, y - galley.size().y / 2.0), galley, text_color);
            }

            // 이름 칸 자리에 입력칸을 얹는다 — 행 배경·아이콘을 다 그린 뒤라 위에 놓인다
            if editing
                && let Some(edit_rect) = name_cell_rect(index)
                && let Some(edit) = rename.as_mut()
            {
                editor_drawn = true;
                if let Some(end) = rename_editor(ui, edit_rect, edit) {
                    outcome.rename_end = Some(end);
                }
            }
        }

        // 편집 중인 행이 화면 밖으로 밀려도 입력칸을 계속 놓는다 — 위젯을 그리지 않으면
        // egui가 포커스를 거두고 그것이 취소로 처리돼, 스크롤 한 번에 고치던 이름이
        // 사라진다(탐색기는 유지한다). 스크롤 영역 밖이라 잘려 보이지 않는다
        if !editor_drawn
            && let Some(edit) = rename.as_mut()
            && edit.index < row_count
            && let Some(edit_rect) = name_cell_rect(edit.index)
            && let Some(end) = rename_editor(ui, edit_rect, edit)
        {
            outcome.rename_end = Some(end);
        }
        // 끄는 동안의 강조선 — 행 배경보다 **나중에** 그어야 끊기지 않는다
        if let Some(x) = outcome.resize_guide_x {
            ui.painter().vline(
                x,
                top..=content.bottom(),
                egui::Stroke::new(1.0, theme::ACCENT),
            );
        }
        // 열을 옮기는 중이면 놓일 자리를 같은 방식으로 보인다 — 표시가 없으면 어디에
        // 놓이는지 알 수 없다. 폭 조절선보다 굵게 그어 둘을 구분한다
        if let Some(x) = outcome.reorder_guide_x {
            ui.painter().vline(
                x,
                top..=content.bottom(),
                egui::Stroke::new(2.0, theme::ACCENT),
            );
        }
        content
    });

    // 목록 아래 빈 공간 우클릭 → 폴더 배경 메뉴.
    // 대상은 **콘텐츠가 끝난 지점부터** 뷰포트 바닥까지다 — 뷰포트 전체를 잡으면 이 위젯이
    // 행보다 나중에 등록돼 행 클릭을 통째로 가로챈다(egui 히트 테스트는 겹칠 때 나중에
    // 등록된 위젯을 위로 본다). 항목이 화면을 채우면 빈 공간이 없어 배경 메뉴도 열리지
    // 않는데, 이는 Windows 탐색기와 같은 동작이다
    let content_bottom = output.inner.bottom();
    if content_bottom < output.inner_rect.bottom() {
        let empty = egui::Rect::from_min_max(
            egui::pos2(output.inner_rect.left(), content_bottom),
            output.inner_rect.max,
        );
        let resp = ui.interact(empty, ui.id().with("list_bg"), egui::Sense::click());
        if resp.secondary_clicked()
            && let Some(pos) = resp.interact_pointer_pos()
        {
            outcome.action = FileListAction::Context {
                index: None,
                pos: crate::ui::egui_view::point(pos),
            };
        }
        if resp.clicked() {
            outcome.clear_selection = true;
        }
    }
    outcome
}

/// 열 머리글 — 클릭으로 정렬, 경계 드래그로 폭 조절, 현재 정렬 열에 방향 표시,
/// 우클릭으로 열 메뉴 (인벤토리 #22~28)
pub(super) fn show_header(ui: &mut egui::Ui, input: HeaderInput<'_>, outcome: &mut DetailsOutcome) {
    let HeaderInput {
        columns,
        visible,
        widths,
        offsets,
        left,
        top,
        sort_key,
        ascending,
        is_remote,
        column_flags,
    } = input;
    let header_rect = egui::Rect::from_min_size(
        egui::pos2(left, top),
        egui::vec2(widths.iter().sum(), HEADER_HEIGHT),
    );
    ui.painter().rect_filled(header_rect, 0.0, theme::HEADER_BG);
    let font = egui::TextStyle::Body.resolve(ui.style());

    // 이번 프레임에 놓인 열 — 고리를 다 돈 뒤에 반영한다(고리 안에서 `columns`를 바꾸면
    // 이미 계산해 둔 `visible`·`offsets`와 어긋난 채로 나머지 열을 그리게 된다)
    let mut dropped: Option<(ColumnKind, ColumnKind)> = None;

    for (slot, kind) in visible.iter().enumerate() {
        let width = widths[slot];
        if width <= 0.0 {
            continue;
        }
        let x = left + offsets[slot];
        let cell = egui::Rect::from_min_size(egui::pos2(x, top), egui::vec2(width, HEADER_HEIGHT));
        // **`click_and_drag`인 이유**(D4): 머리글 가운데를 끌면 열 차례가 바뀐다. 경계
        // 근처는 아래에서 더 나중에 등록하는 폭 조절 핸들이 가져가므로 둘이 겹치지 않는다
        let resp = ui.interact(
            cell,
            ui.id().with(("head", kind.label())),
            egui::Sense::click_and_drag(),
        );
        // 정렬할 수 없는 열(권한·소유자)은 눌러도 기준이 바뀌지 않는다
        if resp.clicked()
            && let Some(key) = kind.sort_key()
        {
            outcome.sort_click = Some(key);
        }
        // 열이 하나뿐이면 옮길 자리가 없다
        if visible.len() > 1
            && (resp.dragged() || resp.drag_stopped())
            && let Some(pointer) = ui.ctx().pointer_interact_pos()
            && let Some(target) = slot_at_x(left, offsets, widths, pointer.x)
            && target != slot
        {
            // 왼쪽으로 끌면 그 열의 왼쪽 경계에, 오른쪽으로 끌면 오른쪽 경계에 놓인다
            outcome.reorder_guide_x = Some(if target < slot {
                left + offsets[target]
            } else {
                left + offsets[target] + widths[target]
            });
            if resp.drag_stopped() {
                dropped = Some((*kind, visible[target]));
            }
        }
        column_menu_popup(&resp, is_remote, column_flags, outcome);
        // 정렬 화살표도 아이콘 글꼴에서 온다 (프로젝트 규약 — 원본 삼각형은 두부 위험)
        let arrow = match kind.sort_key() {
            Some(key) if key == sort_key => {
                if ascending {
                    egui_phosphor::regular::CARET_UP
                } else {
                    egui_phosphor::regular::CARET_DOWN
                }
            }
            _ => "",
        };
        // 색을 갤리에 구워 넣는다 — 그리면서 넘기는 색은 갤리가 이미 색을 가졌으면 무시되어,
        // 머리글이 `HEADER_TEXT`가 아니라 기본 글자색으로 그려지고 있었다 (T20 리뷰가 지목)
        let galley = elided_galley_colored(
            ui.painter(),
            format!("{}{arrow}", kind.label()),
            font.clone(),
            width - CELL_PAD * 2.0,
            theme::HEADER_TEXT,
        );
        ui.painter().galley(
            egui::pos2(x + CELL_PAD, cell.center().y - galley.size().y / 2.0),
            galley,
            theme::HEADER_TEXT,
        );
    }

    if let Some((moved, target)) = dropped {
        let (from, to) = (columns.order_index(moved), columns.order_index(target));
        columns.reorder(from, to);
    }

    // 드래그 핸들은 머리글 셀보다 **나중에** 등록한다 — egui는 겹칠 때 나중 위젯을 위로 보므로
    // 경계 위에서 누른 것이 정렬 클릭·차례 드래그로 새지 않는다
    for (slot, kind) in visible.iter().enumerate() {
        let boundary = left + offsets[slot] + widths[slot];
        // 평소에도 경계가 보여야 어디를 잡을지 알 수 있다 (2026-08-18 사용자 보고).
        // 마지막 열의 오른쪽 끝에는 긋지 않는다 — 그것은 표 바깥 경계다
        if slot + 1 < visible.len() {
            ui.painter().vline(
                boundary,
                top..=(top + HEADER_HEIGHT),
                egui::Stroke::new(1.0, theme::BORDER_SUBTLE),
            );
        }
        let handle = egui::Rect::from_min_size(
            egui::pos2(boundary - HANDLE_WIDTH / 2.0, top),
            egui::vec2(HANDLE_WIDTH, HEADER_HEIGHT),
        );
        // `click_and_drag`로 잡아 **클릭까지 이 핸들이 삼키게** 한다 — 드래그만 감지하면
        // 경계를 톡 눌렀을 때 아래 머리글 셀로 새어 의도치 않게 정렬이 바뀐다
        let resp = ui.interact(
            handle,
            ui.id().with(("col_handle", slot)),
            egui::Sense::click_and_drag(),
        );
        if resp.hovered() || resp.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        if resp.dragged() {
            columns.apply_drag(*kind, resp.drag_delta().x);
            outcome.resize_guide_x = Some(boundary);
        }
    }
}

/// 머리글 우클릭으로 여는 열 메뉴 (인벤토리 #22~28).
///
/// **로컬 패널에서는 열지 않는다** — 켤 수 있는 항목이 원격 전용 둘뿐이라, 로컬에서 열면
/// 끌 수 없는 항목 넷만 늘어선 메뉴가 뜬다
pub(super) fn column_menu_popup(
    response: &egui::Response,
    is_remote: bool,
    flags: ColumnFlags,
    outcome: &mut DetailsOutcome,
) {
    if !is_remote {
        return;
    }
    egui::Popup::context_menu(response).show(|ui| {
        crate::ui::theme::menu_style(ui);
        crate::ui::menu::column_menu_items(ui, flags, &mut outcome.column_toggle);
    });
}
