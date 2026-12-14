use super::*;
use eframe::egui;

/// 격자 렌더에 필요한 목록 상태 — 소유하지 않고 빌려 쓴다
pub struct GridInput<'a, R: ListRow> {
    pub dir: &'a Path,
    pub entries: &'a [R],
    /// 보이는 항목에 도달했을 때 채우는 지연 캐시라 가변으로 받는다
    pub icon_indices: &'a mut Vec<Option<i32>>,
    pub selection: &'a BTreeSet<usize>,
    /// 이름을 고치는 중인 항목 (FR-64) — 그 칸의 이름 자리에 입력칸을 얹는다
    pub rename: Option<&'a mut RenameEdit>,
    /// 잘라내기로 담긴 경로들 (FR-64) — 그 항목은 흐리게 그린다
    pub cut_marks: &'a HashSet<PathBuf>,
    /// 종류 열 문자열 (entries와 같은 인덱스) — 타일 보기가 함께 보인다
    pub type_names: &'a [String],
    pub mode: ViewMode,
    /// 준비된 썸네일 텍스처 (FR-24). 없으면 형식 아이콘으로 그린다 (plan D7)
    pub thumbnails: &'a ThumbnailTextures,
    /// 이번 프레임에 화면에 보인 파일들. 호출부가 이것으로 썸네일을 **요청하고 동시에
    /// 최근 사용으로 올린다** — 보이는 것만 담아야 큰 폴더에서 요청이 폭주하지 않고,
    /// 이미 준비된 것까지 담아야 보고 있는 썸네일이 축출되지 않는다. **도장을 함께 싣는다** —
    /// 같은 이름의 파일이 새 내용으로 바뀌면 썸네일을 다시 만든다
    pub visible: &'a mut Vec<(PathBuf, FileStamp)>,
    /// 항목이 로컬 파일인가. 원격이면 **전체 경로로 하는 일**(썸네일 요청·셸 아이콘 정밀 조회)을
    /// 하지 않는다 — 원격은 썸네일 비대상이고, 이름을 로컬 경로에 이어 붙이면 없는 파일을 묻게 된다 (D11)
    pub local_paths: bool,
    /// 이름 뒤 확장자를 보일지 (FR-52)
    pub show_extensions: bool,
    /// 이번 그리기에서 이 칸이 보이게 굴린다 (FR-77 — 화살표로 옮긴 칸)
    pub scroll_to: Option<usize>,
    /// 칸마다의 비교 표시 (FR-79) — `entries`와 같은 인덱스, 비교 중이 아니면 비었다
    pub compare: &'a [Option<crate::app::compare::Mark>],
}

/// 격자 보기를 그린다.
///
/// 가로로 채우는 모드는 세로로 길어지고, 세로로 채우는 모드(목록)는 가로로 길어진다 —
/// 어느 쪽이든 `ScrollArea::both()`면 필요한 축만 스크롤 막대가 생긴다
pub fn show<R: ListRow>(
    ui: &mut egui::Ui,
    input: GridInput<'_, R>,
    icons: &mut IconCache,
    textures: &mut IconTextures,
) -> GridOutcome {
    let mut outcome = GridOutcome::default();
    let ctx = ui.ctx().clone();
    let GridInput {
        show_extensions,
        dir,
        entries,
        icon_indices,
        selection,
        mut rename,
        cut_marks,
        type_names,
        mode,
        thumbnails,
        visible,
        local_paths,
        scroll_to,
        compare,
    } = input;
    let wants_thumbnails = local_paths && mode.uses_thumbnails();
    let count = entries.len();
    // 모드가 요구하는 크기보다 작지 않은 이미지 리스트를 고른다 — 늘린 아이콘은 뭉개진다 (T9)
    let himl = icons.himl_for(IconSize::for_px(mode.icon_px()));

    // 모드마다 스크롤 상태를 따로 둔다 — 셀 높이가 20px↔320px로 달라지는데 오프셋을
    // 공유하면 모드를 바꿨을 때 엉뚱한 위치가 보인다 (T8 Edge Case)
    let scroll = egui::ScrollArea::both()
        .id_salt(mode.as_key())
        .auto_shrink([false, false]);
    let output = scroll.show_viewport(ui, |ui, viewport| {
        let metrics = grid_metrics(mode, viewport.size(), count);
        outcome.row_step = match mode.flow() {
            Flow::Horizontal => metrics.columns.max(1),
            Flow::Vertical | Flow::Rows => 1,
        };
        let content = metrics.content_size();
        // 콘텐츠 전체를 한 번에 잡는다 — 스크롤 막대의 범위가 이 크기에서 나온다.
        // 항목이 뷰포트보다 적어도 뷰포트만큼은 잡아 빈 영역 클릭이 먹히게 한다
        let (_, area) = ui.allocate_space(egui::vec2(
            content.x.max(viewport.width()),
            content.y.max(viewport.height()),
        ));
        let origin = area.min.to_vec2();
        if let Some(index) = scroll_to.filter(|&index| index < count) {
            ui.scroll_to_rect(metrics.item_rect(index).translate(origin), None);
        }
        // 항목 밖 빈 영역 클릭 — 선택 해제, 우클릭이면 폴더 배경 메뉴 (자세히 보기와 같은 규칙).
        //
        // **칸보다 먼저 등록한다.** egui는 겹친 위젯 중 **나중에 등록된 것**을 위로 보므로
        // (`hit_test.rs` — "In tie, pick last = topmost"), 이 배경을 칸 뒤에 등록하면
        // 칸 전체를 덮어 목록의 클릭·더블클릭이 통째로 죽는다(2026-09-03 사용자 보고 —
        // 격자 보기로 바꾼 패널에서 선택도 열기도 되지 않았다. 자세히 보기는 배경을
        // 마지막 행 **아래**에만 걸어 이 문제가 없었다)
        let background = ui.interact(area, ui.id().with("grid_bg"), egui::Sense::click());

        let font = egui::TextStyle::Body.resolve(ui.style());
        // 입력칸 높이의 바탕 — 이름 한 줄이 차지하는 높이다
        let line_height = ui.text_style_height(&egui::TextStyle::Body);
        let mut editor_drawn = false;
        let hover_bg = ui.visuals().widgets.hovered.bg_fill;
        let sel_bg = ui.visuals().selection.bg_fill;
        for index in metrics.visible_range(viewport.top(), viewport.bottom(), count) {
            let cell = metrics.item_rect(index).translate(origin);
            // **보이지 않는 칸은 위젯 등록도 하지 않는다** — 세로 흐름(목록)은 가로로 늘어나
            // `visible_range`가 전 범위를 돌려주므로, 여기서 거르지 않으면 10만 항목 폴더에서
            // 프레임마다 10만 번 `interact`가 돈다 (NFR-3). 보이지 않는 것은 클릭될 일도 없다
            if !ui.is_rect_visible(cell) {
                continue;
            }
            let resp = ui.interact(
                cell,
                ui.id().with(("cell", index)),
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
                // 선택되지 않은 항목을 우클릭하면 그것을 단독 선택한 뒤 메뉴를 연다
                if !selection.contains(&index) {
                    outcome.select_request = Some((index, crate::ui::geom::Modifiers::NONE));
                }
                outcome.action = FileListAction::Context {
                    index: Some(index),
                    pos: crate::ui::egui_view::point(pos),
                };
            }
            // 비교 표시는 선택·hover 아래에 깐다 (FR-79)
            if let Some(mark) = compare.get(index).copied().flatten() {
                ui.painter()
                    .rect_filled(cell, 2.0, theme::compare_fill(mark));
            }
            if selection.contains(&index) {
                ui.painter().rect_filled(cell, 2.0, sel_bg);
            } else if resp.hovered() {
                ui.painter().rect_filled(cell, 2.0, hover_bg);
            }

            let entry = &entries[index];
            // 잘라내기 표시 (FR-64). **표시가 하나도 없으면 경로를 짓지 않는다** —
            // 그 문자열 만들기가 보이는 칸마다 붙는데 대부분의 프레임에서 헛일이다
            let cut =
                local_paths && !cut_marks.is_empty() && cut_marks.contains(&entry.path_in(dir));
            let editing = rename.as_ref().is_some_and(|edit| edit.index == index);
            // 썸네일은 파일만 — 폴더는 폴더 아이콘이 맞다
            let thumb = if wants_thumbnails && !entry.is_dir() {
                let path = entry.path_in(dir);
                let ready = thumbnails.get(&path).map(CellArt::thumbnail);
                // **텍스처가 이미 있어도 담는다** — 이 목록은 "요청 대상"이자 "지금 화면에
                // 보인다"는 신호다. 없을 때만 담으면 텍스처가 올라간 뒤로는 최근 사용
                // 갱신이 멈춰, 화면에 떠 있는 썸네일이 축출됐다 다시 만들어지길 반복한다
                visible.push((path, row_stamp(entry)));
                ready
            } else {
                None
            };
            // 준비된 썸네일이 있으면 그것을, 아니면 형식 아이콘을 그린다 (plan D7)
            let art = match thumb {
                Some(art) => Some(art),
                None => {
                    let icon_index =
                        resolve_icon(dir, entry, index, icon_indices, icons, local_paths);
                    textures.get(&ctx, himl, icon_index).map(CellArt::icon)
                }
            };
            draw_cell(
                ui,
                cell,
                mode,
                CellItem {
                    entry,
                    type_name: &type_names[index],
                    show_extensions,
                    cut,
                    editing,
                },
                art,
                font.clone(),
            );
            // 이름 자리에 입력칸을 얹는다 — 칸을 다 그린 뒤라 위에 놓인다
            if editing && let Some(edit) = rename.as_mut() {
                editor_drawn = true;
                if let Some(end) = rename_editor(ui, name_edit_rect(cell, mode, line_height), edit)
                {
                    outcome.rename_end = Some(end);
                }
            }
        }

        // 편집 중인 칸이 화면 밖으로 밀려도 입력칸을 계속 놓는다 — 위젯을 그리지 않으면
        // egui가 포커스를 거두고 그것이 취소로 처리돼, 스크롤 한 번에 고치던 이름이
        // 사라진다(탐색기는 유지한다). 스크롤 영역 밖이라 잘려 보이지 않는다
        if !editor_drawn
            && let Some(edit) = rename.as_mut()
            && edit.index < count
        {
            let cell = metrics.item_rect(edit.index).translate(origin);
            if let Some(end) = rename_editor(ui, name_edit_rect(cell, mode, line_height), edit) {
                outcome.rename_end = Some(end);
            }
        }
        background
    });

    // 빈 영역 응답은 **칸을 다 처리한 뒤** 본다 — 칸이 받은 클릭을 배경이 겹쳐 지우지
    // 않도록 아래 가드가 그대로 필요하다(등록 순서만 앞당겼을 뿐이다)
    let resp = output.inner;
    if outcome.select_request.is_none() && outcome.action == FileListAction::None {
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

/// 칸에 그릴 그림 — 텍스처와 그 원본 픽셀 크기.
///
/// 크기를 함께 드는 이유는 **썸네일이 정사각형이 아니기 때문**이다. 셸은 비율을 지켜
/// 만들어 주는데(`fs::thumbnail` — 1920×1080이면 256×144), 그것을 정사각형 아이콘 자리에
/// 그대로 그리면 세로로 늘어난다. 형식 아이콘은 정사각형이라 이 계산을 거쳐도 결과가 같다
#[derive(Clone, Copy)]
pub(super) struct CellArt {
    pub(super) id: egui::TextureId,
    /// 원본 픽셀 크기 [가로, 세로]
    pub(super) size: [usize; 2],
    /// 자리보다 작을 때 **늘려서라도 자리를 채울지**.
    ///
    /// 형식 아이콘은 늘린다 — 자리에 맞는 이미지 리스트를 얻지 못해 16px로 폴백했을 때
    /// (`fs::icons::IconCache::himl_for`) 큰 칸이 텅 비어 보이면 안 되기 때문이다.
    /// 썸네일은 늘리지 않는다: 작은 그림을 키우면 뭉개지기만 하고, 탐색기도 그렇게 한다
    pub(super) upscale: bool,
}

impl CellArt {
    /// 형식 아이콘 — 자리를 채운다
    pub(super) fn icon(tex: &egui::TextureHandle) -> CellArt {
        CellArt {
            id: tex.id(),
            size: tex.size(),
            upscale: true,
        }
    }

    /// 실제 미리보기 — 원본보다 크게 그리지 않는다 (FR-24)
    pub(super) fn thumbnail(tex: &egui::TextureHandle) -> CellArt {
        CellArt {
            id: tex.id(),
            size: tex.size(),
            upscale: false,
        }
    }

    /// 아이콘 자리 안에 **비율을 지켜 맞춘** 사각형 (탐색기와 같은 규칙 — 늘리지 않고 넣는다).
    /// 가로가 긴 그림은 자리 위아래가 남고, 세로가 긴 그림은 좌우가 남는다.
    ///
    /// `pixels_per_point`를 받는 이유는 **자리는 논리 좌표이고 그림 크기는 물리 픽셀**이기
    /// 때문이다 — 늘리지 않는다는 것은 화면의 물리 픽셀 하나에 그림의 픽셀 하나를 얹는
    /// 크기(배율 125%면 논리 좌표로 0.8배)를 넘기지 않는다는 뜻이다
    pub(super) fn fit(self, slot: egui::Rect, pixels_per_point: f32) -> egui::Rect {
        let (w, h) = (self.size[0] as f32, self.size[1] as f32);
        if w <= 0.0 || h <= 0.0 || pixels_per_point <= 0.0 {
            return slot;
        }
        let mut scale = (slot.width() / w).min(slot.height() / h);
        if !self.upscale {
            // 물리 픽셀 1:1보다 크게 키우지 않는다
            scale = scale.min(1.0 / pixels_per_point);
        }
        egui::Rect::from_center_size(slot.center(), egui::vec2(w * scale, h * scale))
    }
}

/// 칸 하나를 그린다 — 아이콘과 이름의 배치는 흐름에 따라 갈린다.
///
/// 가로로 흐르는 큰 아이콘들은 **아이콘 위·이름 아래**(가운데 정렬)로 놓고,
/// 한 줄짜리 칸(작은 아이콘·목록)은 **아이콘 왼쪽·이름 오른쪽**으로 놓는다
pub(super) fn draw_cell<R: ListRow>(
    ui: &mut egui::Ui,
    cell: egui::Rect,
    mode: ViewMode,
    item: CellItem<'_, R>,
    art: Option<CellArt>,
    font: egui::FontId,
) {
    let icon_px = mode.icon_px();
    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    if matches!(mode, ViewMode::Tiles | ViewMode::Content) {
        draw_multiline_cell(ui, cell, mode, item, art, font);
        return;
    }
    // 형식 이름은 여러 줄 칸에서만 쓴다 — 위에서 이미 넘겼다
    let CellItem {
        entry,
        show_extensions,
        cut,
        editing,
        ..
    } = item;
    // 숨김·시스템 항목은 아이콘과 글자를 함께 흐리게 그린다 (FR-13 — 탐색기와 같은 표시)
    let dimmed = entry.is_dimmed();
    let tint = cut_icon_tint(cut).unwrap_or_else(|| dim_if_hidden(egui::Color32::WHITE, dimmed));
    let text_color = cut_text_color(cut).unwrap_or_else(|| dim_if_hidden(theme::TEXT, dimmed));
    // 편집 중이면 이름 자리를 비운다 — 그 위에 입력칸이 놓인다
    let name_text = |entry: &R| {
        if editing {
            String::new()
        } else {
            entry.display_name(show_extensions)
        }
    };
    if is_single_row(mode) {
        let icon_rect = egui::Rect::from_min_size(
            egui::pos2(cell.left() + ROW_ICON_X, cell.center().y - icon_px / 2.0),
            egui::Vec2::splat(icon_px),
        );
        if let Some(art) = art {
            let drawn = art.fit(icon_rect, ui.ctx().pixels_per_point());
            ui.painter().image(art.id, drawn, uv, tint);
        }
        let text_left = icon_rect.right() + ROW_ICON_GAP;
        let galley = elided_galley_rows(
            ui.painter(),
            name_text(entry),
            font,
            (cell.right() - CELL_PAD_X - text_left).max(0.0),
            1,
            text_color,
        );
        ui.painter().galley(
            egui::pos2(text_left, cell.center().y - galley.size().y / 2.0),
            galley,
            text_color,
        );
        return;
    }

    // 아이콘은 칸 위쪽 가운데
    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(cell.center().x, cell.top() + CELL_PAD_TOP + icon_px / 2.0),
        egui::Vec2::splat(icon_px),
    );
    if let Some(art) = art {
        let drawn = art.fit(icon_rect, ui.ctx().pixels_per_point());
        ui.painter().image(art.id, drawn, uv, tint);
    }
    // 이름은 아이콘 아래, 두 줄까지 (plan 시각 속성 표)
    let text_width = (cell.width() - CELL_PAD_X * 2.0).max(0.0);
    let galley = elided_galley_rows(
        ui.painter(),
        name_text(entry),
        font,
        text_width,
        GRID_NAME_ROWS,
        text_color,
    );
    let text_x = cell.center().x - galley.size().x / 2.0;
    ui.painter().galley(
        egui::pos2(text_x, icon_rect.bottom() + ICON_TEXT_GAP),
        galley,
        text_color,
    );
}

/// 아이콘 오른쪽에 여러 줄을 놓는 칸 — 타일과 내용 보기.
///
/// 두 모드는 줄 구성이 다르다: 타일은 **이름·종류·크기**를 세로로 쌓고,
/// 내용은 **이름**을 왼쪽에 두고 **수정한 날짜·크기**를 오른쪽 끝에 붙인다.
/// 폴더는 크기 칸이 비는데(자세히 보기와 같은 규칙) 그 줄을 지우지 않고 비워 둬야
/// 항목마다 줄 위치가 흔들리지 않는다
pub(super) fn draw_multiline_cell<R: ListRow>(
    ui: &mut egui::Ui,
    cell: egui::Rect,
    mode: ViewMode,
    item: CellItem<'_, R>,
    art: Option<CellArt>,
    font: egui::FontId,
) {
    let CellItem {
        entry,
        type_name,
        show_extensions,
        cut,
        editing,
    } = item;
    let icon_px = mode.icon_px();
    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    // 숨김·시스템 항목을 흐리게 그리는 규칙은 한 줄짜리 칸과 같다 (FR-13)
    let dimmed = entry.is_dimmed();
    let text_color = cut_text_color(cut).unwrap_or_else(|| dim_if_hidden(theme::TEXT, dimmed));
    // 편집 중이면 이름 줄을 비운다 — 자리는 그대로 둬야 아래 줄이 밀리지 않는다
    let name = if editing {
        String::new()
    } else {
        entry.display_name(show_extensions)
    };
    let icon_rect = egui::Rect::from_min_size(
        egui::pos2(cell.left() + ROW_ICON_X, cell.center().y - icon_px / 2.0),
        egui::Vec2::splat(icon_px),
    );
    if let Some(art) = art {
        ui.painter().image(
            art.id,
            art.fit(icon_rect, ui.ctx().pixels_per_point()),
            uv,
            cut_icon_tint(cut).unwrap_or_else(|| dim_if_hidden(egui::Color32::WHITE, dimmed)),
        );
    }
    let text_left = icon_rect.right() + ROW_ICON_GAP;
    let size_text = if entry.is_dir() {
        String::new()
    } else {
        format_size(entry.size())
    };

    if mode == ViewMode::Content {
        // 이름은 왼쪽, 부가 정보는 오른쪽 끝 — 폭이 남는 모드라 한 줄에 나눠 담는다
        let meta_left = (cell.right() - CELL_PAD_X - CONTENT_META_WIDTH).max(text_left);
        let name = elided_galley_rows(
            ui.painter(),
            name.clone(),
            font.clone(),
            (meta_left - ROW_ICON_GAP - text_left).max(0.0),
            1,
            text_color,
        );
        ui.painter().galley(
            egui::pos2(text_left, cell.center().y - name.size().y / 2.0),
            name,
            text_color,
        );
        let meta = [format_filetime(entry.modified_key()), size_text];
        draw_stacked(
            ui,
            &meta,
            meta_left,
            cell,
            font,
            CONTENT_META_WIDTH,
            text_color,
        );
        return;
    }

    // 타일 — 이름·종류·크기 세 줄
    let lines = [name, type_name.to_owned(), size_text];
    let width = (cell.right() - CELL_PAD_X - text_left).max(0.0);
    draw_stacked(ui, &lines, text_left, cell, font, width, text_color);
}

/// 여러 줄을 칸 세로 가운데에 쌓아 그린다. 빈 줄도 자리를 차지해 줄 위치가 흔들리지 않는다
pub(super) fn draw_stacked(
    ui: &mut egui::Ui,
    lines: &[String],
    left: f32,
    cell: egui::Rect,
    font: egui::FontId,
    width: f32,
    color: egui::Color32,
) {
    let galleys: Vec<_> = lines
        .iter()
        .map(|text| elided_galley_rows(ui.painter(), text.clone(), font.clone(), width, 1, color))
        .collect();
    let line_height = galleys
        .iter()
        .map(|g| g.size().y)
        .fold(0.0_f32, f32::max)
        .max(1.0);
    let total = line_height * galleys.len() as f32 + LINE_GAP * (galleys.len() - 1) as f32;
    let mut y = cell.center().y - total / 2.0;
    for galley in galleys {
        // 빈 줄은 그리지 않지만 자리는 차지한다 (폴더의 크기 칸)
        if !galley.is_empty() {
            ui.painter().galley(egui::pos2(left, y), galley, color);
        }
        y += line_height + LINE_GAP;
    }
}

/// 이름 편집 입력칸을 놓을 자리 — **`draw_cell`의 이름 배치와 같은 셈을 쓴다** (FR-64).
///
/// 두 곳이 갈리면 편집을 열었을 때 입력칸이 이름 자리에서 어긋나 튄다. 보기 모드마다
/// 이름이 놓이는 곳이 달라 여기서 한 번에 가른다
pub(super) fn name_edit_rect(cell: egui::Rect, mode: ViewMode, line_height: f32) -> egui::Rect {
    let icon_px = mode.icon_px();
    let height = line_height.max(1.0) + EDIT_PAD_Y * 2.0;
    if is_single_row(mode) || matches!(mode, ViewMode::Tiles | ViewMode::Content) {
        // 아이콘 오른쪽 — 한 줄짜리 칸과 여러 줄 칸이 같은 x에서 시작한다
        let left = cell.left() + ROW_ICON_X + icon_px + ROW_ICON_GAP;
        // 내용 보기는 오른쪽 끝에 날짜·크기가 붙어 있어 그 앞까지만 쓴다
        let right = if mode == ViewMode::Content {
            (cell.right() - CELL_PAD_X - CONTENT_META_WIDTH - ROW_ICON_GAP).max(left)
        } else {
            cell.right() - CELL_PAD_X
        };
        // 타일은 이름·종류·크기 세 줄의 **첫 줄**이다 — `draw_stacked`가 세 줄 묶음을
        // 세로 가운데에 놓으므로 그 묶음의 위쪽이 곧 이름 줄이다
        let top = if mode == ViewMode::Tiles {
            cell.center().y - (line_height * 3.0 + LINE_GAP * 2.0) / 2.0 - EDIT_PAD_Y
        } else {
            cell.center().y - height / 2.0
        };
        return egui::Rect::from_min_size(
            egui::pos2(left, top),
            egui::vec2((right - left).max(0.0), height),
        );
    }
    // 아이콘 계열 — 아이콘 아래, 칸 폭 전체
    let icon_bottom = cell.top() + CELL_PAD_TOP + icon_px;
    egui::Rect::from_min_size(
        egui::pos2(
            cell.left() + CELL_PAD_X,
            icon_bottom + ICON_TEXT_GAP - EDIT_PAD_Y,
        ),
        egui::vec2((cell.width() - CELL_PAD_X * 2.0).max(0.0), height),
    )
}
