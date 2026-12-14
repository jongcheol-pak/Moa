use super::*;
use eframe::egui;

pub type AppIconTexture = egui::TextureHandle;

/// 앱이 쓰는 글꼴을 등록한다 — 한글 본문 글꼴과 아이콘 글꼴(Phosphor).
///
/// `family`가 있으면 그 글꼴을, 없거나 읽지 못하면 **맑은 고딕**을 쓴다 (FR-48).
/// 사용자가 고른 글꼴이 나중에 지워졌을 때 화면이 두부(□)로 덮이지 않게 하는 폴백이며,
/// **설정 값은 건드리지 않는다** — 글꼴을 다시 설치하면 되살아나야 한다.
///
/// 반환값은 **한글 글꼴 적용 여부**다. 어느 것도 읽지 못해도 아이콘 글꼴은 등록되므로
/// 타이틀바 버튼은 그대로 보인다(파일명만 기본 글꼴로 표시된다).
/// 등록은 한 번에 끝낸다 — `set_fonts`를 두 번 부르면 뒤엣것이 앞엣것을 덮어쓴다.
///
/// **반영은 다음 pass부터다**(egui `Context::set_fonts` 문서) — 부르는 쪽이 그 프레임을
/// 보장하려면 `ctx.request_repaint()`를 함께 부른다
pub fn install_fonts(ctx: &egui::Context, family: Option<&str>) -> bool {
    let mut fonts = egui::FontDefinitions::default();
    // 고른 글꼴은 face 인덱스까지 함께 온다 — 모음 글꼴(굴림·바탕 등)은 파일 하나에
    // 여러 글꼴이 들어 있어 인덱스가 없으면 언제나 첫 번째만 나온다
    let picked = family.and_then(crate::app::fonts::load_font);
    let loaded = match picked {
        Some(font) => Some((font.bytes, font.index)),
        // 기본 글꼴(맑은 고딕)은 단일 파일이라 인덱스가 0이다
        None => std::fs::read(KOREAN_FONT_PATH).ok().map(|bytes| (bytes, 0)),
    };
    let korean = match loaded {
        Some((bytes, index)) => {
            fonts.font_data.insert(
                "malgun".to_owned(),
                Arc::new(egui::FontData {
                    font: bytes.into(),
                    index,
                    tweak: Default::default(),
                }),
            );
            // 기본 폰트보다 앞에 두어 한글이 우선 매칭되게 한다
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, "malgun".to_owned());
            fonts
                .families
                .entry(egui::FontFamily::Monospace)
                .or_default()
                .push("malgun".to_owned());
            true
        }
        None => false,
    };
    // 아이콘 글꼴은 exe에 정적으로 담겨 있어 실패 경로가 없다 — 한글 글꼴 성공 여부와 무관하게 등록한다
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    ctx.set_fonts(fonts);
    korean
}

impl ExplorerApp {
    /// eframe 창 생성 직후 호출된다 — 폰트·팔레트·셸 호스트를 이 시점에 준비한다.
    /// `session`이 있으면 지난 실행의 워크스페이스·사이드바·창 상태를 되살린다 (FR-11·FR-20)
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        com: ComStatus,
        session: Option<Session>,
        // 자동 실행으로 시작했는가 (FR-49) — 트레이 설정이 켜져 있으면 창 없이 올라온다
        start_hidden: bool,
    ) -> ExplorerApp {
        // **저장된 글꼴을 첫 프레임부터 적용한다** (FR-48) — 여기서 기본값으로 등록해 두고
        // 세션을 읽은 뒤에 다시 등록하면, 시작할 때마다 맑은 고딕으로 한 번 그려졌다가
        // 고른 글꼴로 바뀌는 것이 눈에 보인다
        let korean_font = install_fonts(
            &cc.egui_ctx,
            session
                .as_ref()
                .and_then(|session| session.settings.selected_font()),
        );
        theme::apply_dark(&cc.egui_ctx);
        // HWND 획득·서브클래스 설치는 창이 만들어진 이 시점에만 가능하다
        let shell = ShellHost::new(cc);
        // 셸 메뉴 워커는 앱을 켤 때 띄우되 **확장은 첫 우클릭이 싣는다** — 미리 실으면 우클릭하지
        // 않는 세션도 +42MB·CPU 1.8초를 치른다(`fs::shell_menu_worker`). 스레드만으로는 비용이 없다
        let menu_worker = shell.as_ref().and_then(ShellHost::spawn_menu_worker);
        // 최대화·복원 때 OS가 옛 화면과 새 화면을 겹쳐 페이드하면 글자가 이중으로 보인다 (FR-22)
        if let Some(shell) = &shell {
            crate::app::theme::disable_window_transitions(shell.hwnd());
            // 아직 그리지 않은 자리가 흰색으로 번쩍이지 않게 한다 (창 표시·최대화 순간)
            crate::app::theme::paint_unpainted_as_window_bg(shell.hwnd());
            // **창이 보이기 전에** 아이콘을 붙인다 — 작업 표시줄은 버튼을 만드는 순간
            // 아이콘을 읽어 가므로 그보다 앞서야 한다. winit이 창 클래스를 비워 두고
            // eframe은 창이 활성이 된 뒤에야 붙여서, 둘 다 이 시점을 놓친다
            // (사유·실측은 `app_icon::apply_to_window`)
            app_icon::apply_to_window(shell.hwnd());
        }
        let (expand_tx, expand_rx) = std::sync::mpsc::channel();
        let (conflict_tx, conflict_rx) = std::sync::mpsc::channel();
        let (copy_tx, copy_rx) = std::sync::mpsc::channel();
        let (zip_extract_tx, zip_extract_rx) = std::sync::mpsc::channel();
        let (file_op_tx, file_op_rx) = std::sync::mpsc::channel();
        let (undo_tx, undo_rx) = std::sync::mpsc::channel();
        let (os_drop_tx, os_drop_rx) = std::sync::mpsc::channel();
        let repaint: Arc<dyn Fn() + Send + Sync> = {
            let ctx = cc.egui_ctx.clone();
            Arc::new(move || ctx.request_repaint())
        };
        // 트레이 조작은 창 프로시저가 보낸다 — 창이 숨은 동안에도 오는 유일한 경로다 (FR-50)
        let (tray_tx, tray_rx) = std::sync::mpsc::channel();
        crate::ui::tray::install_channel(tray_tx, cc.egui_ctx.clone());

        // 셸에서 아이콘·이름을 얻는 자리라 즐겨찾기 기본 항목보다 먼저 만든다
        let mut icons = IconCache::new();
        let default_favorites = crate::fs::known_folders::default_favorites(&mut icons);
        // 첫 확인에는 **기본 두 줄만** 넘긴다 — 사용자 항목은 세션을 읽은 뒤에야 정해지고,
        // 그것은 곧 이어지는 주기 확인이 함께 본다 (FR-67)
        let first_watched: Vec<PathBuf> = default_favorites
            .iter()
            .map(|(path, _)| path.clone())
            .collect();

        let mut app = ExplorerApp {
            auto_refresh_at: HashMap::new(),
            com,
            shell,
            korean_font,
            icons,
            dir_cache: DirCache::new(),
            textures: IconTextures::new(),
            app_icon: app_icon::load_texture(&cc.egui_ctx, APP_ICON_TEXTURE_PX),
            workspaces: WorkspaceList::new(),
            views: HashMap::new(),
            restored: HashMap::new(),
            sidebar: WorkspaceSidebar::new(),
            sidebar_width: SIDEBAR_DEFAULT_WIDTH as f32,
            sidebar_collapsed: false,
            key_owner: menu::KeyOwner::default(),
            window: DEFAULT_WINDOW,
            restore_window: None,
            restoring_maximized: 0,
            pending_remove: None,
            pending_site_remove: None,
            detached_sites: HashSet::new(),
            // 워커가 소식을 올리면 창을 다시 그리게 한다 — 입력이 없으면 egui는 프레임을
            // 돌리지 않아, 이 신호가 없으면 목록이 사용자가 마우스를 움직일 때까지 안 나타난다
            manager: ConnectionManager::new({
                let ctx = cc.egui_ctx.clone();
                Arc::new(move || ctx.request_repaint())
            }),
            sites: SiteStore::new(),
            // 즐겨찾기 맨 위에 바탕 화면·다운로드가 선다 (FR-56). 셸에 물어 얻으므로
            // 그 폴더를 다른 드라이브로 옮겼어도 옮긴 자리를 가리킨다
            favorites: FavoriteStore::with_defaults(default_favorites, []),
            recent: RecentPaths::new(),
            // 드라이브 줄은 **워커가 만든다** — 끊긴 네트워크 드라이브의 접근 판정이
            // 첫 시도에 2.8초까지 걸려(실측) UI 스레드에서는 할 수 없다 (T4)
            drives: DriveList::default(),
            drive_scan: Some(crate::fs::drives::spawn_scan(
                repaint.clone(),
                first_watched,
            )),
            // 꽂히고 빠지는 것은 따로 지켜본다 — 30초 주기 확인만으로는 USB를 꽂고
            // 그만큼 기다려야 트리에 선다(그 확인이 도는 중이면 더 밀린다)
            drive_watch: crate::fs::drives::spawn_watch(repaint.clone()),
            // 시작 확인이 곧 첫 확인이다 — 여기서 0으로 두면 그 확인이 끝나자마자
            // 주기가 지난 것으로 보여 한 번을 헛되이 더 띄운다
            last_rescan_at: 0.0,
            hostkey: HostKeyGate::new(),
            site_manager: SiteManager::new(),
            toast: Toast::new(),
            queue: TransferQueue::new(),
            runner: TransferRunner::new(),
            dock: DockState::default(),
            settings: AppSettings::default(),
            settings_dialog: SettingsDialog::new(),
            license_dialog: LicenseDialog::new(),
            about_dialog: AboutDialog::new(),
            bulk_rename: crate::ui::bulk_rename_dialog::BulkRenameDialog::new(),
            quick_open: crate::ui::palette::QuickOpen::new(),
            preview: crate::ui::preview::PreviewPane::new(),
            font_scan: FontScan::new(),
            tray: None,
            tray_rx,
            hidden: false,
            quitting: false,
            hide_on_start: start_hidden,
            pending_clipboard: None,
            log_menu: log_panel::MenuState::default(),
            pending_trees: HashMap::new(),
            next_tree: 0,
            remote_ops: RemoteOps::default(),
            relist: RelistPending::default(),
            notice: None,
            expanding: 0,
            tree_cache: TreeCache::new(),
            pending_tree_lists: HashMap::new(),
            next_tree_list: 0,
            expand_tx,
            expand_rx,
            pending_conflicts: Vec::new(),
            next_conflict: 0,
            shell_menu: None,
            menu_worker,
            menu_ticket: 0,
            frame_timer: crate::perf::FrameTimer::default(),
            file_op_tx,
            file_op_rx,
            undo_log: crate::fs::undo::UndoLog::default(),
            undo_tx,
            undo_rx,
            undo_running: false,
            pending_show_more: None,
            copy_tx,
            copy_rx,
            zip_extract_tx,
            zip_extract_rx,
            os_drop_tx,
            os_drop_rx,
            conflict_tx,
            conflict_rx,
            conflict_lists: HashMap::new(),
            conflict_queue: Vec::new(),
            conflict_dialog: None,
            repaint,
            // 설치본 판정은 이 자리에서 한 번만 한다 — 서비스는 그 결과를 받아 쥔다
            update: crate::app::update::UpdateService::new(
                crate::app::update::install::is_installed_build(),
            ),
            update_asked_by_hand: false,
            update_confirm: None,
            autosave: autosave::AutoSave::default(),
            saver: crate::app::session_saver::SessionSaver::spawn(
                crate::app::settings::write_session_file,
            ),
        };
        if let Some(session) = session {
            app.apply_session(session);
        }
        // 지난 회차에 받아 둔 설치 파일을 치운다 (FR-62) — 설치가 끝나는 시점에는 앱이
        // 이미 죽어 있어 스스로 지울 수 없으므로, 새 판으로 다시 뜬 지금이 그 자리다.
        // 설치가 중간에 취소돼 남은 것도 여기서 함께 사라진다 (D8)
        crate::app::update::install::clear_update_dir();
        // 새 판이 있는지 워커에서 한 번 묻는다 — 앱이 뜨는 길은 이 결과를 기다리지 않는다.
        // 설치본이 아니면 서비스가 스스로 아무 일도 하지 않는다 (D4·D7)
        app.update.start_check(app.repaint.clone());

        // 글꼴 목록은 만드는 데 1.5초쯤 걸린다 — 설정 대화를 열고 나서 시작하면 그 시간이
        // 그대로 「글꼴 목록을 읽는 중…」으로 보인다. 시작할 때 미리 띄워 두면 대화를
        // 열 때는 대개 이미 준비돼 있다. 워커 스레드가 하므로 시작 화면은 멈추지 않는다
        app.font_scan.ensure_started(&cc.egui_ctx);
        app
    }

    /// 사이드바 조작 반영 — 목록 변경은 전부 여기서만 일어난다
    pub(crate) fn handle_sidebar(
        &mut self,
        action: SidebarAction,
        area: LayoutRect,
        now: f64,
        ctx: &egui::Context,
    ) {
        match action {
            SidebarAction::Select(index) => {
                self.workspaces.set_active(index);
            }
            SidebarAction::Add => {
                self.workspaces.add();
            }
            SidebarAction::Rename(index, name) => {
                self.workspaces.rename(index, &name);
            }
            SidebarAction::Remove(index) => {
                // 바로 지우지 않고 한 번 묻는다 — 되돌릴 수 없다(현행 판과 같은 규칙)
                self.pending_remove = self.workspaces.items().get(index).map(|item| item.id);
            }
            SidebarAction::Reorder(from, to) => {
                self.workspaces.reorder(from, to);
            }
            // 어느 사이트를 골랐는지는 사이드바가 스스로 들고 그린다 — 앱이 따로 둘 상태가 없다
            SidebarAction::SelectSite(_) => {}
            SidebarAction::ConnectSite(site) => {
                // 진입점 셋과 **같은 경로**로 보낸다 — 사이드바만 분할 없이 연결하면
                // 여는 방법에 따라 배치가 달라진다
                self.open_site_tab(site, None, area);
            }
            // 목록에서 지우면 **그 사이트의 실행 중 상태를 함께 걷어낸다** (FR-29) —
            // 연결·원격 탭·전송 큐 항목이 그대로 남으면 지웠는데도 전송 큐 화면의
            // 연결별 탭에 그 서버가 계속 선다 (2026-08-21 사용자 요청).
            // 사이트 기록 자체는 사이트 관리자에 남아 되돌릴 수 있다
            SidebarAction::RemoveSite(site) => {
                // 도는 전송을 끊는 것은 되돌릴 수 없다 — 그때만 한 번 묻는다 (D4)
                if self
                    .queue
                    .site_items(site)
                    .iter()
                    .any(|item| item.state.is_pending())
                {
                    self.pending_site_remove = Some(site);
                } else {
                    self.detach_site(site, area, ctx, now);
                }
            }
            // 사이트 목록은 메모리에 있어 지금은 다시 읽을 것이 없다.
            // 파일로 오가는 저장이 붙는 T25(세션 v3)에서 이 자리가 다시 읽기가 된다
            SidebarAction::RefreshSites => {}
            // 연결 메뉴는 사이드바가 직접 띄운다 — 이 조작은 알림일 뿐이다
            SidebarAction::OpenConnectMenu => {}
            // 연결 메뉴에서 온 길이라 **빈 초안**으로 연다 — 기존 사이트를 골라 두면
            // `확인(O)`이 그것을 덮어써 새로 더할 길이 사라진다 (인벤토리 #8)
            SidebarAction::OpenSiteManager => self.site_manager.open_new(),
        }
    }

    /// 창 위치·크기를 따라간다. 최대화 중에는 갱신하지 않는다 —
    /// 그때의 사각형은 화면 전체라, 저장해 버리면 다음 실행에서 되돌릴 일반 크기가 사라진다.
    /// 복원 위치가 화면 밖이면(모니터 구성 변경) 첫 프레임에 화면 안으로 옮긴다.
    ///
    /// 세션이 최대화였다면 **여기서 비로소 최대화를 건다** — 창을 만들 때 걸면 아직 그리지
    /// 않은 창이 드러나 흰 사각형이 번쩍인다(`ui::window_start` 참조)
    pub(crate) fn track_window(&mut self, ctx: &egui::Context) {
        // **숨긴 동안에는 관측하지 않는다** — 숨은 창의 viewport 정보로 위치·크기를 덮으면
        // 숨기기 직전에 저장해 둔 좋은 값이 그것으로 밀리고, 종료 시 그 밀린 값이 저장된다
        if self.hidden {
            return;
        }
        // 화면 크기(`viewport.monitor_size`)는 보지 않는다 — 그것은 **창이 있는 화면 하나**의
        // 크기라, 화면이 여럿이면 옆 화면에 둔 창이 늘 화면 밖으로 읽힌다.
        // 화면 밖 판정은 아래에서 붙어 있는 화면 전부를 보고 한다(`ui::window_start`)
        let (rect, maximized) = ctx.input(|input| {
            let viewport = input.viewport();
            (viewport.outer_rect, viewport.maximized.unwrap_or(false))
        });
        // 최대화가 실제로 걸릴 때까지는 관측한 사각형도, 최대화 여부도 반영하지 않는다 —
        // 그 사이의 창은 "작업 영역만 한 일반 창"이라, 그대로 받으면 되돌릴 일반 크기가 덮인다
        if self.restoring_maximized > 0 {
            if maximized {
                self.restoring_maximized = 0;
                self.window.maximized = true;
            } else if ctx.cumulative_pass_nr() > 0 {
                // **첫 프레임에는 걸지 않는다** — eframe은 첫 프레임을 그린 뒤에야 창을 보이게
                // 하는데(glow_integration `post_rendering`), 그 전에 최대화를 걸면
                // `ShowWindow(SW_MAXIMIZE)`가 아직 아무것도 그려지지 않은 창을 먼저 드러내
                // 흰 사각형이 번쩍인다(2026-08-13 실측 — 이것이 이 결함의 두 번째 경로다)
                self.restoring_maximized -= 1;
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
            }
            return;
        }
        self.window.maximized = maximized;
        if let Some(rect) = rect
            && !maximized
        {
            self.window.x = rect.left() as i32;
            self.window.y = rect.top() as i32;
            self.window.w = rect.width() as i32;
            self.window.h = rect.height() as i32;
        }
        // 저장된 자리가 지금 붙어 있는 화면 어디에도 없으면 안으로 끌어온다 (화면을 떼거나
        // 배치를 바꾼 경우). 화면 목록은 Win32에서 바로 읽으므로 첫 프레임부터 판정할 수 있다.
        //
        // **최대화 상태에서는 건드리지 않는다** — 저장된 사각형은 최대화를 풀었을 때 돌아갈
        // 자리라, 그것으로 위치·크기 명령을 보내면 방금 건 최대화가 그 자리에서 풀린다
        if let Some(saved) = self.restore_window.take()
            && !self.window.maximized
            && let Some(fixed) = crate::ui::window_start::rescue_offscreen(&saved)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(
                fixed.x as f32,
                fixed.y as f32,
            )));
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
                fixed.w as f32,
                fixed.h as f32,
            )));
            self.window = WindowState {
                x: fixed.x,
                y: fixed.y,
                w: fixed.w,
                h: fixed.h,
                maximized: saved.maximized,
            };
        }
    }

    /// 타이틀바를 그리고 앱 명령을 돌려준다 (FR-22).
    /// 창 조작(최소화·최대화·닫기·끌기·가장자리 크기 조절)은 여기서 바로 창에 전달하고,
    /// 앱 명령(사이드바 토글)만 호출부로 넘긴다 — 분할 영역이 확정된 뒤에 실행해야 하기 때문이다
    pub(crate) fn show_titlebar(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
    ) -> Option<Command> {
        let state = titlebar::TitlebarState {
            maximized: self.window.maximized,
            sidebar_collapsed: self.sidebar_collapsed,
        };
        let title = self.workspaces.active().name.clone();
        let badge = self.update_badge();
        let outcome = egui::Panel::top(egui::Id::new("titlebar"))
            .resizable(false)
            .exact_size(titlebar::TITLEBAR_HEIGHT)
            // 구분선은 `titlebar`가 앱 팔레트 색으로 직접 그린다 — egui 기본 구분선은 끈다
            .show_separator_line(false)
            .frame(egui::Frame::NONE.fill(theme::WINDOW_BG))
            .show(ui, |ui| {
                titlebar::show_titlebar(
                    ui,
                    &title,
                    state,
                    self.app_icon.as_ref().map(|t| t.id()),
                    badge,
                )
            })
            .inner;
        // 창 가장자리 크기 조절 — 모서리는 크기 조절이 우선이고(버튼이 가져가면 대각선으로 창을
        // 잡을 자리가 사라진다), 버튼 위쪽 변은 버튼이 우선한다(`show_resize_handles`가 가른다)
        // 같은 프레임에 잰 우측 폭을 그대로 넘긴다 — 배지가 선 만큼 위쪽 변 크기 조절이
        // 비켜야 한다(D13). 직전 프레임 값을 기억해 넘기면 한 프레임 어긋난다
        let resize =
            titlebar::show_resize_handles(ctx, self.window.maximized, outcome.right_group_width);
        if let Some(request) = resize.or(outcome.window) {
            let command = match request {
                WindowRequest::Minimize => egui::ViewportCommand::Minimized(true),
                WindowRequest::ToggleMaximize => {
                    egui::ViewportCommand::Maximized(!self.window.maximized)
                }
                // 닫기는 창 닫기 요청으로 보낸다 — eframe이 종료 절차를 거치며 `on_exit`를
                // 부르므로 세션이 저장된다(프로세스를 직접 끝내면 그 경로가 사라진다)
                WindowRequest::Close => egui::ViewportCommand::Close,
                WindowRequest::Drag => egui::ViewportCommand::StartDrag,
                WindowRequest::Resize(direction) => egui::ViewportCommand::BeginResize(direction),
            };
            ctx.send_viewport_cmd(command);
        }
        outcome.command
    }

    /// 삭제 확인 대화 (FR-18) — 워크스페이스 하나를 지우면 그 화면 구성과 탭이 함께 사라지고
    /// 되돌릴 수 없어 한 번 묻는다
    pub(crate) fn show_remove_confirm(&mut self, ctx: &egui::Context) {
        let Some(id) = self.pending_remove else {
            return;
        };
        // 대화가 떠 있는 동안 순서가 바뀔 수 있으므로 자리를 매번 다시 찾는다
        let found = self
            .workspaces
            .items()
            .iter()
            .position(|item| item.id == id)
            .map(|index| (index, self.workspaces.items()[index].name.clone()));
        let Some((index, name)) = found else {
            // 목록이 그 사이 바뀌어 대상이 사라졌다 — 물을 것이 없다
            self.pending_remove = None;
            return;
        };
        let mut confirmed = None;
        let buttons = [
            dialog::ButtonSpec::strong(crate::i18n::delete()),
            dialog::ButtonSpec::plain(crate::i18n::cancel()),
        ];
        let shell = dialog::show(
            ctx,
            egui::Id::new("workspace_remove_confirm"),
            REMOVE_DIALOG_WIDTH,
            &buttons,
            |ui| {
                ui.heading(crate::i18n::app_workspace_delete_title());
                ui.add_space(8.0);
                ui.label(crate::i18n::dynamic::workspace_delete_confirm(&name));
                ui.label(crate::i18n::app_workspace_delete_detail());
            },
        );
        match shell.clicked {
            Some(0) => confirmed = Some(true),
            Some(_) => confirmed = Some(false),
            None => {}
        }
        // 종전에는 이 대화가 `Esc`를 직접 잡았다 — 이제 셸이 배경 클릭까지 함께 판정한다
        if shell.should_close {
            confirmed = Some(false);
        }
        match confirmed {
            Some(true) => {
                self.pending_remove = None;
                self.remove_workspace(index);
            }
            Some(false) => self.pending_remove = None,
            None => {}
        }
    }

    /// 상태 표시줄 — **언제나 보인다** (FR-41·D18). 도크보다 먼저 붙어 창 맨 아래에 남는다.
    ///
    /// 여기 캐럿이 도크를 여는 문이다(README §8) — 열고 나면 그 안의 탭에서 큐·로그를 고른다
    pub(crate) fn show_status_bar(&mut self, ui: &mut egui::Ui) {
        // 지난 사유는 지운다 — 남겨 두면 이미 끝난 실패가 계속 떠 있다(로그에는 그대로 남는다)
        let now = ui.input(|input| input.time);
        if self.notice.as_ref().is_some_and(|(_, until)| now >= *until) {
            self.notice = None;
        }
        let action = egui::Panel::bottom(egui::Id::new("status_bar"))
            .resizable(false)
            .default_size(status_bar::HEIGHT)
            .size_range(egui::Rangef::new(status_bar::HEIGHT, status_bar::HEIGHT))
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                let rect = ui.max_rect();
                let view = StatusView {
                    queue: &self.queue,
                    expanding: self.expanding,
                    notice: self.notice.as_ref().map(|(text, _)| text.as_str()),
                };
                status_bar::show_status_bar(ui, rect, &self.dock, &view)
            })
            .inner;
        match action {
            Some(StatusAction::ToggleQueue) => self.dock.toggle(DockPanel::Queue),
            None => {}
        }
    }

    /// 하단 도크 — 전송 큐·서버 로그가 번갈아 쓰는 자리 (FR-36·FR-40·D19).
    ///
    /// **egui의 아래쪽 패널로 뗀다** — 사이드바(`Panel::left`)와 같은 방식이다. 직접 사각형을
    /// 잡아 `allocate_rect`로 떼면 위→아래 배치에서 커서가 **화면 바닥 너머**로 밀려,
    /// 뒤에 오는 패널 그리드가 높이 0이 된다(egui 0.35 `advance_after_rects` — T19 quality
    /// 리뷰 B1에서 실측). 창이 낮으면 도크가 줄어든다(`dock::dock_height`)
    pub(crate) fn show_dock(&mut self, ui: &mut egui::Ui) {
        if !self.dock.is_open() {
            return;
        }
        let height = dock::dock_height(ui.available_height());
        if height <= 0.0 {
            return;
        }
        let failed = self.failed_sites();
        let log_conn = self.log_connection();
        let panel = egui::Panel::bottom(egui::Id::new("transfer_dock"))
            .resizable(false)
            .default_size(height)
            .size_range(egui::Rangef::new(height, height))
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                let rect = ui.max_rect();
                self.show_dock_body(ui, rect, &failed, log_conn)
            });
        let (dock_action, queue_action) = panel.inner;
        if let Some(action) = dock_action {
            self.apply_dock_action(action);
        }
        if let Some(action) = queue_action {
            self.apply_queue_action(action);
        }
    }

    /// 도크 안쪽 — 탭 스트립과 본문. 조작은 값으로 돌려주고 호출부가 실행한다
    pub(crate) fn show_dock_body(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        failed: &[SiteId],
        log_conn: Option<ConnectionId>,
    ) -> (Option<DockAction>, Option<QueueAction>) {
        let mut dock_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        dock_ui.set_clip_rect(rect);
        dock_ui.painter().rect_filled(rect, 0.0, theme::SURFACE_BG);
        dock_ui.painter().line_segment(
            [
                egui::pos2(rect.left(), rect.top() + 0.5),
                egui::pos2(rect.right(), rect.top() + 0.5),
            ],
            egui::Stroke::new(1.0, theme::PANE_BORDER),
        );

        let strip =
            egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), dock::STRIP_HEIGHT));
        let body = egui::Rect::from_min_max(egui::pos2(rect.left(), strip.bottom()), rect.max);
        {
            let connected = self.connected_conn_sites();
            let view = DockView {
                queue: &self.queue,
                failed,
                connected: &connected,
            };
            let dock_action = dock::show_strip(&mut dock_ui, strip, &mut self.dock, &view);
            let queue_action = match self.dock.panel {
                Some(DockPanel::Queue) => queue_panel::show_queue(
                    &mut dock_ui,
                    body,
                    &mut self.dock,
                    &view,
                    &self.sites,
                    crate::panel::file_list::local_time_parts(system_time_now()),
                    // **실행기에 미는 값과 같은 것을 넘긴다** — 죄지 않으면 손으로 고친
                    // 설정 파일이 99를 담았을 때 실행기는 10에서 멈추는데 화면만
                    // `재시도 N/99`로 보인다(동작과 표시가 어긋난다)
                    crate::app::settings::transfer_retry_count(self.settings.transfer_retry_count),
                ),
                Some(DockPanel::Log) => {
                    // 큐와 **같은 연결별 탭 줄**을 먼저 그린다 — 도크에 줄은 하나다(디자인 `:272`).
                    // 여기서 고른 사이트가 곧 "어느 서버의 로그를 볼지"가 된다
                    let site_row = egui::Rect::from_min_size(
                        body.min,
                        egui::vec2(body.width(), queue_panel::SITE_ROW_HEIGHT),
                    );
                    // 로그 화면에서는 건수를 적지 않는다 — 셀 대상이 없다 (2026-08-18)
                    queue_panel::show_site_tabs(
                        &mut dock_ui,
                        site_row,
                        &mut self.dock,
                        &view,
                        &self.sites,
                        false,
                    );
                    // 지금 보고 있는 연결의 로그를 그린다 — 연결이 없으면 빈 화면이다
                    let body = egui::Rect::from_min_max(
                        egui::pos2(body.left(), site_row.bottom() + log_panel::BODY_PAD_Y),
                        body.max,
                    );
                    match log_conn.and_then(|conn| self.manager.get(conn)) {
                        Some(connection) => log_panel::show_log(
                            &mut dock_ui,
                            body,
                            connection.log(),
                            &mut self.log_menu,
                        ),
                        None => log_panel::show_log(
                            &mut dock_ui,
                            body,
                            &LogBuffer::new(),
                            &mut self.log_menu,
                        ),
                    }
                    None
                }
                None => None,
            };
            (dock_action, queue_action)
        }
    }

    /// 자동 실행으로 시작했으면 창을 숨긴다 — **최대화 복원이 끝난 뒤에** (FR-49).
    ///
    /// 트레이 아이콘이 올라간 것을 확인하고 숨긴다: 아이콘 없이 숨기면 창을 되부를
    /// 방법이 사라진다(`종료` 토글이 꺼져 있는 경우가 그렇다 — 그때는 그냥 창을 띄운다)
    pub(crate) fn hide_on_start(&mut self, ctx: &egui::Context) {
        if !self.hide_on_start {
            return;
        }
        // 최대화 복원이 도는 중이면 기다린다 — 숨기면 그 프레임이 멈춰 복원이 끝나지 않는다
        if self.restoring_maximized > 0 {
            return;
        }
        // 이 요청은 한 번만 쓴다
        self.hide_on_start = false;
        if !self.settings.tray_on_close || self.tray.is_none() {
            // 트레이로 갈 수 없으면 창을 띄운 채로 둔다 — 부를 방법이 없어지면 안 된다
            return;
        }
        self.persist_session();
        self.hide_window(ctx);
    }

    /// 닫기 요청을 가로채 창만 숨긴다 (FR-50).
    ///
    /// 타이틀바 `✕`뿐 아니라 `Alt+F4`·작업 표시줄 닫기·시스템 메뉴까지 **모든 종료 경로가
    /// 이 한 지점으로 모인다** — 버튼 핸들러에서 막으면 나머지 길로 들어온 종료를 놓친다 (D4)
    pub(crate) fn intercept_close(&mut self, ctx: &egui::Context) {
        if !ctx.input(|input| input.viewport().close_requested()) {
            return;
        }
        if !should_hide_on_close(
            self.settings.tray_on_close,
            self.tray.is_some(),
            self.quitting,
        ) {
            return;
        }
        // **숨기기 전에 저장한다** — 종료 때 도는 `on_exit`가 이번에는 오지 않는다
        self.persist_session();
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        self.hide_window(ctx);
    }

    /// 창을 트레이로 숨긴다 — **숨는 길이 둘이라 그 뒷정리를 한 곳에 모은다** (FR-50).
    ///
    /// 열려 있던 컨텍스트 메뉴를 함께 닫는 것이 그 정리다 — 창이 다시 보일 때 그 사이
    /// 사라졌을 수도 있는 대상을 쥔 메뉴가 남아 있으면 안 된다. 두 길에 각각 적으면
    /// 한쪽을 빠뜨려도 아무도 모른다(실제로 그렇게 빠뜨렸다)
    pub(crate) fn hide_window(&mut self, ctx: &egui::Context) {
        self.hidden = true;
        self.close_shell_menu();
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
    }

    /// 트레이에서 온 통지를 처리한다 — 창을 띄우는 일은 프로시저가 이미 끝냈다
    pub(crate) fn poll_tray(&mut self, ctx: &egui::Context) {
        while let Ok(event) = self.tray_rx.try_recv() {
            match event {
                // 창은 프로시저가 이미 띄웠다. 여기서는 ⓐ 숨김 상태를 내리고
                // ⓑ winit의 가시성 캐시를 맞춘다 — 그러지 않으면 이후 최대화 등
                // 창 플래그가 바뀔 때 `apply_diff`가 `SW_HIDE`를 다시 적용해 창이 사라진다
                TrayEvent::Shown => {
                    if self.hidden {
                        self.hidden = false;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    }
                }
                // 탐색기가 되살아나 아이콘이 사라졌다 — 비워 두면 다음 `sync_tray`가 다시 올린다
                TrayEvent::Recreated => self.tray = None,
                // 메뉴 `종료` — 평소 닫기와 같은 길로 보낸다(세션 저장이 그 길에 있다)
                TrayEvent::Quit => {
                    // 이 닫기는 가로채지 않는다 — 트레이로 보내는 것이 아니라 실제 종료다.
                    // 프로시저가 창을 이미 되살렸으므로 숨김 상태도 함께 내린다 —
                    // 그러지 않으면 마지막 프레임에 `track_window`가 멈춘 채로 끝난다
                    self.quitting = true;
                    self.hidden = false;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }

    /// 앱 설정 대화 (FR-47) — 바뀐 값은 그 자리에서 저장한다.
    ///
    /// 즉시 저장인 이유는 이 화면에 `취소`가 없기 때문이다(사용자 결정) — 닫기만 있는
    /// 화면에서 저장을 닫을 때로 미루면, 앱이 그 사이에 죽었을 때 바꾼 값이 사라진다
    pub(crate) fn show_settings_dialog(&mut self, ctx: &egui::Context) {
        if !self.settings_dialog.is_open() {
            return;
        }
        // 목록은 앱이 시작할 때 미리 읽어 둔다 — 여기서 다시 부르는 것은 그 워커가
        // 결과 없이 사라졌을 때를 위한 대비다(이미 목록이 있으면 아무 일도 하지 않는다)
        self.font_scan.ensure_started(ctx);
        self.font_scan.poll();

        let outcome = self.settings_dialog.show(
            ctx,
            &mut self.settings,
            FontChoices {
                names: self.font_scan.names(),
            },
        );
        if outcome.language_changed {
            // 이 프레임은 이미 옛 언어로 그려졌다 — 다음 프레임이 오도록 청한다 (전제 3-b)
            crate::i18n::set_language(self.settings.language);
            // 창 밖에 있는 두 이름은 다시 그린다고 따라오지 않는다 — 앱이 직접 알린다 (FR-53).
            // 창 제목은 작업 표시줄·Alt+Tab에, 툴팁은 알림 영역에 보인다
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(
                crate::i18n::app_name().to_owned(),
            ));
            if let Some(tray) = &self.tray {
                tray.update_tooltip();
            }
            ctx.request_repaint();
        }
        if outcome.font_changed {
            // 글꼴은 다음 pass부터 적용된다 — 그 프레임이 오도록 다시 그리기를 요청한다
            self.korean_font = install_fonts(ctx, self.settings.selected_font());
            ctx.request_repaint();
        }
        // 자동 실행 등록이 막힌 환경 등 — 조용히 넘기면 토글이 왜 안 움직였는지 알 수 없다
        if let Some(notice) = outcome.notice {
            self.toast
                .show(notice.to_owned(), ctx.input(|input| input.time));
        }
        if outcome.changed {
            self.persist_session();
        }
    }

    /// 사이드바에서 사이트를 지우기 전의 확인 (FR-29 · D4).
    ///
    /// **도는 전송이 있을 때만 뜬다** — 끝난·실패한 항목만 남았으면 묻지 않는다(그것들은 기록일
    /// 뿐 다시 걸 수 있다). 배경 클릭·`Esc`는 취소로 본다: 지우는 쪽이 기본값이 되면 실수로 지운다.
    ///
    /// `area`가 아직 없으면(첫 프레임) 그 프레임에는 실행하지 않고 기다린다 — 패널을 닫으려면
    /// 배치를 알아야 하고, 임의의 영역을 지어내면 엉뚱한 패널이 닫힌다
    pub(crate) fn show_site_remove_confirm(
        &mut self,
        ctx: &egui::Context,
        area: Option<LayoutRect>,
    ) {
        let Some(site) = self.pending_site_remove else {
            return;
        };
        let Some(name) = self.sites.get(site).map(|record| record.name.clone()) else {
            // 묻는 사이에 대상이 사라졌다(사이트 관리자에서 지웠다) — 물을 것이 없다
            self.pending_site_remove = None;
            return;
        };
        let running = self
            .queue
            .site_items(site)
            .iter()
            .filter(|item| item.state.is_pending())
            .count();
        let buttons = [
            dialog::ButtonSpec::strong(crate::i18n::delete()),
            dialog::ButtonSpec::plain(crate::i18n::cancel()),
        ];
        let shell = dialog::show(
            ctx,
            egui::Id::new("사이드바 사이트 삭제 확인"),
            REMOVE_DIALOG_WIDTH,
            &buttons,
            |ui| {
                ui.heading(crate::i18n::sidebar_site_remove_title());
                ui.add_space(8.0);
                ui.label(crate::i18n::dynamic::sidebar_site_remove_confirm(
                    &name, running,
                ));
                ui.label(crate::i18n::sidebar_site_remove_detail());
            },
        );
        let confirmed = match shell.clicked {
            Some(0) => Some(true),
            Some(_) => Some(false),
            None => shell.should_close.then_some(false),
        };
        match confirmed {
            Some(true) => {
                // 배치를 알아야 패널을 닫을 수 있다 — 모르는 프레임에는 대기를 유지한다
                let Some(area) = area else {
                    return;
                };
                self.pending_site_remove = None;
                let now = ctx.input(|input| input.time);
                self.detach_site(site, area, ctx, now);
            }
            Some(false) => self.pending_site_remove = None,
            None => {}
        }
    }

    /// 사이트 관리자 대화 (FR-27) — 등록 결과를 받아 연결까지 잇는다.
    ///
    /// `area`는 `연결(C)`이 패널을 좌우로 나눌 때 쓴다(T14와 같은 착지점). 아직 배치를 모르는
    /// 첫 프레임에는 `None`이라, 그때는 연결 대신 등록만 하고 사용자가 다시 누르면 된다 —
    /// 임의의 영역을 지어내 엉뚱한 자리에 패널을 만들지 않는다
    pub(crate) fn show_site_manager(&mut self, ctx: &egui::Context, area: Option<LayoutRect>) {
        if !self.site_manager.is_open() {
            return;
        }
        let connected = self.connected_sites();
        let outcome = self.site_manager.show(ctx, &mut self.sites, &connected);
        match outcome {
            SiteManagerOutcome::None => {}
            // 대화 안에서 목록이 바뀌었을 수 있다(이름·삭제·복제·추가·차례) — 닫을 때 함께 적는다
            SiteManagerOutcome::Close => self.persist_session(),
            // 등록만 했으면 그 사실을 짧게 알린다 (인벤토리 #89·#91)
            SiteManagerOutcome::Register(site) => {
                self.persist_session();
                let host = self
                    .sites
                    .get(site)
                    .map(|record| record.host.clone())
                    .unwrap_or_default();
                let now = ctx.input(|input| input.time);
                self.toast.show(toast::registered_text(&host), now);
            }
            SiteManagerOutcome::RegisterAndConnect(site) => {
                self.persist_session();
                if let Some(area) = area {
                    self.open_site_tab(site, None, area);
                }
            }
        }
        // 겹치는 사이트 확인에서 고른 결과가 여기서 나온다 (FR-59)
        self.flush_site_notice(ctx);
    }

    /// 사이트 관리자가 청한 파일 대화를 띄운다 (FR-59).
    ///
    /// **부르는 자리가 정해져 있다** — `IFileDialog::Show`는 셸 컨텍스트 메뉴와 마찬가지로 자체
    /// 메시지 루프를 돌려 이벤트 루프를 재진입시키므로, 위젯 트리를 만드는 도중이 아니라
    /// **그리기가 모두 끝난 뒤**에 띄운다. 그래서 이 함수는 `update`의 맨 끝에서만 불린다.
    ///
    /// 대화가 닫힌 뒤 이어지는 일(파일을 읽고 쓰며 봉투를 여닫는 것)도 **이 스레드에서
    /// 그대로 돈다** (plan D13) — 사용자가 직접 누른 드문 조작이고 그 앞뒤가 모두 모달이라
    /// 그 사이에는 화면을 만질 일이 없다. 지금 내보내기는 앱 내장 키라 파생이 1회로 끝나지만,
    /// 직전 버전이 만든 암호 보호 파일을 가져올 때는 사용자 암호 파생이 돌아 릴리즈 빌드에서
    /// 0.126초가 걸린다 (`remote::envelope`의 반복 횟수 주석).
    ///
    /// 이 배선은 **리뷰가 지키는 자리**다 — `ExplorerApp`은 실 창 핸들이 있어야 만들어져
    /// 프레임을 돌리는 시험을 세울 수 없다(AGENTS: HWND가 필요한 UI 로직은 시험 비대상)
    pub(crate) fn pump_site_file_dialog(&mut self, ctx: &egui::Context) {
        let Some(request) = self.site_manager.take_file_request() else {
            return;
        };
        let Some(shell) = self.shell.as_ref() else {
            // 창 핸들이 없으면 띄울 수 없다 — 조용히 접지 않고 관리자에 사유를 남긴다
            self.site_manager
                .fail_file_request(crate::i18n::site_file_dialog_unavailable());
            return;
        };
        let picked = match request {
            FileRequest::Save { suggested } => {
                crate::fs::file_dialog::pick_save(shell.hwnd(), &suggested)
            }
            FileRequest::Open => crate::fs::file_dialog::pick_open(
                shell.hwnd(),
                crate::fs::file_dialog::FileFilter::SiteList,
            ),
            // 개인 키는 확장자가 없는 것이 보통이라 사이트 목록 필터를 걸면 보이지 않는다
            FileRequest::OpenKey => crate::fs::file_dialog::pick_open(
                shell.hwnd(),
                crate::fs::file_dialog::FileFilter::AnyFile,
            ),
        };
        self.site_manager.supply_file(picked, &mut self.sites);
        self.flush_site_notice(ctx);
    }

    /// 내보내기·가져오기 결과를 알린다 (FR-59).
    ///
    /// 목록이 바뀌었을 수 있으므로 함께 적는다 — 내보내기는 목록을 바꾸지 않지만, 그때 한 번 더
    /// 적는 값이 설정 파일 쓰기 한 번뿐이라 「바뀌었는가」를 따로 알리는 계약을 두지 않는다
    pub(crate) fn flush_site_notice(&mut self, ctx: &egui::Context) {
        let Some(text) = self.site_manager.take_notice() else {
            return;
        };
        self.persist_session();
        let now = ctx.input(|input| input.time);
        self.toast.show(text, now);
    }

    /// 메뉴·단축키 명령 실행 (FR-12·FR-26).
    ///
    /// `target`은 명령이 향할 패널이다 — 패널 메뉴에서 온 명령은 **메뉴를 연 패널**을 담아
    /// 오고(plan D16), 단축키·타이틀바에서 온 명령은 `None`이라 활성 패널이 대상이 된다.
    /// `area`는 분할·닫기에 쓰이며 레이아웃을 그리기 전에 확정된 영역이어야 한다
    pub(crate) fn apply_command(
        &mut self,
        command: Command,
        target: Option<PanelId>,
        area: LayoutRect,
        ctx: &egui::Context,
    ) {
        match command {
            // 분할·닫기는 활성 워크스페이스의 뷰를 대상으로 한다(없으면 여기서 만들어진다)
            Command::Split(to) => {
                let (dir, place) = to.to_layout();
                let view = self.ensure_active_view();
                let panel = target.unwrap_or(view.active);
                view.split_panel(panel, dir, place, area);
            }
            Command::ClosePanel => {
                let view = self.ensure_active_view();
                let panel = target.unwrap_or(view.active);
                // 패널이 사라지면 그 탭들이 쓰던 연결도 쓸 곳이 없어진다 — 닫기 전에 모아 둔다
                let conns = view
                    .panels
                    .get(&panel)
                    .map(PanelState::conns)
                    .unwrap_or_default();
                view.close_panel(panel, area);
                // 마지막 패널은 닫히지 않는다 (FR-2) — 그때는 연결도 그대로 둔다
                let closed = !view.panels.contains_key(&panel);
                if closed {
                    for conn in conns {
                        // 다른 패널이 아직 그 연결을 쓰고 있으면 접지 않는다 (FR-32)
                        if !self.conn_in_use(conn) {
                            self.release_conn(conn);
                        }
                    }
                }
            }
            Command::ToggleSidebar => self.sidebar_collapsed = !self.sidebar_collapsed,
            Command::OpenAppSettings => self.settings_dialog.open(),
            Command::OpenLicenses => self.license_dialog.open(),
            Command::OpenAbout => self.about_dialog.open(),
            Command::CheckUpdate => self.check_update_by_hand(),
            Command::StartUpdate => self.start_update(ctx),
            Command::OpenReleaseNotes => {
                // 특정 판이 아니라 목록을 연다 — 이력 전체가 릴리즈 노트이고, 릴리즈가
                // 하나도 없어도 그 페이지는 성립한다 (D10)
                ctx.open_url(egui::OpenUrl::new_tab(crate::i18n::releases_url()));
            }
            // 파일 대상 명령 — 셸에 걸려면 주인 창과 결과 채널이 필요해 여기서 따로 받는다.
            //
            // **원격 탭이면 원격 기능으로 간다** (FR-12·D5) — `route_to_remote`가 참을
            // 돌려주면 이미 처리된 것이고, 거짓이면 아래 로컬 처리가 이어진다
            Command::Rename => {
                if self.route_to_remote(command, target) {
                    return;
                }
                // 둘 이상 골랐으면 일괄 이름 바꾸기 대화, 하나면 종전 인라인 편집이다 (FR-73 · Q5)
                self.open_bulk_rename(target, ctx);
            }
            Command::Delete { permanent } => {
                if self.route_to_remote(command, target) {
                    return;
                }
                self.delete_selected(target, permanent);
            }
            Command::ClipboardCopy => self.clipboard_put(target, false),
            Command::ClipboardCut => self.clipboard_put(target, true),
            Command::ClipboardPaste => self.clipboard_paste(target),
            // 기록이 앱 전체 하나라 대상 패널을 보지 않는다 (plan D7) — 단 zip 탭(읽기 전용)에서
            // 누른 것은 걸지 않는다: 그 화면에서 보이지 않는 곳의 파일이 바뀐다 (FR-78)
            Command::Undo => {
                if !self
                    .command_panel_mut(target)
                    .is_some_and(|panel| panel.is_zip())
                {
                    self.undo_last(ctx.input(|input| input.time));
                }
            }
            Command::QuickOpen => self.open_quick_open(),
            Command::CompareWith(other) => {
                let view = self.ensure_active_view();
                let me = target.unwrap_or(view.active);
                view.start_compare(me, other);
            }
            Command::CompareOff => self.ensure_active_view().stop_compare(),
            Command::SelectCompareOnly => {
                if let Some(panel) = self.command_panel_mut(target) {
                    panel.select_compare_only();
                }
            }
            Command::TogglePreview => self.preview.toggle(),
            Command::MoveSelection { down, extend } => {
                if let Some(panel) = self.command_panel_mut(target) {
                    panel.move_selection(down, extend);
                }
            }
            // 이 셋은 연결(`manager`)에 닿아야 해서 패널만 빌리는 아래 묶음에 들어갈 수 없다
            Command::OpenSiteTab(site) => self.open_site_tab_here(site, target),
            Command::Refresh => self.refresh_panel(target, &crate::ui::egui_view::repaint_of(ctx)),
            Command::CloseTab => self.close_tab(target, &crate::ui::egui_view::repaint_of(ctx)),
            Command::NewTab
            | Command::Back
            | Command::Forward
            | Command::Up
            | Command::NewFile
            | Command::NewFolder => {
                // 새 폴더만 원격 대응이 있다 (FR-12·D5) — 나머지 다섯은 패널 층에서
                // 원격 탭에도 그대로 듣는다
                if self.route_to_remote(command, target) {
                    return;
                }
                let Some(panel) = self.command_panel_mut(target) else {
                    return;
                };
                match command {
                    Command::NewTab => panel.new_tab(&crate::ui::egui_view::repaint_of(ctx)),
                    Command::Back => panel.go_back(&crate::ui::egui_view::repaint_of(ctx)),
                    Command::Forward => panel.go_forward(&crate::ui::egui_view::repaint_of(ctx)),
                    Command::Up => panel.go_up(&crate::ui::egui_view::repaint_of(ctx)),
                    Command::NewFile => panel.new_file(&crate::ui::egui_view::repaint_of(ctx)),
                    Command::NewFolder => panel.new_folder(&crate::ui::egui_view::repaint_of(ctx)),
                    // 위 분기에서 걸러진 명령들 — 여기 오지 않는다
                    _ => {}
                }
            }
        }
    }

    /// 끌던 로컬 항목이 창 밖으로 나갔으면 OS 드래그로 넘긴다 (FR-61 내보내기).
    ///
    /// **끌기 시작과 동시에 넘기지 않고 창을 벗어날 때까지 미룬다** — `DoDragDrop`이
    /// 자기 메시지 루프를 돌려 그동안 앱이 다시 그려지지 않으므로, 앱 안에서 끝날 드래그
    /// (탭↔탭 복사·원격 전송)까지 그 길로 보내면 드롭 대상 강조·목록 반응이 멎는다.
    /// 창 안에서는 종전의 egui 경로가 그대로 처리한다.
    ///
    /// 넘길 때 egui의 페이로드를 거둔다 — 그러지 않으면 손을 놓는 순간 앱 안 드롭까지
    /// 함께 성립해 같은 것을 두 번 처리한다
    pub(crate) fn pump_export_drag(&mut self, ctx: &egui::Context) {
        // 끌고 있는 것이 **전부 로컬 항목**일 때만 대상이다 — 원격 항목은 끌기 시작
        // 시점에 로컬에 파일이 없어 셸에 넘길 것이 없다(지연 렌더링은 이번 범위 밖)
        let Some(drag) = egui::DragAndDrop::payload::<list_common::FileDrag>(ctx) else {
            return;
        };
        let Some(sources) = drag
            .items
            .iter()
            .map(|item| match item {
                list_common::DragItem::Local { path, .. } => Some(path.clone()),
                // zip 항목은 탐색기로 내보내지 않는다 — 실제 경로가 없다(FR-78 범위 밖)
                list_common::DragItem::Remote { .. } | list_common::DragItem::Zip { .. } => None,
            })
            .collect::<Option<Vec<std::path::PathBuf>>>()
        else {
            return;
        };
        if sources.is_empty() {
            return;
        }
        // 포인터가 창 밖으로 나갔는가 — 나가기 전에는 앱 안 드래그다
        let inside = ctx.input(|input| {
            input
                .pointer
                .latest_pos()
                .is_some_and(|pos| input.viewport_rect().contains(pos))
        });
        if inside {
            return;
        }
        // 여기서부터는 OS가 드래그를 쥔다 — 앱 안 드롭이 겹치지 않게 페이로드를 거둔다
        egui::DragAndDrop::clear_payload(ctx);
        // 그림 크기는 여기서 정해 내려보낸다 — `fs`는 화면 배율을 모른다.
        // 96 논리 픽셀은 탐색기가 그리는 드래그 그림과 비슷한 크기다
        let preview_px = (96.0 * ctx.pixels_per_point()).round() as i32;
        crate::fs::drag_source::start_copy_drag(&sources, preview_px);
    }

    /// OS(탐색기·바탕화면)에서 끌어온 파일을 받는다 (FR-61).
    ///
    /// **놓인 자리는 Win32 커서로 잰다** — 파일 드롭 이벤트에 좌표가 실려 있지 않고
    /// (`egui::DroppedFile`은 경로만 채운다) OS 드래그 중에는 `WM_MOUSEMOVE`가 오지 않아
    /// egui가 아는 포인터 자리도 낡아 있다.
    ///
    /// 대상 패널의 종류가 처리를 가른다 — 로컬 탭이면 셸 복사(경로만 있으면 되므로 그대로
    /// 넘긴다), 원격 탭이면 올리기다. 올리기는 `DragItem::Local`이 폴더 여부를 요구하는데
    /// 그것을 재는 것은 파일시스템 호출이라 **워커에 맡긴다**(수천 개를 끌어다 놓을 수 있다 —
    /// AGENTS: UI 스레드에서 파일시스템 블로킹 호출 금지)
    pub(crate) fn pump_os_drop(
        &mut self,
        ctx: &egui::Context,
        pane_rects: &[(PanelId, egui::Rect)],
    ) {
        let dropped: Vec<std::path::PathBuf> = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .filter_map(|file| file.path.clone())
                .collect()
        });
        if dropped.is_empty() {
            return;
        }
        // 커서를 읽지 못하면 어디에 놓았는지 알 수 없다 — 아무 일도 하지 않는다
        let Some(shell) = self.shell.as_ref() else {
            return;
        };
        let Some(cursor) = shell.cursor_client_pos(ctx.pixels_per_point()) else {
            return;
        };
        let Some(target) = panel_at(pane_rects, cursor) else {
            // 사이드바·전송 큐·제목 표시줄 위에 놓았다 (FR-61)
            return;
        };
        // 놓인 자리를 값으로 뽑아 뷰 빌림을 끝낸다 — 아래 두 갈래가 모두 `self`를 쓴다
        let landed = self
            .views
            .get(&self.workspaces.active().id)
            .and_then(|view| view.os_drop_landing(target));
        match landed {
            // 원격 탭 — 폴더 여부를 워커가 재고 그 결과로 전송을 건다
            Some(OsDropTarget::Remote { site, dir }) => self.spawn_os_drop_scan(site, dir, dropped),
            // 로컬 탭 — `IFileOperation`은 경로만 받으므로 재 볼 것이 없다
            // 그 폴더에서 끌어온 것은 뺀다 — 앱 안 드롭과 같은 규칙이다 (FR-61 ⓐ · 2026-10-20)
            Some(OsDropTarget::Local(dest)) => {
                let sources = list_common::outside_of(dropped, &dest);
                if !sources.is_empty() {
                    self.start_local_transfer(dest, sources, crate::fs::file_op::Transfer::Copy)
                }
            }
            None => {}
        }
    }

    /// 이름 바꾸기 진입점 — 둘 이상 골랐으면 일괄 대화를 열고, 하나면 목록 인라인 편집을 연다
    /// (FR-73 · 사용자 답 Q5). `F2`와 우클릭 메뉴의 일괄 줄이 함께 쓴다
    pub(crate) fn open_bulk_rename(&mut self, target: Option<PanelId>, ctx: &egui::Context) {
        let Some(panel) = self.command_panel_mut(target) else {
            return;
        };
        let selected = panel.selected_local();
        if selected.len() < 2 {
            panel.begin_rename_selected();
            return;
        }
        let items = selected
            .into_iter()
            .map(|(path, is_dir)| crate::app::bulk_rename::Item { path, is_dir })
            .collect();
        self.bulk_rename.open(items, ctx);
    }
}

impl eframe::App for ExplorerApp {
    /// 창 클리어 색 — eframe 기본값은 하드코딩된 회색이라 팔레트와 어긋난다.
    /// 이것을 덮어써야 크기 조절 중 노출되는 여백까지 창 배경색으로 칠해진다
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        theme::WINDOW_BG.to_normalized_gamma_f32()
    }

    /// 종료 직전 — 지금 상태를 **실행 파일 옆의 `settings.json`**에 저장한다 (FR-11·NFR-7).
    /// 저장 실패(디스크 풀·권한)는 조용히 넘어간다 — 종료를 막을 이유가 없다
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // 진행 중이던 전송을 대기로 되돌린다 — 저장된 큐가 "전송 중"이라 주장하면
        // 다음 실행의 화면이 실제로는 아무것도 돌지 않는데 진행 중으로 보인다 (T18)
        self.runner.shutdown(&mut self.queue);
        self.saver.save(&self.collect_session());
        // 넘긴 것이 디스크에 닿을 때까지 기다린다 — 기다리지 않으면 프로세스가 먼저 끝난다
        self.saver.finish();
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // 느린 프레임 계측의 시작 — `ui` 끝에서 구간을 모아 남긴다(`crate::perf`)
        self.frame_timer = crate::perf::FrameTimer::start();
        self.intercept_close(ctx);
        self.track_window(ctx);
        self.textures.begin_frame();
        // 연결 소식은 **워크스페이스와 무관하게** 받는다 — 채널에 쌓인 것을 건너뛰면
        // 보이지 않는 워크스페이스의 원격 탭이 옛 단계로 굳는다
        let now = ctx.input(|input| input.time);
        // 큐가 상태 전이에 적을 **벽시계** 시각을 밀어 넣는다 — 위 `now`는 프레임 상대
        // 시각이라 화면에 `14:03`을 적을 수 없다. 프레임마다 한 번이면 족하다: 큐 전이는
        // 이 프레임 안에서만 일어나고 표시 단위가 초라 프레임 내 오차는 보이지 않는다.
        // 파일시스템에 닿지 않아 UI 스레드에서 불러도 프레임이 멈추지 않는다
        self.queue.set_wall_now(system_time_now());
        // 설정의 재시도 횟수를 실행기에 민다 (FR-37) — 설정 화면이 값을 바꾸면 다음 프레임에
        // 반영된다. 매 프레임 넣는 것은 대입 하나라 값싸고, 설정이 바뀌는 자리를 일일이
        // 찾아 잇는 것보다 빠뜨릴 여지가 없다
        self.runner
            .set_retry_limit(crate::app::settings::transfer_retry_count(
                self.settings.transfer_retry_count,
            ));
        self.poll_remote(now);
        // 끝난 전송의 목적지 폴더를 다시 읽는다 (FR-37) — 표시는 `poll_remote`가 남긴다
        self.pump_relist(now);
        // 드라이브 줄·연결 상태·즐겨찾기 실재 (T4 · FR-67) — 워커가 나눠 올린다
        self.poll_drives();
        self.frame_timer.mark("remote_drives");
        // 펼쳐진 로컬 폴더를 큐로 옮긴다 (FR-38)
        while let Ok((site, files, skipped)) = self.expand_rx.try_recv() {
            // 이 펼치기가 끝났다 — 상태 줄의 `펼치는 중`이 그만큼 줄어든다
            self.expanding = self.expanding.saturating_sub(1);
            // 그 사이 사이드바에서 지운 사이트면 버린다 (FR-29) — 넣으면 방금 비운 큐가
            // 되살아나 연결별 탭이 다시 선다. 읽지 못한 폴더 알림도 함께 뜻을 잃는다
            if self.detached_sites.contains(&site) {
                continue;
            }
            for (local, remote, size) in files {
                self.queue
                    .enqueue(site, TransferDirection::Upload, local, remote, size);
            }
            // 읽지 못한 폴더가 있으면 그 사실을 알린다 — 조용히 빼면 사용자는
            // 그 파일들이 왜 큐에 없는지 알 길이 없다 (plan Edge Case)
            if skipped > 0 {
                self.toast
                    .show(crate::i18n::dynamic::skipped_folders(skipped), now);
            }
        }
        self.drain_conflict_checks();
        // 셸 복사가 끝났으면 그 사실을 알린다 (FR-60)
        self.pump_local_copy(now);
        self.pump_zip_extract(now);
        self.pump_file_op(now);
        self.pump_undo(now);
        // 폴더 여부를 다 잰 OS 드롭을 전송으로 보낸다 (FR-61)
        self.pump_os_drop_scan();
        // 자리가 나면 대기 중인 전송을 워커에 맡긴다 (FR-37)
        self.runner
            .start_ready(&mut self.queue, &self.manager, &self.sites, now);
        // 활성 뷰를 **여기서** 확보한다 — 그리기(`ui`)의 `ensure_active_view`에만 맡기면
        // 첫 프레임의 이 자리는 뷰가 없어 빈손으로 지나가고, 폴더 열거가 다음 프레임에야
        // 시작된다. 그 한 프레임 사이에 창이 이미 표시돼 **빈 목록**이 보인다(2026-08-14 실측)
        self.ensure_active_view();
        self.frame_timer.mark("pumps");
        // 워커가 찾아 둔 exe·lnk·ico 아이콘을 거둔다 — 목록을 그리기 전이라 이번 프레임에
        // 바로 쓰인다. 아직 찾는 중이면 짧은 주기로 다시 그린다: 워커는 egui를 모르고(`fs`)
        // 입력이 없으면 프레임이 돌지 않아, 도착한 아이콘이 마우스를 움직일 때까지 묻힌다
        // 아이콘 텍스처 변환도 워커가 한다(`IconTextures`) — 같은 이유로 결과를 기다리는 동안 깨운다
        self.icons.pump_path_icons();
        if self.icons.has_pending_paths() || self.textures.has_pending() {
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
        }
        // 화면에 없는 워크스페이스는 폴링하지 않는다 — 전환하면 그때 밀린 결과가 반영된다
        let id = self.workspaces.active().id;
        if let Some(view) = self.views.get_mut(&id) {
            // 패널은 서로 독립이라 각자 자기 열거 결과만 처리한다
            for panel in view.panels.values_mut() {
                panel.poll(
                    &crate::ui::egui_view::repaint_of(ctx),
                    &mut self.icons,
                    &mut self.dir_cache,
                );
                // 옮겨 간 폴더를 최근 경로에 쌓는다 (FR-75). **이 대입은 리뷰가 지키는 자리다** —
                // `ExplorerApp`은 시험에서 만들 수 없다. 앞뒤 층은 시험이 덮는다: 패널이 세우는
                // 것(`ui/panel/tests.rs`), 쌓는 규칙(`app::recent`), 저장(`ui::session::with_recent`)
                if let Some(dir) = panel.take_visited() {
                    self.recent.visit(&dir);
                }
            }
            // 두 패널 비교 — 이번 프레임에 목록이 바뀌었으면 다시 견준다 (FR-79)
            view.sync_compare(ctx);
        }
        self.frame_timer.mark("panels_poll");
        self.sync_subtitle();
        self.pump_auto_refresh(&crate::ui::egui_view::repaint_of(ctx), now);
        self.pump_rescan(now);
        self.pump_autosave(&crate::ui::egui_view::repaint_of(ctx), now);
        self.frame_timer.mark("logic_rest");
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let mut menu = None;
        // 키 소유는 그리기 클로저 안에서 옮겨진다 — 그 안은 `self`가 통째로 빌려져 있어
        // 지역 값으로 들고 나와 클로저가 끝난 뒤에 돌려놓는다
        let mut key_owner = self.key_owner;
        // **접힌 사이드바는 키를 쥐지 못한다** (FR-12) — 접힌 프레임에는 사이드바를 그리는
        // 블록 자체가 돌지 않아 소유를 놓을 기회가 없고, 그대로 두면 파일 목록을 누르기
        // 전까지 `F2`·`Delete`가 아무 데도 가지 않는다(품질 리뷰 m1)
        if self.sidebar_collapsed {
            key_owner = menu::KeyOwner::FileList;
        }
        // 목록에서 확정된 이름 (FR-64) — 셸에 거는 것은 그리기가 끝난 뒤다
        let mut rename = None;
        let mut panel_command = None;
        let mut remote_action = None;
        let mut remote_url = None;
        let mut closed_conns = Vec::new();
        // 목록에 끌어다 놓은 것 (FR-38) — 큐에 넣는 것은 그리기가 끝난 뒤다
        let mut dropped = None;
        // 이번 프레임의 패널 자리 (FR-61) — OS 드롭이 놓인 패널을 고르는 데 쓴다
        let mut pane_rects: Vec<(PanelId, egui::Rect)> = Vec::new();
        // 원격 목록에서 고른 메뉴 항목 (FR-39)
        let mut remote_menu = None;
        // 원격 트리가 청한 하위 조회 (T24)
        let mut tree_requests = Vec::new();
        let mut favorite = None;
        // 사이트 관리자의 `연결(C)`이 쓸 분할 영역 — 모달은 CentralPanel 밖에서 그리므로
        // 안에서 정해지는 이 값을 밖으로 들고 나온다
        let mut layout_area = None;
        // 타이틀바를 먼저 그린다 — 남는 영역이 아래 CentralPanel의 몫이 된다 (FR-22)
        let titlebar_command = self.show_titlebar(ui, &ctx);
        self.frame_timer.mark("titlebar");
        // eframe이 주는 Ui는 여백·배경이 없다 — CentralPanel로 감싸야 바탕이 칠해진다.
        // **기본 여백은 끈다**(`Frame::NONE` + 바탕색): egui의 중앙 패널은 사방에 여백을 두는데,
        // 그만큼 패널 줄이 타이틀바 선에서 떨어져 뜬다(사용자 보고). 이 앱의 화면은 창
        // 가장자리까지 꽉 차는 탐색기 배치다 — 여백이 필요한 곳은 각 패널이 스스로 둔다
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(theme::WINDOW_BG))
            .show(ui, |ui| {
                if !self.korean_font {
                    ui.colored_label(theme::TEXT_MUTED, crate::i18n::app_font_fallback());
                }
                if !self.shell_available() {
                    ui.colored_label(theme::TEXT_MUTED, crate::i18n::app_shell_menu_unavailable());
                }
                // 하단 상태 표시줄·도크를 사이드바보다 **먼저** 뗀다 — egui 패널은 먼저 그린 쪽이
                // 넓은 자리를 가져가므로, 순서를 뒤집으면 둘 다 사이드바를 뺀 폭에만 그려진다.
                // 창 폭 전체를 가로지르는 것이 디자인이다 (FR-36·FR-40)
                self.show_status_bar(ui);
                self.show_dock(ui);

                let mut sidebar_actions = Vec::new();
                if !self.sidebar_collapsed {
                    // 연결 상태를 먼저 모은다 — 아래 클로저가 `self`를 통째로 빌린다
                    let connected = self.connected_sites();
                    // 사이드바가 자기 배경·여백을 직접 그리므로 egui 기본 프레임은 끈다
                    let panel = egui::Panel::left(egui::Id::new("workspace_sidebar"))
                        .resizable(true)
                        .default_size(self.sidebar_width)
                        .size_range(egui::Rangef::new(
                            SIDEBAR_MIN_WIDTH as f32,
                            SIDEBAR_MAX_WIDTH as f32,
                        ))
                        .frame(egui::Frame::NONE)
                        .show(ui, |ui| {
                            // 이 프레임에 F2를 받을 자격을 먼저 알린다 (FR-12) —
                            // 인자로 넘기지 않는 이유는 `set_owns_keys` 주석에 있다
                            self.sidebar
                                .set_owns_keys(key_owner == menu::KeyOwner::Sidebar);
                            self.sidebar.show(
                                ui,
                                &self.workspaces,
                                &self.sites,
                                &connected,
                                &mut self.icons,
                                &mut self.textures,
                            )
                        });
                    self.sidebar_width = panel.response.rect.width();
                    // 사이드바를 누른 프레임에는 무수식 키가 그쪽으로 간다 (FR-12).
                    // 패널 쪽 전이는 아래 `show_layout`이 돌려주는 `pressed_panel`이 맡는다 —
                    // 그 판정을 여기서 다시 하지 않는 이유는 분할 영역을 아직 모르기 때문이다
                    let pressed_sidebar = ctx
                        .input(|input| {
                            input
                                .pointer
                                .any_pressed()
                                .then(|| input.pointer.interact_pos())
                        })
                        .flatten()
                        .is_some_and(|pos| panel.response.rect.contains(pos));
                    key_owner = menu::next_key_owner(
                        key_owner,
                        pressed_sidebar.then_some(menu::KeyOwner::Sidebar),
                    );
                    // 조작은 모아 두었다가 아래에서 처리한다 — 연결은 분할 영역을 알아야 하는데
                    // 그 영역은 **사이드바를 뺀 나머지**라 여기서는 아직 정해지지 않았다
                    sidebar_actions = panel.inner;
                }

                // 미리보기 창은 사이드바 다음·분할 영역 앞에서 뗀다 — 남는 자리가 분할 영역이다 (FR-76).
                // 대상은 활성 워크스페이스의 활성 패널이다. **이 배선은 리뷰가 지키는 자리다** —
                // 대상 판정(`PanelState::preview_target`)과 창 상태(`PreviewPane`)는 시험이 덮는다
                if self.preview.is_open() {
                    let target = self
                        .views
                        .get(&self.workspaces.active().id)
                        .and_then(|view| view.panels.get(&view.active))
                        .map_or(crate::ui::preview::PreviewTarget::Nothing, |panel| {
                            panel.preview_target()
                        });
                    self.preview.update(target, &ctx);
                    egui::Panel::right(egui::Id::new("preview_pane"))
                        .resizable(true)
                        .default_size(crate::ui::preview::DEFAULT_WIDTH)
                        .size_range(egui::Rangef::new(
                            crate::ui::preview::MIN_WIDTH,
                            crate::ui::preview::MAX_WIDTH,
                        ))
                        .frame(egui::Frame::NONE.fill(theme::SURFACE_BG))
                        .show(ui, |ui| self.preview.show(ui));
                }
                let area = splitter::to_layout_rect(ui.available_rect_before_wrap());
                layout_area = Some(area);
                let now = ui.input(|input| input.time);
                for action in sidebar_actions {
                    self.handle_sidebar(action, area, now, &ctx);
                }
                // 단축키는 프레임당 한 번만 소비한다(`consume_shortcut`이 입력을 소모한다).
                // 메뉴와 단축키가 같은 프레임에 겹쳐도 둘 다 실행한다
                // 모달이 떠 있는 동안에는 단축키를 받지 않는다 — 모달은 입력을 막는다는 뜻이다
                // (워크스페이스 삭제 확인 · 서버 지문 확인)
                // **창이 본 `Ctrl+V`는 조건과 무관하게 프레임마다 거둔다** — 거두지 않으면
                // 모달이 떠 있던 동안 눌린 것이 표시로 남아 모달을 닫는 순간 뒤늦게 나간다
                let paste_pressed = crate::ui::shell_host::take_paste_pressed();
                // 마우스 옆 버튼도 같은 이유로 프레임마다 거둔다 — 모달이 떠 있던 동안
                // 눌린 것이 표시로 남아 뒤늦게 나가면 안 된다
                let app_nav = crate::ui::shell_host::take_app_nav();
                let shortcut_command = if self.pending_remove.is_some()
                    || self.pending_site_remove.is_some()
                    || self.hostkey.is_open()
                    || self.site_manager.is_open()
                    || self.quick_open.is_open()
                {
                    None
                } else {
                    // 클립보드 키는 egui가 키 이벤트로 주지 않아 따로 받는다
                    // (`poll_clipboard_keys` 주석 — 2026-08-22 사용자 보고)
                    // 마우스 옆 버튼(뒤로·앞으로)도 같은 자리에서 받는다 — 모달이 떠 있으면
                    // 키와 마찬가지로 듣지 않는다
                    menu::poll_shortcuts(&ctx, self.key_owner)
                        .or_else(|| menu::poll_clipboard_keys(&ctx, self.key_owner, paste_pressed))
                        .or_else(|| menu::poll_mouse_nav(&ctx, app_nav))
                };
                // 단축키·타이틀바 명령은 대상을 지정하지 않는다 — 활성 패널에 적용된다
                for command in shortcut_command.into_iter().chain(titlebar_command) {
                    self.apply_command(command, None, area, &ctx);
                }
                // 확보와 사용을 나눈다 — 아래 호출이 `views`와 `icons`·`textures`를 동시에 빌린다
                let id = self.workspaces.active().id;
                // 탭 배지·드롭다운이 상태 점을 그리는 데 쓴다 — 빌림이 겹치지 않게 미리 모은다
                let connected = self.connected_sites();
                // `logic`에서 이미 확보했지만 여기서 한 번 더 확인한다 — 사이드바 조작이
                // 이 프레임 안에서 활성 워크스페이스를 바꿀 수 있고, 그 워크스페이스는
                // 아직 뷰가 없을 수 있다
                self.ensure_active_view();
                if let Some(view) = self.views.get_mut(&id) {
                    // 전송 대상은 **그리기 전에** 정한다 — 아이콘이 가리키는 곳과 실제로 가는
                    // 곳이 같은 값에서 나와야 한다 (FR-54)
                    let targets = view.transfer_targets();
                    let compare = view.compare_pair();
                    let outcome = splitter::show_layout(
                        ui,
                        &ctx,
                        &mut view.layout,
                        &mut view.panels,
                        &mut view.active,
                        &mut self.icons,
                        &mut self.textures,
                        RemoteView {
                            sites: &self.sites,
                            connected: &connected,
                            tree: &self.tree_cache,
                        },
                        DisplayRules {
                            show_extensions: self.settings.show_extensions,
                            show_hidden: self.settings.show_hidden,
                            show_system: self.settings.show_system,
                        },
                        targets,
                        &self.favorites.entries(),
                        self.drives.rows(),
                        compare,
                    );
                    // 이번 프레임에 눌린 패널이 다음 전송의 대상이 된다 — 팝업에 가린 클릭은
                    // 여기 오지 않는다(`pressed_panel` 설명). 메뉴 실행보다 **앞서** 반영해야
                    // 방금 우클릭한 패널이 곧 올리기 대상이 된다
                    if let Some(pressed) = outcome.pressed_panel {
                        view.note_pressed(pressed);
                    }
                    // 패널을 누르면 무수식 키가 파일 목록으로 돌아온다 (FR-12)
                    key_owner = menu::next_key_owner(
                        key_owner,
                        outcome.pressed_panel.map(|_| menu::KeyOwner::FileList),
                    );
                    menu = outcome.menu;
                    rename = outcome.rename;
                    panel_command = outcome.command;
                    remote_action = outcome.remote;
                    remote_url = outcome.remote_url;
                    closed_conns = outcome.closed_conns;
                    dropped = outcome.drop;
                    pane_rects = outcome.pane_rects;
                    remote_menu = outcome.remote_menu;
                    tree_requests = outcome.tree_requests;
                    favorite = outcome.favorite;
                    // 열어 본 드라이브의 연결 상태를 드라이브 목록에 반영한다 (T6).
                    //
                    // **이 홉은 컴파일러도 시험도 미치지 않는다** — 필드별 대입이라 빠뜨려도
                    // 빌드가 통과하고, `ExplorerApp`은 실 HWND(`CreationContext`)가 있어야
                    // 만들어져 프레임을 돌리는 시험을 세울 수 없다(AGENTS: UI 로직 비대상).
                    // 이 `for`문을 지워도 붉어지는 시험이 없으니 **리뷰가 지키는 자리**다.
                    // 앞뒤 층은 시험이 덮는다 — 패널이 관측을 세우는 것(`ui/panel/tests.rs`),
                    // 여럿을 모으는 것(`ui/splitter.rs`), 반영 규칙(`app/drives.rs`)
                    for (path, reachable) in outcome.drive_observed {
                        self.drives.observe(&path, reachable);
                    }
                    // 패널이 만든 새 폴더·새 파일을 되돌리기 기록에 담는다 (FR-74).
                    // **이 홉도 리뷰가 지키는 자리다** — 위 드라이브 관측과 같은 이유로 시험이
                    // 닿지 않는다. 앞뒤 층은 시험이 덮는다 — 패널이 올리는 것(`ui/panel/tests.rs`),
                    // 모으는 것(`ui/splitter.rs`), 기록으로 바꾸는 것(`fs::undo`)
                    for (path, stamp) in outcome.created {
                        self.undo_log
                            .push(crate::fs::undo::entry_for_created(&path, stamp));
                    }

                    // OS에서 끌어온 파일이 창 위를 지나는 동안 놓일 패널을 두른다 (FR-61).
                    // **`show_layout`이 돌아온 뒤에 그린다** — 강조할 패널을 정하려면 그
                    // 함수가 반환한 `pane_rects`가 필요해, 인자로 되먹이면 순환이 된다
                    let hovering = ctx.input(|input| !input.raw.hovered_files.is_empty());
                    // 끌고 있지 않으면 커서를 읽지 않는다 — 이 자리는 매 프레임 도는데
                    // `GetCursorPos`·`ScreenToClient`는 끌고 있을 때만 쓸 값을 만든다
                    let cursor = hovering
                        .then(|| {
                            self.shell
                                .as_ref()
                                .and_then(|shell| shell.cursor_client_pos(ctx.pixels_per_point()))
                        })
                        .flatten();
                    // 받지 않는 패널(zip 탭)은 두르지 않는다 — 놓아도 아무 일이 없다 (FR-78)
                    if let Some(target) = drop_highlight(hovering, cursor, &pane_rects)
                        && self
                            .views
                            .get(&self.workspaces.active().id)
                            .is_some_and(|view| view.os_drop_landing(target).is_some())
                        && let Some((_, rect)) = pane_rects.iter().find(|(id, _)| *id == target)
                    {
                        splitter::draw_drop_highlight(ui, *rect);
                    }
                }
                // 패널 메뉴 명령은 그리기가 끝난 뒤에 실행한다 — 분할·닫기는 트리를 바꾸므로
                // 이번 프레임의 배치와 어긋나고, `apply_command`가 앱 전체를 빌려야 한다.
                // 대상은 메뉴를 연 패널이지 활성 패널이 아니다 (D16)
                if let Some((target, command)) = panel_command {
                    self.apply_command(command, Some(target), area, &ctx);
                }
                if let Some((target, action)) = remote_action {
                    self.apply_remote_action(target, action);
                }
                if let Some((target, url)) = remote_url {
                    self.open_remote_url(target, url, area);
                }
                // 끌어다 놓은 것을 처리한다 — 어느 패널에 놓였는지는 쓰지 않는다(항목의
                // 종류와 놓은 자리의 종류만으로 무엇을 할지가 정해진다).
                //
                // **로컬끼리는 전송이 아니라 셸 복사·이동이다** (FR-60) — `start_transfer`보다
                // 먼저 갈라야 한다. 그쪽은 전송 큐에 넣는 앞문이라 복사할 것이 흘러들면
                // 옮기지도 못한 채 큐에 쌓인다. 이동인가는 **놓는 프레임의 Shift**다 (plan D9)
                if let Some((_, drop)) = dropped.take() {
                    let shift = ctx.input(|input| input.modifiers.shift);
                    match list_common::local_drop(&drop, shift) {
                        Some(local) => {
                            self.start_local_transfer(local.dest, local.sources, local.how)
                        }
                        None => self.start_transfer(drop),
                    }
                }
                // OS(탐색기·바탕화면)에서 끌어온 것 (FR-61) — 앱 안의 드래그와 통로가
                // 다르다. 그리기가 끝난 뒤라야 이번 프레임의 패널 자리를 쓸 수 있다
                self.pump_os_drop(&ctx, &pane_rects);
                // 원격 메뉴가 고른 것 — 대화가 필요한 것은 여기서 열리기만 한다
                if let Some((target, (action, targets))) = remote_menu.take() {
                    self.apply_remote_menu(target, action, targets);
                }
                // 트리 메뉴가 고른 즐겨찾기 조작 (FR-56) — 어느 패널에서 골랐는지는 쓰지
                // 않는다(목록이 앱에 하나뿐이라 모든 패널이 같은 것을 본다).
                // 무엇이 늘고 주는지의 규칙은 `FavoriteStore::apply`에 있다
                if let Some((_, action)) = favorite.take() {
                    self.favorites.apply(action);
                }
                // 원격 위치가 바뀐 패널은 목록을 다시 읽는다 — 트리 선택(T24 Acceptance ⑤)과
                // 상위 이동이 이 길을 함께 쓴다
                self.list_moved_panels();
                // 트리가 펼쳐진 폴더의 하위를 청한다 (T24)
                for (_, request) in tree_requests.drain(..) {
                    if let TreeRequest::Remote { conn, path } = request {
                        self.request_tree_children(conn, path);
                    }
                }
                // 마지막 원격 탭이 닫힌 연결을 접는다 — 워커와 소켓이 여기서 회수된다 (FR-32)
                for conn in closed_conns {
                    self.release_conn(conn);
                }
            });
        self.frame_timer.mark("central");

        // 삭제 확인은 egui 모달이라 `CentralPanel` 밖에서 그려도 된다(자체 레이어를 쓴다)
        self.show_remove_confirm(&ctx);
        // 사이드바에서 사이트를 지우기 전의 확인도 같다 (FR-29) — 배치를 알아야
        // 패널을 닫을 수 있어 그 영역을 함께 넘긴다
        self.show_site_remove_confirm(&ctx, layout_area);
        // 서버 지문 확인도 같다. 사용자가 고를 때까지 그 연결의 워커는 기다리고 있다 (D15)
        self.hostkey.show(&ctx);
        // 사이트 관리자도 자체 레이어를 쓴다 (FR-27)
        self.show_site_manager(&ctx, layout_area);
        self.sync_tray(ctx.input(|input| input.time));
        self.poll_tray(&ctx);
        self.hide_on_start(&ctx);
        self.show_settings_dialog(&ctx);
        // 오픈소스 라이선스 대화 (FR-57) — 상태를 저장하지 않아 배선이 한 줄이다
        self.license_dialog.show(&ctx);
        // 일괄 이름 바꾸기 (FR-73) — `적용`을 누른 프레임에만 셸에 건다
        if let Some(pairs) = self.bulk_rename.show(&ctx) {
            self.start_rename_many(pairs);
        }
        // 빠른 이동 팔레트 (FR-75) — 고른 프레임에 그곳으로 간다
        if let Some(target) = self.quick_open.show(&ctx) {
            self.go_to_palette_target(target, &crate::ui::egui_view::repaint_of(&ctx));
        }
        // 정보 대화 (FR-58) — 마찬가지로 상태를 저장하지 않는다
        self.about_dialog.show(&ctx);
        // 원격 파일 작업 대화 (FR-39)
        self.show_remote_dialogs(&ctx);
        // 같은 이름 확인 대화 (FR-55) — 이것이 닫히기 전에는 그 전송이 큐에 들어가지 않는다
        self.show_conflict_dialog(&ctx);
        // 업데이트 워커가 보내온 것을 거둔다 (FR-62) — 상태가 바뀌면 배지·알림이 따라온다
        self.pump_update(&ctx);
        // 전송 중 업데이트 확인 대화 (D5)
        self.show_update_confirm(&ctx);
        // 알림은 모든 것 위에 뜬다 — 대화가 닫힌 뒤에도 남아 있어야 한다 (FR-43)
        self.toast.show_ui(&ctx);
        // 로그 복사는 그리기가 끝난 뒤에 보낸다 (`⧉` — FR-40)
        if let Some(text) = self.pending_clipboard.take() {
            ctx.copy_text(text);
        }

        // 우클릭 요청이 왔으면 **이 프레임 안에서** 메뉴를 연다 — 셸 조회는 워커에 청하고
        // 여기서는 뼈대만 세우므로(`fs::shell_menu_worker`) 그리기 도중에 불러도 된다
        self.key_owner = key_owner;
        if let Some(request) = rename {
            self.start_rename(request);
        }
        if let Some(request) = menu {
            self.open_shell_menu(&ctx, request);
        }
        // 열려 있으면 그린다 — 모든 패널 위에 떠야 해서 그리기 맨 끝이다
        self.show_shell_menu(&ctx);
        self.frame_timer.mark("dialogs_menu");

        // **종전 표준 메뉴만** 그리기가 모두 끝난 뒤에 띄운다 — `TrackPopupMenuEx`가 자체
        // 메시지 루프를 돌려 이벤트 루프를 재진입시키므로, 위젯 트리가 절반만 구성된 상태로
        // 들어가면 안 된다
        // **우리가 그리는 메뉴는 세지 않는다** — 종전에는 우클릭 요청 자체를 셌지만
        // (`TrackPopupMenuEx`가 그 프레임에서 바로 모달로 들어갔다), 지금 그 자리에서 뜨는
        // 것은 egui 메뉴라 메시지 루프를 돌리지 않는다. 미뤄야 하는 것은 **자체 메시지 루프를
        // 도는 것끼리**이고 그것은 아래 표준 메뉴 하나뿐이다
        // **띄울 차례인가는 `take_ready`가 정한다** — 아직이면 프레임을 하나 줄이고
        // `None`을 준다(그동안 우리 메뉴가 없는 화면이 표시된다).
        //
        // 아래 두 pump를 미루는 판정은 **띄우는 프레임에만** 참이어야 한다 — 기다리는
        // 동안에도 참으로 두면 그 프레임들의 파일 대화·드래그가 까닭 없이 밀린다
        let ready = shell_menu::take_ready(&mut self.pending_show_more);
        let shell_menu_pending = ready.is_some();
        if self.pending_show_more.is_some() {
            // 기다리는 중이다 — 입력이 없어도 다음 프레임을 그려야 그 화면이 표시된다
            ctx.request_repaint();
        }
        if let (Some(pending), Some(shell)) = (ready, self.shell.as_ref()) {
            // egui 좌표는 논리 포인트라 물리 픽셀로 되돌린 뒤 화면 좌표로 바꾼다
            let scale = ctx.pixels_per_point();
            let (x, y) = shell.to_screen(
                (pending.pos.x * scale) as i32,
                (pending.pos.y * scale) as i32,
            );
            shell.popup(&pending.folder, &pending.items, x, y);
        }
        // `기본 메뉴`는 사용자가 닫을 때까지 여기서 돌아오지 않는다 — 그 시간이 프리징으로
        // 읽히지 않게 이 구간만 따로 적는다(D14)
        self.frame_timer.mark("legacy_menu");
        // 사이트 목록 파일 대화도 같은 제약이다 (FR-59). **셸 메뉴가 뜬 프레임에는 미룬다** —
        // 두 모달을 겹쳐 띄우면 어느 쪽이 답을 기다리는지 알 수 없다. 요청은 그대로 남아
        // 다음 프레임에 뜬다
        if !shell_menu_pending {
            self.pump_site_file_dialog(&ctx);
        }
        // 창 밖으로 끌고 나간 로컬 항목을 OS 드래그로 넘긴다 (FR-61 내보내기).
        // **셸 메뉴가 뜬 프레임에는 미룬다** — `DoDragDrop`도 자체 메시지 루프를 돌려
        // 겹치면 어느 쪽이 답을 기다리는지 알 수 없다. 바로 위 파일 대화와는 같은 프레임에
        // 이어 불릴 수 있지만, 그쪽이 답을 받고 돌아온 뒤라 실제로 겹치지는 않는다
        if !shell_menu_pending {
            self.pump_export_drag(&ctx);
        }
        self.frame_timer.mark("ui_rest");
        // 느린 프레임을 구간별로 남긴다 (`crate::perf` — 계측이 꺼져 있으면 구간이 비어 있다)
        if let Some(line) =
            crate::perf::slow_frame_line(self.frame_timer.phases(), crate::perf::SLOW_FRAME)
        {
            crate::perf::log(|| line);
        }
    }
}

/// OS 드래그가 창 위를 지나는 동안 강조할 패널 — 없으면 `None` (FR-61).
///
/// **대상은 OS 드래그뿐이다** — 앱 안의 탭↔탭 드래그는 끌고 있는 첫 항목의 그림이 커서를
/// 따라오고(`ui::drag_preview` — FR-38) 놓일 자리는 그 커서 아래 목록이 그대로 보이므로,
/// 테두리까지 더하면 표시가 둘이 된다. OS 드래그에는 그 그림도 목록 반응도 없다.
///
/// **2026-08-21 정정**: 종전 주석은 egui가 끄는 항목의 그림을 알아서 그려 준다는 전제로
/// 이 한정을 설명했으나 사실이 아니다 — egui는 페이로드를 세워도 커서 아이콘만 `Grabbing`으로
/// 바꾼다(`egui::DragAndDrop`의 `on_end_pass`). 그림은 이제 앱이 직접 그린다.
///
/// 판정을 그리기와 떼어 둔 이유는 이것만 시험할 수 있게 하기 위함이다 — 그리는 쪽은
/// 실제 `Ui`가 있어야 돈다
pub(crate) fn drop_highlight(
    hovering: bool,
    cursor: Option<egui::Pos2>,
    pane_rects: &[(PanelId, egui::Rect)],
) -> Option<PanelId> {
    if !hovering {
        return None;
    }
    panel_at(pane_rects, cursor?)
}

/// 그 자리에 있는 패널 — 어느 사각형에도 들지 않으면 `None` (FR-61).
///
/// **뒤에서부터 찾는다** — `pane_rects`는 그리기 순서대로라 겹치면 나중에 그린 것이 위다.
/// 겹치는 일은 드물지만(분할 트리는 자리를 나눈다) 경계에서 두 사각형이 한 점을 함께
/// 담을 수 있어, 그때 위에 보이는 쪽을 고른다
pub(crate) fn panel_at(pane_rects: &[(PanelId, egui::Rect)], pos: egui::Pos2) -> Option<PanelId> {
    pane_rects
        .iter()
        .rev()
        .find(|(_, rect)| rect.contains(pos))
        .map(|(id, _)| *id)
}
