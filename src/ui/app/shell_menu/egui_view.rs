use super::*;
use eframe::egui;

/// 지금 열려 있는 Win11 모양 컨텍스트 메뉴 한 판 (FR-8).
///
/// **셸 인터페이스는 들지 않는다** — 그것은 셸 메뉴 워커가 쥐고(`fs::shell_menu_worker`),
/// 이 판은 그 워커가 매긴 **번호**(`ticket`)로 자기 메뉴를 가리킨다. 아이콘 텍스처는 이 판에서만
/// 쓰는 그림이라 함께 버린다.
///
/// **처음에는 뼈대다**(2026-09-29) — 앱이 세우는 줄과 `불러오는 중…` 한 줄로 곧바로 뜨고,
/// 워커가 셸 항목을 보내오면 그것으로 다시 짠다(`pump_shell_menu`).
///
/// 하위 메뉴는 **펼친 하나만** 든다 — 셸 메뉴는 두 단계를 넘지 않고, 여러 개를 동시에 펼치는
/// 것은 어느 것이 열려 있는지 화면에서 읽기 어렵다
pub(crate) struct OpenShellMenu {
    /// 워커에 이 판을 연 번호 — 응답·펼치기·실행이 이 번호로 이 판을 가리킨다
    pub(super) ticket: u64,
    /// 셸 항목이 어디까지 왔는가
    pub(super) shell: ShellState,
    /// 워커에 열기를 보낸 때 — 시한(D10)과 계측이 쓴다
    pub(super) requested_at: std::time::Instant,
    /// 셸 하위 메뉴를 채우는 중인가 — 그동안 스스로 다시 그린다
    pub(super) submenu_loading: bool,
    /// 셸 항목이 오면 다시 짤 재료 — 열 때 정한 앱 줄·빈 곳 여부·업로드 가능 여부
    pub(super) app_rows: Vec<(shell_context_menu::AppMenuItem, bool)>,
    pub(super) background: bool,
    /// 상위 목록에 그릴 줄들 — 표준 차례로 세운 셸 항목과 앱이 세운 줄이 섞여 있다
    pub(super) rows: Vec<crate::ui::shell_context_menu::ShellMenuRow>,
    /// `앱 확장` 하위 메뉴에 모은 줄들과 **셸이 준 원래 자리** — 그 자리로 아이콘을 찾는다
    pub(super) extensions: Vec<(crate::fs::shell_menu::ShellMenuItem, usize)>,
    /// `압축 풀기` 하위에 모은 셸 줄들 — 압축 묶음과 같은 처리다(D14)
    pub(super) extractions: Vec<crate::fs::shell_menu::ShellMenuItem>,
    /// `다음으로 압축` 하위에 모은 셸 줄들 — **원래 자리를 들지 않는다**(D14).
    ///
    /// `ShellMenuItem`이 자기 비트맵을 이미 들고 있어 그 묶음만으로 캐시를 다시 올린다
    pub(super) compressions: Vec<crate::fs::shell_menu::ShellMenuItem>,
    /// 셸이 준 원래 목록과 1:1로 정렬된 아이콘 캐시 — 찾을 때는 `origin`을 쓴다
    pub(super) icons: crate::ui::shell_context_menu::MenuIcons,
    /// 펼쳐 둔 하위 메뉴 — 셸의 것과 **우리가 모은 넷**(`앱 확장`·`다음으로 압축`·`압축 풀기`·
    /// `업로드`) 중 하나다. 앞의 셋은 재료가 셸 항목이라 `Virtual`로 함께 들지만 `업로드`는
    /// 앱이 모은 글자 목록이라 변형이 따로다(`OpenSubmenu::Upload`의 doc 참조)
    pub(super) submenu: Option<OpenSubmenu>,
    /// 펼쳐 둔 하위 메뉴가 붙을 **줄의 위쪽 y** (2026-08-26).
    ///
    /// 펼칠 때 저장한다 — 포인터가 하위 팝업으로 가면 부모 줄 얹힘이 끊겨 그 값을 다시
    /// 받을 수 없다. 하위 메뉴가 없을 때는 쓰이지 않는다
    pub(super) submenu_top: f32,
    /// 메뉴가 뜬 자리 (논리 pt)
    pub(super) pos: egui::Pos2,
    /// 이 메뉴가 대상으로 삼은 폴더와 항목들 — 마지막 줄이 그대로 다시 쓴다
    pub(super) folder: std::path::PathBuf,
    pub(super) items_paths: Vec<std::path::PathBuf>,
    /// `items_paths`와 같은 차례로 그 항목이 폴더인가 — `업로드`가 디스크에 묻지 않고 쓴다
    pub(super) items_dirs: Vec<bool>,
    /// 업로드 하위 메뉴에 세울 원격 탭들 (2026-08-28).
    ///
    /// **메뉴를 열 때 한 번 굳힌다** — 매 프레임 다시 모으면 탭 목록을 프레임마다 훑고,
    /// 고른 자리 번호가 그 사이 바뀐 목록을 가리킬 수 있다(즐겨찾기·클립보드와 같은 판단)
    pub(super) uploads: Vec<super::super::UploadTarget>,
    /// `즐겨찾기에 추가`가 담을 폴더 — 그 줄이 비활성이면 `None`이다.
    ///
    /// **메뉴를 열 때 한 번 정한다** — 매 프레임 다시 재면 즐겨찾기 목록을 프레임마다 훑게 된다
    pub(super) favorite: Option<std::path::PathBuf>,
    /// `새 탭에서 열기`가 열 폴더 — 대상이 없으면 그 줄 자체가 서지 않아 `None`이다
    pub(super) new_tab: Option<std::path::PathBuf>,
    /// 아이콘 줄 판정에 쓰는 상태
    pub(super) state: crate::ui::shell_context_menu::MenuState,
    /// **이 메뉴를 연 프레임인가** — 그 프레임의 클릭은 바깥 클릭으로 세지 않는다.
    ///
    /// 메뉴는 우클릭한 그 프레임에 열리고 곧바로 그려지는데, 그 우클릭이 아직 이번 프레임의
    /// 입력에 남아 있다. 메뉴가 커서 자리에 그대로 뜨면 클릭 지점이 메뉴 안이라 넘어가지만,
    /// **화면 끝이라 메뉴가 안쪽으로 당겨지면**(`clamp_menu_pos`) 클릭 지점이 메뉴 밖이 되어
    /// 뜨자마자 닫혔다 (2026-08-22 사용자 보고 — "다시 열면 바로 닫힘")
    pub(super) just_opened: bool,
}

impl OpenShellMenu {
    /// 워커가 보낸 셸 항목으로 뼈대를 다시 짠다 — 열 때 굳힌 재료를 그대로 쓴다.
    ///
    /// 펼쳐 둔 하위 메뉴는 `settle_submenu`가 가른다(D11)
    pub(crate) fn fill(
        &mut self,
        ctx: &egui::Context,
        items: Vec<crate::fs::shell_menu::ShellMenuItem>,
        verbs: Vec<Option<String>>,
    ) {
        let wait = self.requested_at.elapsed();
        let t_icons = std::time::Instant::now();
        // 셸이 준 원래 목록 — **아이콘 캐시가 이것과 1:1로 정렬된다**. 아래에서 줄을
        // 고르고 재정렬해도 그림은 이 자리(`origin`)로 찾는다
        let icons = shell_context_menu::MenuIcons::build(ctx, &items);
        let d_icons = t_icons.elapsed();
        let t_arrange = std::time::Instant::now();
        // verb는 워커가 `items`와 1:1로 읽어 왔다 — 명령 번호로 제 짝을 찾는다
        let verb_of = |id: u32| {
            items
                .iter()
                .position(|item| !item.separator && item.id == id)
                .and_then(|index| verbs.get(index).cloned().flatten())
        };
        let arranged = arrange(
            &items,
            verb_of,
            self.background,
            &self.app_rows,
            !self.uploads.is_empty(),
        );
        let d_arrange = t_arrange.elapsed();
        // **경로·파일 이름은 싣지 않는다** — 이 기록은 그대로 밖으로 나갈 수 있다
        crate::perf::log(|| {
            let ms = |d: std::time::Duration| d.as_secs_f32() * 1000.0;
            format!(
                "menu sel={} rows={} | wait={:.1} icons={:.1} arrange={:.1} (ms)",
                self.items_paths.len(),
                items.len(),
                ms(wait),
                ms(d_icons),
                ms(d_arrange),
            )
        });
        self.rows = arranged.rows;
        self.extensions = arranged.extensions;
        self.compressions = arranged.compressions;
        self.extractions = arranged.extractions;
        self.icons = icons;
        self.shell = ShellState::Ready;
        self.submenu = settle_submenu(self.submenu.take());
    }

    /// 셸이 메뉴를 주지 못했거나 시한이 지났다 — `불러오는 중…` 줄만 걷는다(D2·D10)
    pub(crate) fn fail(&mut self) {
        self.rows = without_loading(std::mem::take(&mut self.rows));
        self.shell = ShellState::Failed;
    }
}

/// 이번 프레임이 끝난 뒤 띄울 **종전 표준 메뉴** 한 건 (FR-8 재개정).
///
/// `기본 메뉴`를 누르면 우리 메뉴를 닫고 이 값을 세운다. 실제로 띄우는 것은
/// [`take_ready`]가 「띄울 차례」라고 할 때다
pub(crate) struct PendingShowMore {
    pub folder: std::path::PathBuf,
    pub items: Vec<std::path::PathBuf>,
    pub pos: egui::Pos2,
    /// **화면에 실제로 나타나기(present)를 기다릴 프레임 수** — [`SHOW_MORE_SKIP_FRAMES`].
    ///
    /// 0이 되어야 띄운다
    pub skip_frames: u8,
}

/// 띄울 차례면 값을 꺼내고, 아니면 한 프레임 줄인다 (FR-8 재개정).
///
/// **호출부가 이 함수만 부른다** — 필드를 직접 만지면 시험이 값 전이만 재고 **호출부의
/// 오배선은 못 잡는다**. 그 경계를 함수로 두면 둘 다 이 자리에서 막힌다
pub(crate) fn take_ready(pending: &mut Option<PendingShowMore>) -> Option<PendingShowMore> {
    match pending.as_mut() {
        Some(it) if it.skip_frames > 0 => {
            it.skip_frames -= 1;
            None
        }
        _ => pending.take(),
    }
}

impl ExplorerApp {
    /// 아이콘 줄에서 고른 것을 수행한다 (FR-8·FR-64).
    ///
    /// **넷 다 앱이 자체 기능으로 한다** — 셸에 넘기는 칸이 없다. 셸의 `rename`은 탐색기
    /// 자신의 목록 뷰가 처리하는 것이라 여기서 불러도 아무 일이 없고, 잘라내기·복사도
    /// verb로 부르면 셸이 자기 클립보드 상태를 쥐어 우리 화면의 잘라내기 표시와 어긋난다.
    ///
    /// **`이름 바꾸기`는 목록의 인라인 편집을 연다** (FR-64) — 여기서 셸에 거는 것이 아니라
    /// 편집을 열어 두고, 사용자가 `Enter`로 확정한 뒤에 걸린다
    pub(crate) fn apply_menu_action(
        &mut self,
        action: shell_context_menu::MenuAction,
        open: &OpenShellMenu,
        owner: windows::Win32::Foundation::HWND,
    ) {
        use shell_context_menu::MenuAction;
        let targets = &open.items_paths;
        match action {
            MenuAction::Copy => {
                // 담기지 못했으면 클립보드에는 **종전 것이 그대로** 남아 있다 —
                // 그때 잘라내기 표시를 풀면 화면과 클립보드가 어긋난다
                if crate::fs::clipboard::put(targets, false) {
                    self.clear_cut_marks();
                }
            }
            MenuAction::Cut => {
                if crate::fs::clipboard::put(targets, true) {
                    self.set_cut_marks(targets);
                }
            }
            MenuAction::Delete => {
                // **휴지통으로 보낸다** — 메뉴에는 영구 삭제를 가를 자리가 없다(탐색기와 같다).
                // 곧바로 지우는 것은 `Shift+Delete`뿐이다(FR-64)
                crate::fs::file_op::delete_items(
                    targets.clone(),
                    false,
                    owner,
                    self.file_op_tx.clone(),
                    self.repaint.clone(),
                );
            }
            MenuAction::Rename => {
                // 메뉴를 연 패널이 곧 활성 패널이다 — 우클릭이 그 패널을 활성으로 만든다.
                // 고른 것이 하나일 때만 이 칸이 열리므로(`MenuState::allows`) 첫 항목이
                // 곧 그 항목이다
                if let Some(panel) = self.command_panel_mut(None) {
                    panel.begin_rename_selected();
                }
            }
        }
    }

    /// 앱이 세운 줄에서 고른 것을 수행한다 (FR-8 재개정).
    ///
    /// 셸에 넘기는 것이 하나도 없다 — 셸이 주지 않는 항목이라 이 앱의 기능으로만 잇는다.
    ///
    /// **무엇을 걸지는 [`favorite_action_for`]가 정한다** — 그 판정을 여기 두면 `ExplorerApp`
    /// 없이는 시험할 수 없다(`app::favorites`가 같은 이유로 적용 규칙을 화면 밖에 뒀다)
    pub(crate) fn apply_app_menu_item(
        &mut self,
        ctx: &egui::Context,
        item: shell_context_menu::AppMenuItem,
        open: &OpenShellMenu,
    ) {
        match item {
            shell_context_menu::AppMenuItem::AddFavorite => {
                // **저장은 따로 부르지 않는다** — 세션을 수집할 때 `favorites.paths()`가
                // 함께 실린다(`ui::app`의 `collect_session`)
                if let Some(action) = favorite_action_for(item, open.favorite.as_deref()) {
                    self.favorites.apply(action);
                }
            }
            shell_context_menu::AppMenuItem::Paste => {
                // **마지막으로 누른 패널에 붙여넣는다** — 아래 `새 탭에서 열기`와 같은 규칙이고
                // 우클릭이 그 패널을 활성으로 만든다. `Command::ClipboardPaste`를 거치지 않는
                // 것은 그 사이에 할 일이 없어서다
                self.clipboard_paste(None);
            }
            shell_context_menu::AppMenuItem::BulkRename => {
                // 메뉴를 연 패널이 곧 활성 패널이다 — `F2`와 같은 길로 연다 (FR-73)
                self.open_bulk_rename(None, ctx);
            }
            shell_context_menu::AppMenuItem::OpenInNewTab => {
                // 메뉴를 연 패널이 곧 활성 패널이다 — 우클릭이 그 패널을 활성으로 만든다
                // (`MenuAction::Rename`이 쓰는 같은 길)
                if let Some(path) = open.new_tab.clone()
                    && let Some(panel) = self.command_panel_mut(None)
                {
                    panel.open_local_tab(path, &crate::ui::egui_view::repaint_of(ctx));
                }
            }
        }
    }

    /// 워커가 보낸 응답을 열린 메뉴에 반영한다 (FR-8 — 2026-09-29).
    ///
    /// **메뉴가 닫혀 있어도 채널은 비운다** — 닫힌 판의 응답은 쓸 곳이 없다. 기다리는 동안에는
    /// 스스로 다시 그린다: 워커는 egui를 모르고(`fs`) 입력이 없으면 프레임이 돌지 않아,
    /// 도착한 항목이 마우스를 움직일 때까지 묻힌다
    pub(crate) fn pump_shell_menu(&mut self, ctx: &egui::Context) {
        let Some(worker) = self.menu_worker.as_ref() else {
            return;
        };
        while let Some(response) = worker.try_recv() {
            let Some(open) = self.shell_menu.as_mut() else {
                continue;
            };
            if matches!(
                response,
                crate::fs::shell_menu_worker::Response::Expanded { .. }
            ) {
                if let Some(items) = accept_expanded(open.ticket, open.submenu.as_ref(), response)
                    && let Some(OpenSubmenu::Shell(handle, ..)) = open.submenu.take()
                {
                    let icons = shell_context_menu::MenuIcons::build(ctx, &items);
                    open.submenu = Some(OpenSubmenu::Shell(handle, items, icons));
                    open.submenu_loading = false;
                }
                continue;
            }
            match accept_opened(open.ticket, open.shell, response) {
                Arrival::Fill { items, verbs } => open.fill(ctx, items, verbs),
                Arrival::Fail => open.fail(),
                Arrival::Ignore => {}
            }
        }
        let Some(open) = self.shell_menu.as_mut() else {
            return;
        };
        if open.shell == ShellState::Loading && loading_expired(open.requested_at.elapsed()) {
            open.fail();
        }
        // 채우던 셸 하위 메뉴가 접히거나(다른 줄·앱 묶음) 셸 항목 도착으로 걷혔으면 더는
        // 기다리지 않는다 — 늦게 온 응답은 버려지므로 여기서 풀지 않으면 메뉴가 닫힐 때까지 깨어난다
        open.submenu_loading = submenu_still_loading(open.submenu_loading, open.submenu.as_ref());
        if open.shell == ShellState::Loading || open.submenu_loading {
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
        }
    }

    /// 우클릭 요청을 받아 Win11 모양 메뉴를 연다 (FR-8).
    ///
    /// **곧바로 뼈대로 뜬다**(2026-09-29) — 셸 항목은 워커에 청하고, 오기 전까지는 앱이 세우는
    /// 줄과 `불러오는 중…` 한 줄만 보인다. 셸이 메뉴를 주지 못하면 그 줄만 걷고 앱 줄은
    /// 남는다(`pump_shell_menu`). 워커가 없으면(창 핸들을 얻지 못함) 아무것도 열지 않는다
    pub(crate) fn open_shell_menu(&mut self, ctx: &egui::Context, request: panel::MenuRequest) {
        let Some(worker) = self.menu_worker.as_ref() else {
            return;
        };
        self.menu_ticket = self.menu_ticket.wrapping_add(1);
        let ticket = self.menu_ticket;
        worker.open(ticket, request.folder.clone(), request.items.clone());
        let background = request.items.is_empty();

        // 앱이 세우는 줄의 대상과 활성 여부는 **메뉴를 열 때 한 번** 정한다 — 매 프레임
        // 다시 재면 즐겨찾기 목록을 프레임마다 훑게 된다
        let favorites = &self.favorites;
        let favorite = favorite_target(
            &request.folder,
            &request.items,
            &request.dirs,
            // 이미 담긴 폴더면 그 줄이 비활성이다 — 트리 메뉴의 같은 규칙(D9)
            |path| favorites.contains(path),
        )
        .map(std::path::Path::to_path_buf);
        // **`새 탭에서 열기`는 대상이 없으면 줄 자체를 세우지 않는다** — 즐겨찾기 줄과 다른
        // 규칙이다(탐색기의 파일 메뉴에는 그 줄이 아예 없다)
        let new_tab =
            new_tab_target(&request.items, &request.dirs).map(std::path::Path::to_path_buf);
        // **클립보드는 메뉴를 열 때 한 번만 본다**(D8-1) — 매 프레임 재면 COM을 프레임마다
        // 문다. 담긴 것이 파일이 아니면 `None`이라 그 줄이 흐려진다
        let paste_enabled = crate::fs::clipboard::take().is_some();
        let mut app_rows = vec![
            (
                shell_context_menu::AppMenuItem::AddFavorite,
                favorite.is_some(),
            ),
            // 빈 곳 우클릭에서만 실제로 선다 — 그 게이트는 `arrange`가 진다
            (shell_context_menu::AppMenuItem::Paste, paste_enabled),
        ];
        if new_tab.is_some() {
            app_rows.push((shell_context_menu::AppMenuItem::OpenInNewTab, true));
        }
        app_rows.extend(bulk_rename_row(request.items.len()));

        // **업로드 대상도 메뉴를 열 때 한 번 모은다** (2026-08-28) — 즐겨찾기·클립보드와
        // 같은 판단이다. 빈 곳 우클릭에는 올릴 항목이 없어 그 줄을 세우지 않는다
        let uploads = if background {
            Vec::new()
        } else {
            self.upload_menu_targets()
        };
        // 뼈대 — 셸 항목 없이 짜고 `불러오는 중…` 한 줄을 붙인다. 셸 항목이 오면 같은
        // 재료(`app_rows`·`background`·업로드 여부)로 다시 짠다
        let arranged = arrange(&[], |_| None, background, &app_rows, !uploads.is_empty());
        self.shell_menu = Some(OpenShellMenu {
            ticket,
            shell: ShellState::Loading,
            requested_at: std::time::Instant::now(),
            submenu_loading: false,
            app_rows,
            background,
            uploads,
            rows: skeleton_rows(arranged.rows),
            extensions: arranged.extensions,
            compressions: arranged.compressions,
            extractions: arranged.extractions,
            icons: shell_context_menu::MenuIcons::build(ctx, &[]),
            submenu: None,
            submenu_top: request.pos.y,
            pos: crate::ui::egui_view::pos2(request.pos),
            folder: request.folder,
            new_tab,
            state: shell_context_menu::MenuState {
                selected: request.items.len(),
                // 목록의 인라인 편집이 받는다 (FR-64) — 로컬 목록에서만 열리는데
                // 이 메뉴 자체가 로컬 전용이라(D21) 여기서 더 가릴 것이 없다
                can_rename: true,
            },
            items_paths: request.items,
            items_dirs: request.dirs,
            favorite,
            just_opened: true,
        });
    }

    /// 열려 있는 메뉴를 그리고 고른 것을 실행한다 (FR-8).
    ///
    /// 바깥을 누르거나 `Esc`면 닫는다 — 메뉴가 화면에 눌어붙지 않게 한다(원격 메뉴와 같은 규칙)
    pub(crate) fn show_shell_menu(&mut self, ctx: &egui::Context) {
        self.pump_shell_menu(ctx);
        let Some(open) = self.shell_menu.as_ref() else {
            return;
        };
        // **보고 있는 폴더가 바뀌면 닫는다** — 메뉴가 가리키는 곳과 화면이 어긋난 채 남으면
        // 엉뚱한 폴더의 항목을 실행하게 된다. 같은 폴더 안에서 파일이 지워지는 경우는 닫지
        // 않는다 — 그때는 셸이 실행 시점에 자기 대화로 알린다(종전과 같은 규칙)
        let 보고_있는_폴더 = self
            .views
            .get(&self.workspaces.active().id)
            .and_then(|view| view.active_dir());
        if 보고_있는_폴더.is_some_and(|dir| dir != open.folder) {
            self.close_shell_menu();
            return;
        }
        let viewport = ctx.input(|input| input.viewport_rect());
        let size = shell_context_menu::menu_size_at(ctx, &open.rows);
        let at = menu::clamp_menu_pos(viewport, open.pos, size);
        // 아래로 뻗을 수 있는 만큼이 목록이 쓸 수 있는 최대 높이다
        let max_height = (viewport.bottom() - at.y).max(theme::MENU_ITEM_HEIGHT);

        let (picked, rect) = shell_context_menu::show_popup(
            ctx,
            egui::Id::new("shell_context_menu"),
            at,
            open.state,
            &open.rows,
            &open.icons,
            max_height,
        );

        // **여기서 y를 갈라낸다** — `resolve_frame`·`FrameOutcome`은 「닫을지 실행할지」를
        // 뜻하는 타입이라 좌표를 실으면 그 뜻이 흐려진다. 하위 팝업이 올린 pick에는 붙일
        // y가 없으므로(그 줄은 부모 목록에 없다) **병합보다 앞**이어야 한다 — 그 경우
        // `row_top`은 부모에서 온 값이 남지만, 하위 항목 실행은 y를 쓰지 않아 무해하다
        let row_top = picked.as_ref().map(|(_, top)| *top);
        let mut picked = picked.map(|(pick, _)| pick);

        // 펼쳐 둔 하위 메뉴는 부모 오른쪽에 붙인다 — 셸의 것이든 `앱 확장`이든 같다.
        // 화면 오른쪽을 넘으면 부모 왼쪽으로 뒤집는다(`menu::submenu_pos`)
        let parent_x = egui::Rangef::new(at.x, at.x + size.x);
        let mut submenu_rect = None;
        // **업로드 하위 메뉴는 재료가 달라 따로 그린다** — 셸 항목이 아니라 앱이 모은 글자다
        if let Some(OpenSubmenu::Upload(labels)) = open.submenu.as_ref() {
            let sub_at = menu::submenu_pos(
                viewport,
                // 셸 하위 메뉴와 **같은 자리 계산**이다 — 부모 오른쪽(넘치면 왼쪽), 펼친 줄의 높이
                parent_x,
                open.submenu_top,
                shell_context_menu::upload_submenu_size(ctx, labels.len()),
            );
            let (sub_pick, rect) = shell_context_menu::show_upload_submenu_popup(
                ctx,
                egui::Id::new("셸 메뉴 업로드 하위"),
                sub_at,
                labels,
            );
            submenu_rect = Some(rect);
            if sub_pick.is_some() {
                picked = sub_pick;
            }
        } else if let Some((rows, icons)) = open.submenu.as_ref().and_then(OpenSubmenu::rows) {
            // **`Zip 파일` 줄은 압축 묶음에만 선다** — 그리기와 크기 셈이 같은 값을 봐야
            // 높이가 어긋나지 않으므로 한 번만 재서 둘에 넘긴다
            let zip_row = matches!(
                open.submenu,
                Some(OpenSubmenu::Virtual(
                    shell_context_menu::VirtualSubmenu::Compress,
                    ..
                ))
            );
            let sub_at = menu::submenu_pos(
                viewport,
                parent_x,
                // **펼친 줄의 높이에 붙인다**(2026-08-26) — 종전에는 `at.y`(부모 맨 위)라
                // 어느 줄을 펼쳤든 같은 자리에 떴다. 화면 아래로 넘치면 위로 민다
                open.submenu_top,
                shell_context_menu::submenu_size_at(ctx, zip_row, rows),
            );
            let (sub_picked, sub_rect) = shell_context_menu::show_submenu_popup(
                ctx,
                egui::Id::new("shell_context_submenu"),
                sub_at,
                zip_row,
                rows,
                icons,
            );
            if sub_picked.is_some() {
                picked = sub_picked;
            }
            submenu_rect = Some(sub_rect);
        }

        let inside = |pos: egui::Pos2| {
            rect.contains(pos) || submenu_rect.is_some_and(|sub| sub.contains(pos))
        };
        let outside = ctx.input(|input| {
            input.pointer.any_click() && input.pointer.interact_pos().is_none_or(|pos| !inside(pos))
        });
        let escape = ctx.input(|input| input.key_pressed(egui::Key::Escape));
        // 연 프레임 표시는 그렸으니 곧바로 내린다 — 다음 프레임부터는 보통 규칙이다
        let just_opened = self
            .shell_menu
            .as_mut()
            .is_some_and(|open| std::mem::take(&mut open.just_opened));

        // 하위 팝업 위에 마우스가 있는가 — 접기를 막는 판정에 쓴다(`resolve_frame`)
        let pointer_in_submenu = ctx.input(|input| {
            input
                .pointer
                .hover_pos()
                .is_some_and(|pos| submenu_rect.is_some_and(|sub| sub.contains(pos)))
        });
        match resolve_frame(
            picked,
            should_close(just_opened, outside, escape),
            pointer_in_submenu,
        ) {
            FrameOutcome::Close => self.close_shell_menu(),
            FrameOutcome::Apply(pick) => self.apply_shell_menu_pick(ctx, pick, row_top),
            FrameOutcome::Nothing => {}
        }
    }

    /// 메뉴에서 고른 것을 수행한다 (FR-8).
    ///
    /// **하위 메뉴를 여닫는 것만 메뉴를 열어 둔다**(`Expand`·`ExpandVirtual`·
    /// `CollapseSubmenu`) — 나머지는 무엇을 하든 메뉴를
    /// 먼저 닫는다.
    /// 셸 항목은 새 창을 띄우기도 해서, 닫지 않으면 그 창 뒤에 메뉴가 남는다
    pub(crate) fn apply_shell_menu_pick(
        &mut self,
        ctx: &egui::Context,
        pick: shell_context_menu::ShellMenuPick,
        row_top: Option<f32>,
    ) {
        // **셸 명령 말고 메뉴를 닫는 고름이면 워커에게도 그 판을 놓으라고 알린다**(D16) —
        // 셸 명령은 워커가 실행한 뒤 스스로 놓는다. 알리지 않아도 다음 열기가 놓는다
        let closes = !matches!(
            pick,
            shell_context_menu::ShellMenuPick::Expand(_)
                | shell_context_menu::ShellMenuPick::ExpandVirtual(_)
                | shell_context_menu::ShellMenuPick::CollapseSubmenu
                | shell_context_menu::ShellMenuPick::Command(_)
        );
        if closes
            && let (Some(open), Some(worker)) =
                (self.shell_menu.as_ref(), self.menu_worker.as_ref())
        {
            worker.close(open.ticket);
        }
        let Some(open) = self.shell_menu.as_mut() else {
            return;
        };
        // **펼침 신호를 받았으면 최신 y를 남긴다** — `already_expanded` 조기 반환보다 앞이다
        open.submenu_top = submenu_anchor(open.submenu_top, &pick, row_top);
        match pick {
            shell_context_menu::ShellMenuPick::Expand(handle) => {
                // **이미 펼쳐 둔 것이면 아무 일도 하지 않는다** — 마우스가 얹혀 있는 동안
                // 이 신호가 매 프레임 오는데, 그때마다 워커에 청하면 **매 프레임 셸 호출**이
                // 난다(`WM_INITMENUPOPUP` 전송 + 메뉴 재읽기). 채우는 중인 것도 펼친 것이다.
                //
                // 종전에는 여기서 접었다(토글) — 마우스로 펼치는 지금은 뜻이 없다.
                // 얹혀 있는 동안 매 프레임 뒤집혀 깜빡인다
                if already_expanded(open.submenu.as_ref(), ExpandTarget::Shell(handle)) {
                    return;
                }
                // **채우는 것은 워커다**(0.1~0.4초 — `연결 프로그램`·`새로 만들기`) — 그동안
                // `불러오는 중…` 한 줄짜리 팝업을 띄우고, 응답이 오면 갈아 끼운다
                // (`pump_shell_menu`)
                if let Some(worker) = self.menu_worker.as_ref() {
                    worker.expand(open.ticket, handle);
                }
                let rows = vec![shell_context_menu::loading_submenu_item()];
                let icons = shell_context_menu::MenuIcons::build(ctx, &rows);
                open.submenu = Some(OpenSubmenu::Shell(handle, rows, icons));
                open.submenu_loading = true;
            }
            shell_context_menu::ShellMenuPick::CollapseSubmenu => {
                // 하위 메뉴 없는 줄에 마우스가 얹혔다 — 펼쳐 둔 것을 접는다.
                // 이미 접혀 있으면 그대로다(멱등)
                open.submenu = None;
            }
            shell_context_menu::ShellMenuPick::ExpandVirtual(kind) => {
                // 위 `Expand`와 같은 이유로 **이미 펼쳤으면 아무 일도 하지 않는다**
                if already_expanded(open.submenu.as_ref(), ExpandTarget::Virtual(kind)) {
                    return;
                }
                // **재료를 얻는 길이 묶음마다 다르다** — 그 차이가 이 갈래의 전부다
                let (rows, icons) = match kind {
                    shell_context_menu::VirtualSubmenu::Extensions => {
                        // 아이콘은 **셸이 준 원래 자리**로 뽑는다 — 하위 메뉴에서는 줄 번호가
                        // 0부터 다시 매겨져, 부모 캐시를 그대로 넘기면 그림이 어긋난다
                        let (rows, origins): (Vec<_>, Vec<_>) =
                            open.extensions.iter().cloned().unzip();
                        let icons = open.icons.subset(&origins);
                        (rows, icons)
                    }
                    shell_context_menu::VirtualSubmenu::Compress => {
                        // **그 묶음만으로 캐시를 다시 올린다**(D14) — 재료가 상위 목록에서만
                        // 오지만 맨 앞 `Zip 파일` 줄은 셸 것이 아니라, `subset`의 원래 자리
                        // 축과 맞지 않는다
                        let rows = open.compressions.clone();
                        let icons = shell_context_menu::MenuIcons::build(ctx, &rows);
                        (rows, icons)
                    }
                    shell_context_menu::VirtualSubmenu::Extract => {
                        // 압축 묶음과 같이 **그 묶음만으로 캐시를 다시 올린다**(D14)
                        let rows = open.extractions.clone();
                        let icons = shell_context_menu::MenuIcons::build(ctx, &rows);
                        (rows, icons)
                    }
                    shell_context_menu::VirtualSubmenu::Upload => {
                        // **재료가 셸이 아니라 앱의 탭 목록이다** — 메뉴를 여는 순간 굳혀 둔
                        // 것을 그대로 쓴다(그 사이 탭이 닫히면 자리 번호가 어긋난다)
                        open.submenu = Some(OpenSubmenu::Upload(
                            open.uploads.iter().map(|t| t.label.clone()).collect(),
                        ));
                        return;
                    }
                };
                open.submenu = Some(OpenSubmenu::Virtual(kind, rows, icons));
            }
            shell_context_menu::ShellMenuPick::UploadTo(index) => {
                // **먼저 닫는다** — 셸 항목·앱 줄과 같은 순서다(전송은 대화를 띄울 수 있다)
                let Some(open) = self.shell_menu.take() else {
                    return;
                };
                let Some(drop) = upload_drop_outcome(
                    open.uploads.get(index),
                    &open.items_paths,
                    &open.items_dirs,
                ) else {
                    return;
                };
                // **끌어다 놓기와 같은 앞문으로 보낸다** (FR-38) — 폴더를 훑는 것도, 같은 이름
                // 확인(FR-55)도, 큐에 넣는 것도 이미 그쪽에 있다. 여기서 따로 하면 두 길이
                // 곧 어긋난다(원격 메뉴의 `올리기`가 같은 판단을 한다)
                self.start_transfer(drop);
            }
            shell_context_menu::ShellMenuPick::CompressZip => {
                // **닫고 나서 실행한다** — 셸이 진행률 창을 띄우므로 `Command`와 같은 순서다
                let Some(open) = self.shell_menu.take() else {
                    return;
                };
                crate::fs::zip_shell::compress_to_zip(&open.items_paths);
            }
            shell_context_menu::ShellMenuPick::App(item) => {
                // 앱이 세운 줄도 **먼저 닫는다** — 셸 항목과 같은 순서로 둔다
                let Some(open) = self.shell_menu.take() else {
                    return;
                };
                self.apply_app_menu_item(ctx, item, &open);
            }
            shell_context_menu::ShellMenuPick::Command(id) => {
                // **닫고 나서 실행한다** — 셸 확장의 `InvokeCommand`는 새 창을 띄우기도 해서,
                // 그 사이에 다시 그려지면 이미 고른 메뉴가 화면에 남는다. 나머지 두 분기
                // (`ShowMore`·`Action`)도 같은 순서다. **실행은 워커가 한다** — 인터페이스가
                // 그 스레드에 있고, 실행 뒤 그 판을 스스로 놓는다
                let Some(open) = self.shell_menu.take() else {
                    return;
                };
                if let Some(worker) = self.menu_worker.as_ref() {
                    worker.invoke(open.ticket, id);
                }
            }
            shell_context_menu::ShellMenuPick::ShowMore => {
                // 우리 메뉴를 먼저 닫고, 표준 메뉴는 그리기가 끝난 뒤에 띄운다.
                // 같은 값을 옮겨 담는 것이라 `take`가 준 것을 그대로 쓴다
                if let Some(open) = self.shell_menu.take() {
                    self.pending_show_more = Some(PendingShowMore {
                        folder: open.folder,
                        items: open.items_paths,
                        pos: open.pos,
                        skip_frames: SHOW_MORE_SKIP_FRAMES,
                    });
                }
            }
            shell_context_menu::ShellMenuPick::Action(action) => {
                let owner = self.owner_hwnd();
                // 무엇을 하든 메뉴를 **먼저 닫는다** — 셸 대화가 뜨는 갈래가 있어서다
                let Some(open) = self.shell_menu.take() else {
                    return;
                };
                self.apply_menu_action(action, &open, owner);
            }
        }
    }
}
