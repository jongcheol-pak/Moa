use super::*;
use eframe::egui;
use eframe::egui::collapsing_header::CollapsingState;

/// 즐겨찾기 줄을 끌어 차례를 바꾸는 중의 상태 (FR-56).
///
/// **사이드바의 워크스페이스 정렬과 같은 벌이다**(`ui::sidebar`) — 다만 좌표계와 줄 높이가
/// 달라 코드를 함께 쓰지 않는다. 세 번째 자리가 나오면 그때 합친다(AGENTS 3회 규약)
pub(super) struct FavoriteDrag {
    /// 잡은 줄의 **화면 자리** — 기본 두 줄이 앞에 서 있어 저장 자리와 어긋난다
    from: usize,
    start: egui::Pos2,
    /// 임계를 넘어 실제 재정렬로 전환됐는가 — 넘기 전에는 단순 클릭일 수 있다
    active: bool,
}

impl FolderTreeView {
    /// 트리를 그리고, 고른 폴더와 새로 펼쳐진 폴더의 조회 요청을 돌려준다.
    /// 이동도 조회도 호출부의 몫이다 — 트리는 목록도 연결도 모른다.
    ///
    /// `favorites`는 **로컬 트리 맨 위에 설 바로가기들**이다 (FR-56) — 앱이 하나만 들고
    /// 모든 패널에 같은 것을 내려보낸다. 트리는 저장소 타입을 모르고 경로 목록만 본다.
    ///
    /// `drives`도 같은 모양이다 (T4) — 드라이브 줄과 그 연결 상태를 앱이 워커로 만들어
    /// 내려보낸다. 트리가 각자 조회하지 않는 이유는 패널마다 트리가 있어 조회가
    /// 되풀이되고, 연결 상태가 패널마다 갈리면 같은 드라이브에 X가 있는 트리와 없는
    /// 트리가 한 화면에 서기 때문이다. 원격 트리에는 쓰이지 않는다(빈 슬라이스여도 된다)
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        source: TreeSource<'_>,
        favorites: &[FavoriteEntry],
        drives: &[DriveRow],
        icons: &mut IconCache,
        textures: &mut IconTextures,
    ) -> TreeOutcome {
        self.poll();
        let mut outcome = TreeOutcome::default();
        let ctx = ui.ctx().clone();
        let himl = icons.himl();
        let mut row = RowCtx {
            textures,
            ctx: &ctx,
            himl,
        };
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| match source {
                TreeSource::Local => {
                    // 즐겨찾기는 **로컬 트리에만** 선다 (사용자 결정 — 원격은 제외)
                    self.show_favorites(ui, favorites, &mut outcome, icons, &mut row);
                    // 드라이브 줄은 **앱이 워커로 만들어 내려보낸다** — 트리는 패널마다
                    // 있어 각자 조회하면 셸·네트워크 왕복이 그만큼 되풀이된다 (T4)
                    for drive in drives {
                        self.show_node(
                            ui,
                            &drive.path,
                            &drive.label,
                            Some(drive),
                            &mut outcome,
                            icons,
                            &mut row,
                        );
                    }
                }
                TreeSource::Remote { conn, root, cache } => {
                    // 원격 트리에는 즐겨찾기가 없다 — 로컬에서 열어 둔 메뉴가 남아 있으면
                    // 여기서 비운다. 안 그러면 로컬 탭으로 돌아올 때 옛 메뉴가 되살아난다
                    self.menu_at = None;
                    self.menu_opened_this_frame = false;
                    // 원격은 서버 아이콘을 얻을 수 없다 — 모든 줄에 같은 폴더 아이콘을 쓴다
                    // (사용자 결정)
                    let remote = RemoteRowCtx {
                        conn,
                        cache,
                        folder: icons.dir_icon(),
                    };
                    self.show_remote_node(ui, &root, 0, &mut outcome, &mut row, &remote);
                }
            });
        // 메뉴는 **스크롤 영역 밖**에 그린다 — 안에 그리면 스크롤에 딸려가고 잘린다
        self.show_menu(ui, favorites, &mut outcome);
        outcome
    }

    /// 우클릭 메뉴 한 장 (FR-56) — 대상이 트리 노드면 `즐겨찾기`, 즐겨찾기 줄이면 `해제`다.
    ///
    /// 원격 목록 메뉴(`ui::remote_menu`)와 **부품을 나누지 않는다**(plan 비추상화 선언) —
    /// 다루는 것도 항목도 달라서다. 다만 화면 밖으로 나가지 않게 당기는 계산만은 같은
    /// 함수(`ui::menu::clamp_menu_pos`)를 쓴다
    pub(super) fn show_menu(
        &mut self,
        ui: &mut egui::Ui,
        favorites: &[FavoriteEntry],
        outcome: &mut TreeOutcome,
    ) {
        let Some((at, target)) = self.menu_at.clone() else {
            return;
        };
        // 이 메뉴는 한 줄뿐이라 줄 사이 간격이 없다
        let size = egui::vec2(MENU_WIDTH, theme::MENU_ITEM_HEIGHT)
            + crate::ui::menu::menu_frame_pad(ui.style());
        let viewport = ui.ctx().input(|input| input.viewport_rect());
        let at = clamp_menu_pos(viewport, crate::ui::egui_view::pos2(at), size);
        let mut chosen = None;
        let response = egui::Area::new(ui.id().with("트리 메뉴"))
            .order(egui::Order::Foreground)
            .fixed_pos(at)
            .show(ui.ctx(), |ui| {
                // 모서리는 적지 않는다 — `Frame::menu`가 테마의 공통 값을 읽는다
                // (`theme::MENU_CORNER_RADIUS`)
                egui::Frame::menu(ui.style())
                    .fill(theme::SURFACE_BG)
                    .stroke(egui::Stroke::new(
                        theme::MENU_FRAME_STROKE,
                        theme::PANE_BORDER,
                    ))
                    .show(ui, |ui| {
                        ui.set_width(MENU_WIDTH);
                        match &target {
                            MenuTarget::Node(path) => {
                                // 이미 담긴 폴더면 비활성 — 눌러도 되지 않는 것을 눌리게 두면
                                // 사용자는 눌렀다가 아무 일도 안 일어나는 것을 본다
                                let enabled = !favorites.iter().any(|e| &e.path == path);
                                if widgets::menu_row(ui, crate::i18n::tree_favorite_add(), enabled)
                                {
                                    chosen = Some(FavoriteAction::Add(path.clone()));
                                }
                            }
                            MenuTarget::Favorite(path) => {
                                if widgets::menu_row(ui, crate::i18n::tree_favorite_remove(), true)
                                {
                                    chosen = Some(FavoriteAction::Remove(path.clone()));
                                }
                            }
                        }
                    });
            })
            .response;

        // 바깥을 누르거나 Esc면 닫는다 — 메뉴가 화면에 눌어붙지 않게 한다.
        //
        // **막 연 프레임은 세지 않는다** — 그 프레임의 클릭은 이 메뉴를 연 우클릭 자신이라,
        // 메뉴가 클릭 자리를 품지 못하면(가장자리라 안으로 당겨진 경우) 곧바로 자기를 닫는다
        let just_opened = std::mem::take(&mut self.menu_opened_this_frame);
        let outside = !just_opened
            && ui.input(|input| {
                input.pointer.any_click()
                    && input
                        .pointer
                        .interact_pos()
                        .is_none_or(|pos| !response.rect.contains(pos))
            });
        let escape = ui.input(|input| input.key_pressed(egui::Key::Escape));
        if chosen.is_some() || outside || escape {
            self.menu_at = None;
        }
        outcome.favorite = chosen;
    }

    /// 즐겨찾기 줄들과 그 아래를 가르는 구분선 (FR-56).
    ///
    /// **비어 있으면 줄도 구분선도 그리지 않는다**(사용자 결정) — 쓰지 않는 사람의 화면에
    /// 빈 자리가 남지 않는다. 항목은 폴더 이름만 보이고 전체 경로는 툴팁이 든다 —
    /// 트리 폭이 200px이라 경로를 그대로 적으면 대부분 잘린다
    pub(super) fn show_favorites(
        &mut self,
        ui: &mut egui::Ui,
        favorites: &[FavoriteEntry],
        outcome: &mut TreeOutcome,
        icons: &mut IconCache,
        row: &mut RowCtx<'_>,
    ) {
        if favorites.is_empty() {
            return;
        }
        // 목록 위 제목 — 흐린 작은 글씨다(사용자 결정). 폴더 구역에는 제목을 두지 않는다
        ui.label(
            egui::RichText::new(crate::i18n::tree_favorites_title())
                .size(FAVORITES_TITLE_PX)
                .color(theme::TEXT_MUTED),
        );
        // 놓일 자리를 계산하려면 줄이 어디에 그려졌는지 알아야 한다 — 그리면서 모은다
        let mut row_rects: Vec<egui::Rect> = Vec::with_capacity(favorites.len());
        // 사용자 항목이 하나뿐이면 끌어도 옮길 자리가 없다
        let draggable = favorites.iter().filter(|entry| entry.removable).count() > 1;

        for (index, entry) in favorites.iter().enumerate() {
            let path = &entry.path;
            let choice = TreeChoice::Local(path.clone());
            let is_selected = self.selected.as_ref() == Some(&choice);
            let icon = self.icon_for(path, icons);
            // 기본 항목은 셸 표시 이름(`바탕 화면`), 사용자 항목은 폴더명이다
            let label = match &entry.label {
                Some(label) => label.clone(),
                None => display_name(path),
            };
            // 펼침 화살표가 없는 줄이라 그 자리만큼 들여쓴다 — 하위 없는 트리 잎과 같은 자리다
            ui.horizontal(|ui| {
                ui.add_space(ui.spacing().indent);
                let response = tree_row(
                    ui,
                    row,
                    icon,
                    &label,
                    RowLook {
                        selected: is_selected,
                        dimmed: entry.missing,
                        // **기본 두 줄은 끌 수 없다** — 언제나 맨 위다 (FR-56)
                        draggable: draggable && entry.removable,
                        ..Default::default()
                    },
                )
                .on_hover_text(path.to_string_lossy());
                row_rects.push(response.rect);
                // **가리키는 폴더가 없으면 눌러도 이동하지 않는다** (FR-56) — 없는 곳으로
                // 옮기려다 실패하는 것보다 흐린 글씨로 「지금은 갈 수 없다」를 보이는 편이 낫다.
                // 줄 자체는 남겨 두어 사용자가 우클릭 `해제`로 직접 뺄 수 있다
                if response.clicked() && !entry.missing {
                    self.select(choice, outcome);
                }
                // 즐겨찾기 줄의 메뉴는 `해제` 하나다 (FR-56).
                // **기본 항목에는 메뉴 자체를 띄우지 않는다**(사용자 결정: 해제할 수 없음) —
                // 그 줄만 빼고 빈 상자를 띄우면 눌러도 아무 일이 없는 화면이 된다
                if entry.removable
                    && response.secondary_clicked()
                    && let Some(at) = response.interact_pointer_pos()
                {
                    self.menu_at = Some((
                        crate::ui::egui_view::point(at),
                        MenuTarget::Favorite(path.clone()),
                    ));
                    self.menu_opened_this_frame = true;
                }
                // 끌기 시작 — 임계를 넘기 전에는 아직 클릭일 수 있다
                if response.drag_started()
                    && let Some(at) = response.interact_pointer_pos()
                {
                    self.favorite_drag = Some(FavoriteDrag {
                        from: index,
                        start: at,
                        active: false,
                    });
                }
                if response.dragged()
                    && let (Some(drag), Some(at)) =
                        (self.favorite_drag.as_mut(), response.interact_pointer_pos())
                    && (at - drag.start).length() >= widgets::DRAG_THRESHOLD
                {
                    drag.active = true;
                }
            });
        }
        self.finish_favorite_drag(ui, favorites, &row_rects, outcome);
        ui.separator();
    }

    /// 끌던 즐겨찾기를 놓은 자리를 계산해 조작을 올린다. 끄는 중이면 놓일 자리에 선을 긋는다.
    ///
    /// **기본 두 줄은 놓을 자리에서 빠진다** (FR-56) — 그 둘은 언제나 맨 위이고, 사용자
    /// 항목을 그 위로 끌어도 맨 앞 사용자 자리에 놓인다
    pub(super) fn finish_favorite_drag(
        &mut self,
        ui: &egui::Ui,
        favorites: &[FavoriteEntry],
        row_rects: &[egui::Rect],
        outcome: &mut TreeOutcome,
    ) {
        let Some(drag) = self.favorite_drag.as_ref() else {
            return;
        };
        if !drag.active {
            // 임계를 못 넘은 제스처 — 클릭으로 이미 처리됐다
            if ui.input(|input| !input.pointer.any_down()) {
                self.favorite_drag = None;
            }
            return;
        }
        let (Some(first_user), Some(from), Some(at)) = (
            favorites.iter().position(|entry| entry.removable),
            user_index(favorites, drag.from),
            ui.input(|input| input.pointer.interact_pos()),
        ) else {
            self.favorite_drag = None;
            return;
        };
        // 위 고리가 줄마다 하나씩 담으므로 `row_rects`는 `favorites`와 길이가 같고,
        // `first_user`는 그 `favorites`에서 찾은 자리라 언제나 범위 안이다
        let user_rects = &row_rects[first_user..];
        let insert_at = insert_index_at(at.y, user_rects);
        if let Some(line_y) = insert_line_y(insert_at, user_rects) {
            let full = ui.max_rect();
            ui.painter().rect_filled(
                egui::Rect::from_min_size(
                    egui::pos2(full.left(), line_y - widgets::INSERT_LINE_HEIGHT / 2.0),
                    egui::vec2(full.width(), widgets::INSERT_LINE_HEIGHT),
                ),
                0.0,
                theme::ACCENT,
            );
        }
        if ui.input(|input| !input.pointer.any_down()) {
            if let Some(to) = widgets::reorder_target(from, insert_at) {
                outcome.favorite = Some(FavoriteAction::Reorder { from, to });
            }
            self.favorite_drag = None;
        }
    }

    /// 원격 노드 하나와 (펼쳐져 있으면) 그 하위를 그린다.
    ///
    /// 하위 목록은 캐시에서만 읽는다 — 없으면 요청을 올려보내고 이번 프레임에는 `읽는 중…`을
    /// 보인다. 조회가 도는 동안에도 이 트리는 계속 그려지므로 목록·다른 패널이 멈추지 않는다
    /// (Acceptance ③)
    pub(super) fn show_remote_node(
        &mut self,
        ui: &mut egui::Ui,
        path: &RemotePath,
        depth: usize,
        outcome: &mut TreeOutcome,
        row: &mut RowCtx<'_>,
        remote: &RemoteRowCtx<'_>,
    ) {
        let RemoteRowCtx {
            conn,
            cache,
            folder,
        } = *remote;
        let choice = TreeChoice::Remote(path.clone());
        let is_selected = self.selected.as_ref() == Some(&choice);
        let label = remote_display_name(path);

        // 하위 폴더가 없다고 확인된 노드, 그리고 **상한까지 내려온 노드**는 펼침 화살표를
        // 그리지 않는다 — 후자는 순환 링크를 끊는 자리다 (plan Edge Case)
        if !can_expand(depth)
            || matches!(cache.node(conn, path), Some(TreeNode::Loaded(children)) if children.is_empty())
        {
            ui.horizontal(|ui| {
                ui.add_space(ui.spacing().indent);
                if tree_row(
                    ui,
                    row,
                    folder,
                    &label,
                    RowLook {
                        selected: is_selected,
                        ..Default::default()
                    },
                )
                .clicked()
                {
                    self.select(choice, outcome);
                }
            });
            return;
        }

        let id = ui.make_persistent_id(path.as_str());
        // 뿌리는 펼친 채로 시작한다 — 원격 트리를 켜자마자 접힌 줄 하나만 보이면
        // 한 번 더 눌러야 무엇이 있는지 알 수 있다(로컬은 드라이브가 여럿이라 접어 둔다)
        let header = CollapsingState::load_with_default_open(ui.ctx(), id, depth == 0).show_header(
            ui,
            |ui| {
                if tree_row(
                    ui,
                    row,
                    folder,
                    &label,
                    RowLook {
                        selected: is_selected,
                        ..Default::default()
                    },
                )
                .clicked()
                {
                    self.select(choice, outcome);
                }
            },
        );
        header.body(|ui| {
            match cache.node(conn, path) {
                Some(TreeNode::Loaded(children)) => {
                    // 자식 경로를 먼저 뜬다 — 아래 재귀가 `cache`를 다시 빌린다
                    let paths: Vec<RemotePath> = children
                        .iter()
                        .map(|entry| path.join(&entry.name))
                        .collect();
                    for child in paths {
                        self.show_remote_node(ui, &child, depth + 1, outcome, row, remote);
                    }
                }
                Some(TreeNode::Failed(detail)) => {
                    // 그 노드만 사유를 보이고 트리는 그대로 둔다 (plan Edge Case).
                    // 사유는 이미 완결된 문장이라 앞에 말을 덧붙이지 않는다(quality 리뷰 m1)
                    ui.colored_label(theme::ERROR_TEXT, detail);
                }
                Some(TreeNode::Loading) => {
                    ui.colored_label(theme::TEXT_MUTED, crate::i18n::tree_loading());
                }
                None => {
                    ui.colored_label(theme::TEXT_MUTED, crate::i18n::tree_loading());
                    if needs_children(cache, conn, path) {
                        outcome.requests.push(TreeRequest::Remote {
                            conn,
                            path: path.clone(),
                        });
                    }
                }
            }
        });
    }

    /// 하위 1단계를 워커 스레드로 읽는다 — 패널이 `TreeRequest::Local`을 받아 되돌려준다
    pub fn start_local_load(&mut self, path: PathBuf, ctx: &egui::Context) {
        self.start_load(path, ctx);
    }

    /// 노드 하나와 (펼쳐져 있으면) 그 하위를 그린다.
    ///
    /// **드라이브 뿌리와 하위 폴더가 같은 이 함수를 지난다** — `drive`가 그 둘을 가른다.
    /// 뿌리 호출은 `Some`이라 아이콘을 워커가 준 값에서 얻고, 하위 재귀 호출은 `None`이라
    /// 지금처럼 `icon_for`로 UI 스레드에서 얻는다(하위는 로컬 경로라 대개 빠르다).
    /// 연결 끊김 배지도 이 갈림에서 켜진다 — 그것을 그리는 것은 T5의 몫이다
    #[allow(clippy::too_many_arguments)]
    pub(super) fn show_node(
        &mut self,
        ui: &mut egui::Ui,
        path: &Path,
        label: &str,
        drive: Option<&DriveRow>,
        outcome: &mut TreeOutcome,
        icons: &mut IconCache,
        row: &mut RowCtx<'_>,
    ) {
        let choice = TreeChoice::Local(path.to_path_buf());
        let is_selected = self.selected.as_ref() == Some(&choice);
        // 드라이브 뿌리는 워커가 준 아이콘과 연결 상태를 쓰고, 하위 폴더는 종전처럼
        // UI 스레드에서 아이콘을 얻고 배지도 없다 (T4·T5)
        let (icon, offline) = match drive {
            Some(drive) => (drive.icon, drive.offline),
            None => (self.icon_for(path, icons), false),
        };

        // 하위 폴더가 없다고 확인된 노드는 펼침 화살표를 그리지 않는다
        // (하위가 없으면 화살표를 그리지 않는다). 화살표 자리만큼 들여쓴다
        if matches!(self.nodes.get(path), Some(Node::Loaded(children)) if children.is_empty()) {
            ui.horizontal(|ui| {
                ui.add_space(ui.spacing().indent);
                let response = tree_row(
                    ui,
                    row,
                    icon,
                    label,
                    RowLook {
                        selected: is_selected,
                        offline,
                        ..Default::default()
                    },
                );
                if response.clicked() {
                    self.select(choice, outcome);
                }
                self.open_node_menu(&response, path);
            });
            return;
        }

        let id = ui.make_persistent_id(path);
        let header =
            CollapsingState::load_with_default_open(ui.ctx(), id, false).show_header(ui, |ui| {
                let response = tree_row(
                    ui,
                    row,
                    icon,
                    label,
                    RowLook {
                        selected: is_selected,
                        offline,
                        ..Default::default()
                    },
                );
                if response.clicked() {
                    self.select(choice, outcome);
                }
                self.open_node_menu(&response, path);
            });
        header.body(|ui| {
            // 이 클로저는 펼쳐졌을 때만 호출된다 — 여기가 지연 열거의 시작점이다
            let started = self.nodes.contains_key(path);
            let children = match self.nodes.get(path) {
                Some(Node::Loaded(children)) => Some(Rc::clone(children)),
                _ => None,
            };
            if !started {
                outcome
                    .requests
                    .push(TreeRequest::Local(path.to_path_buf()));
            }
            match children {
                Some(children) => {
                    for child in children.iter() {
                        // 하위는 셸 이름이 아니라 폴더명이다 — 탐색기도 그렇게 보인다
                        let child_label = display_name(child);
                        self.show_node(ui, child, &child_label, None, outcome, icons, row);
                    }
                }
                None => {
                    ui.colored_label(theme::TEXT_MUTED, crate::i18n::tree_loading());
                }
            }
        });
    }

    /// 트리 노드 줄에서 우클릭이 있었으면 그 자리에 메뉴를 연다 (FR-56).
    ///
    /// 잎 노드와 펼칠 수 있는 노드 두 자리에서 같은 판정을 하므로 한 곳에 둔다 —
    /// 어느 한쪽만 고쳐 메뉴가 안 열리는 줄이 생기지 않게 한다
    pub(super) fn open_node_menu(&mut self, response: &egui::Response, path: &Path) {
        if response.secondary_clicked()
            && let Some(at) = response.interact_pointer_pos()
        {
            self.menu_at = Some((
                crate::ui::egui_view::point(at),
                MenuTarget::Node(path.to_path_buf()),
            ));
            self.menu_opened_this_frame = true;
        }
    }

    /// 하위 1단계를 워커 스레드로 읽는다.
    /// UI 스레드에서 직접 읽으면 항목이 많은 폴더나 응답이 느린 네트워크 드라이브에서 창이 멈춘다
    pub(super) fn start_load(&mut self, path: PathBuf, ctx: &egui::Context) {
        self.nodes.insert(path.clone(), Node::Loading);
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let show_hidden = self.show_hidden;
        let show_system = self.show_system;
        std::thread::spawn(move || {
            let children = match enumerate_dir(&path) {
                EnumOutcome::Ok(entries) => child_dirs(&path, entries, show_hidden, show_system),
                // 접근 거부·삭제·오류 — 하위 없음으로 다룬다
                _ => Vec::new(),
            };
            // 수신부가 이미 사라졌으면(앱 종료) 전송 실패는 무해하다
            let _ = tx.send((path, children));
            ctx.request_repaint();
        });
    }
}

/// 메뉴 한 줄 — 눌렸으면 `true`. 비활성 줄은 흐리게 그리고 클릭을 받지 않는다.
///
/// 원격 목록 메뉴의 같은 이름 함수와 값·모양을 맞췄다(plan 4-D) — 부품을 공유하지 않는
/// 이유는 그 모듈 주석과 같다(대상·항목이 다르다)
/// 줄을 그리는 데 필요한 것들 — 세 값이 늘 함께 다녀 한 자리에 묶었다.
///
/// 트레이트가 아니라 평범한 구조체다(계획 비추상화 선언) — 갈아 끼울 구현이 없고,
/// 묶는 목적은 재귀 호출마다 같은 셋을 늘어놓지 않는 것뿐이다
pub(super) struct RowCtx<'a> {
    pub(super) textures: &'a mut IconTextures,
    pub(super) ctx: &'a egui::Context,
    pub(super) himl: HIMAGELIST,
}

pub(super) fn tree_row(
    ui: &mut egui::Ui,
    row: &mut RowCtx<'_>,
    icon: i32,
    label: &str,
    look: RowLook,
) -> egui::Response {
    let RowLook {
        selected,
        offline,
        dimmed,
        draggable,
    } = look;
    let height = ui.spacing().interact_size.y.max(ROW_ICON);
    let sense = if draggable {
        egui::Sense::click_and_drag()
    } else {
        egui::Sense::click()
    };
    let (rect, response) = ui.allocate_at_least(egui::vec2(ui.available_width(), height), sense);
    if selected || response.hovered() {
        let fill = if selected {
            ui.visuals().selection.bg_fill
        } else {
            ui.visuals().widgets.hovered.bg_fill
        };
        ui.painter().rect_filled(rect, 2.0, fill);
    }
    // 키보드 포커스도 눈에 보여야 한다 — `Sense::click()`이 Tab 이동과 Space·Enter 활성화를
    // 함께 주는데(egui `sense.rs`), 표식이 없으면 지금 어느 줄에 있는지 알 수 없다.
    // 종전 `selectable_label`은 egui가 포커스 테두리를 그려 주던 자리다
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            2.0,
            ui.visuals().selection.stroke,
            egui::StrokeKind::Inside,
        );
    }
    // 아이콘 자리는 텍스처가 있든 없든 같다 — 배지가 그 자리에 겹치므로 밖에서 정한다
    let icon_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left(), rect.center().y - ROW_ICON / 2.0),
        egui::vec2(ROW_ICON, ROW_ICON),
    );
    if let Some(tex) = row.textures.get(row.ctx, row.himl, icon) {
        // painter를 다시 얻는다 — textures가 ui를 빌리는 사이 앞의 painter가 무효화된다
        ui.painter().image(
            tex.id(),
            icon_rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
    }
    // 연결 끊김 배지는 **아이콘 자리 안에** 겹친다 (FR-9) — 자리를 따로 계산하면 어긋난다.
    //
    // **텍스처와 묶지 않는다**: 아이콘 변환은 실패할 수 있고 `IconTextures`가 몇 번 다시
    // 시도하지만 **늘 실패하는 자리는 끝내 포기한다** — 묶어 두면 그 드라이브는 아이콘도
    // 배지도 없어 **끊긴 것을 화면으로 알 수 없다**(이 기능의 목적이 통째로 무력해진다).
    // 텍스처는 대개 몇 프레임 안에 올라오므로 배지만 보이는 프레임은 스쳐 지나가고,
    // 끝내 실패한 자리에서는 아무것도 없는 것보다 배지만이라도 보이는 편이 낫다
    // (2026-08-17 판정 — plan T5 Edge)
    if offline {
        draw_offline_badge(ui.painter(), icon_rect);
    }
    let text_color = if selected {
        ui.visuals().selection.stroke.color
    } else if dimmed {
        // 새 색을 만들지 않는다 — 목록의 잘라내기·숨김 항목이 쓰는 흐린 토큰 그대로다
        theme::TEXT_DIM
    } else {
        ui.visuals().text_color()
    };
    ui.painter().text(
        egui::pos2(rect.left() + ROW_ICON + ROW_ICON_GAP, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::TextStyle::Body.resolve(ui.style()),
        text_color,
    );
    response
}

/// 마우스 y가 줄들 사이 어디에 놓이는가 — `0..=rects.len()`.
/// 줄 가운데를 지났으면 그 줄 아래로 본다
pub(super) fn insert_index_at(y: f32, rects: &[egui::Rect]) -> usize {
    rects.iter().filter(|rect| y > rect.center().y).count()
}

/// 그 삽입 자리에 그을 가로선의 y — 줄이 하나도 없으면 `None`
pub(super) fn insert_line_y(insert_at: usize, rects: &[egui::Rect]) -> Option<f32> {
    match insert_at {
        0 => Some(rects.first()?.top()),
        _ => Some(rects.get(insert_at - 1)?.bottom()),
    }
}

/// 연결 끊김 배지 — 아이콘 오른쪽 아래에 겹치는 **채워진 빨간 원과 흰 X** (FR-9).
///
/// 셸에 이 오버레이를 물어보는 길이 없어 직접 그린다 — `SHGFI_OVERLAYINDEX`·
/// `SHGFI_ADDOVERLAYS`를 경로와 PIDL 두 경로로 물어도 끊긴 드라이브의 오버레이 인덱스가
/// 전부 0으로 왔다(2026-08-17 실측). 아이콘 글꼴을 쓰지 않는 이유는 phosphor regular의
/// `X_CIRCLE`이 윤곽선이라 이 크기에서 탐색기의 채워진 배지와 다르게 읽히기 때문이다
pub(super) fn draw_offline_badge(painter: &egui::Painter, icon_rect: egui::Rect) {
    let diameter = icon_rect.height() * BADGE_RATIO;
    let radius = diameter / 2.0;
    // 배지의 오른쪽·아래 끝을 아이콘의 오른쪽·아래 끝에 맞춘다 — 아이콘 **안쪽**에
    // 들어가고 밖으로 넘치지 않는다(탐색기 실측: 두 오른쪽 끝이 같은 자리다)
    let center = egui::pos2(icon_rect.right() - radius, icon_rect.bottom() - radius);
    painter.circle_filled(center, radius, theme::OFFLINE_BADGE);
    let arm = diameter * BADGE_MARK_RATIO / 2.0;
    let stroke = egui::Stroke::new(diameter * BADGE_STROKE_RATIO, egui::Color32::WHITE);
    painter.line_segment(
        [
            egui::pos2(center.x - arm, center.y - arm),
            egui::pos2(center.x + arm, center.y + arm),
        ],
        stroke,
    );
    painter.line_segment(
        [
            egui::pos2(center.x - arm, center.y + arm),
            egui::pos2(center.x + arm, center.y - arm),
        ],
        stroke,
    );
}
