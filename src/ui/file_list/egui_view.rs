use super::*;
use eframe::egui;

impl FileListView {
    /// 목록을 그리고 이번 프레임의 조작을 반영한다.
    /// `icons`·`textures`는 앱 전역에서 공유하므로 인자로 받는다(패널마다 캐시를 두면 낭비)
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        icons: &mut IconCache,
        textures: &mut IconTextures,
        thumbnails: &ThumbnailTextures,
        visible: &mut Vec<(PathBuf, FileStamp)>,
        sizes: &mut DirSizes<'_>,
    ) -> ListInteraction {
        // 필드를 미리 풀어 둔다 — 모델을 빌리는 동안 나머지 필드도 함께 빌려야 한다
        let FileListView {
            dir,
            model,
            type_names,
            icon_indices,
            selection,
            sort_key,
            ascending,
            columns,
            column_flags,
            view_mode,
            rename,
            cut_marks,
            scroll_to,
            compare_rows,
            ..
        } = self;
        let request = RenderRequest {
            dir,
            type_names,
            icon_indices,
            selection,
            rename: rename.as_mut(),
            cut_marks,
            sort_key: *sort_key,
            ascending: *ascending,
            columns,
            // 검색 결과면 `경로` 열을 세운다 — 사용자가 켜고 끄는 깃발이 아니라 그릴 때 정한다
            column_flags: ColumnFlags {
                location: self.searching,
                ..*column_flags
            },
            view_mode: *view_mode,
            scroll_to: scroll_to.take(),
            thumbnails,
            visible,
            local_paths: model.is_local(),
            is_remote: matches!(model, ListModel::Remote(_)),
            compare: compare_rows,
            show_extensions: self.show_extensions,
        };
        let outcome = match model {
            ListModel::Local(rows) | ListModel::Zip(rows) => {
                render_rows(ui, rows, request, icons, textures, sizes)
            }
            ListModel::Remote(rows) => render_rows(ui, rows, request, icons, textures, sizes),
        };

        // 상태 변경은 그리기가 끝난 뒤에 한다 — 그리는 동안에는 목록이 빌려진 상태다
        self.step = outcome.step;
        if let Some(kind) = outcome.column_toggle {
            self.column_flags.toggle(kind);
        }
        if let Some(key) = outcome.sort_click {
            self.apply_sort(key);
        } else if let Some((index, modifiers)) = outcome.select_request {
            // 정렬이 일어나면 인덱스가 통째로 바뀌므로 같은 프레임의 선택은 버린다
            self.select(index, modifiers);
        }
        if outcome.clear_selection {
            self.selection.clear();
            self.anchor = None;
            self.cursor = None;
        }
        // 편집이 끝났으면 상태를 접고, 확정이면 그것을 이번 프레임의 조작으로 올린다 —
        // 실제로 이름을 바꾸는 것은 셸에 맡기므로 여기서는 값만 돌려준다
        let action = match outcome.rename_end {
            Some(RenameEnd::Commit(new_name)) => match self.rename.take() {
                Some(edit) => FileListAction::Rename {
                    index: edit.index,
                    new_name,
                },
                None => outcome.action,
            },
            Some(RenameEnd::Cancel) => {
                self.rename = None;
                outcome.action
            }
            None => outcome.action,
        };
        ListInteraction {
            action,
            drag_started: outcome.drag_started,
        }
    }
}

/// 그리기에 필요한 것들 — 모델 종류마다 같은 것을 넘기므로 한 묶음으로 든다
pub(super) struct RenderRequest<'a> {
    dir: &'a std::path::Path,
    type_names: &'a [String],
    icon_indices: &'a mut Vec<Option<i32>>,
    selection: &'a BTreeSet<usize>,
    /// 이름을 고치는 중인 행 — 그리는 쪽이 입력칸을 얹고 글자를 곧바로 고친다 (FR-64)
    rename: Option<&'a mut RenameEdit>,
    /// 잘라내기로 담긴 경로들 — 그 행은 흐리게 그린다 (FR-64)
    cut_marks: &'a HashSet<PathBuf>,
    sort_key: SortKey,
    ascending: bool,
    columns: &'a mut Columns,
    column_flags: ColumnFlags,
    view_mode: ViewMode,
    /// 이번 그리기에서 이 행으로 스크롤한다 (FR-70·FR-77)
    scroll_to: Option<usize>,
    thumbnails: &'a ThumbnailTextures,
    visible: &'a mut Vec<(PathBuf, FileStamp)>,
    local_paths: bool,
    /// 원격 목록인가 — 권한·소유자 열은 여기서만 선다. `local_paths`의 부정이 아니다:
    /// zip 목록(FR-78)은 로컬 경로가 없지만 원격도 아니다
    is_remote: bool,
    /// 보이는 행마다의 비교 표시 (FR-79) — 비교 중이 아니면 비었다
    compare: &'a [Option<Mark>],
    /// 이름 뒤 확장자를 보일지 (FR-52)
    show_extensions: bool,
}

/// 보기 모드에 맞는 렌더 모듈에 넘긴다. **모델 종류마다 한 번씩 찍히는 유일한 자리**다
pub(super) fn render_rows<R: ListRow>(
    ui: &mut egui::Ui,
    rows: &[R],
    request: RenderRequest<'_>,
    icons: &mut IconCache,
    textures: &mut IconTextures,
    sizes: &mut DirSizes<'_>,
) -> RenderOutcome {
    // 자세히 보기만 열·머리글을 갖는다 — 나머지는 격자 렌더가 맡는다 (FR-23)
    if request.view_mode.is_details() {
        let outcome = list_details::show(
            ui,
            DetailsInput {
                dir: request.dir,
                entries: rows,
                type_names: request.type_names,
                icon_indices: request.icon_indices,
                selection: request.selection,
                rename: request.rename,
                cut_marks: request.cut_marks,
                sort_key: request.sort_key,
                ascending: request.ascending,
                columns: request.columns,
                is_remote: request.is_remote,
                compare: request.compare,
                column_flags: request.column_flags,
                local_paths: request.local_paths,
                show_extensions: request.show_extensions,
                scroll_to: request.scroll_to,
            },
            icons,
            textures,
            sizes,
        );
        RenderOutcome {
            action: outcome.action,
            sort_click: outcome.sort_click,
            column_toggle: outcome.column_toggle,
            select_request: outcome.select_request,
            clear_selection: outcome.clear_selection,
            drag_started: outcome.drag_started,
            rename_end: outcome.rename_end,
            step: 1,
        }
    } else {
        let outcome = list_grid::show(
            ui,
            GridInput {
                dir: request.dir,
                entries: rows,
                icon_indices: request.icon_indices,
                selection: request.selection,
                rename: request.rename,
                cut_marks: request.cut_marks,
                type_names: request.type_names,
                mode: request.view_mode,
                thumbnails: request.thumbnails,
                visible: request.visible,
                local_paths: request.local_paths,
                compare: request.compare,
                show_extensions: request.show_extensions,
                scroll_to: request.scroll_to,
            },
            icons,
            textures,
        );
        RenderOutcome {
            action: outcome.action,
            sort_click: None,
            // 열은 자세히 보기에만 있다 — 격자 보기에는 머리글이 없다
            column_toggle: None,
            select_request: outcome.select_request,
            clear_selection: outcome.clear_selection,
            drag_started: outcome.drag_started,
            rename_end: outcome.rename_end,
            step: outcome.row_step,
        }
    }
}
