use super::*;
use eframe::egui;

/// 트리 토글 아이콘 — 로컬·원격이 같은 표식을 쓰고, 무엇의 트리인지는 툴팁이 말한다.
///
/// 문구(`폴더 트리`·`원격 트리`)를 그대로 두면 좁은 패널에서 상태 줄의 절반을 먹는다
pub(super) const TREE_TOGGLE_ICON: &str = egui_phosphor::regular::TREE_VIEW;

/// 보기 버튼 아이콘 — 트리 토글 바로 오른쪽에 서며 누르면 보기 모드 8종이 뜬다 (FR-23).
///
/// 모드마다 바꾸지 않고 하나로 둔다(2026-09-29 사용자 선택) — 아이콘 보기 넷은 크기만 달라
/// 글리프로 갈리지 않고, 지금 모드는 목록 모양과 팝업의 점이 이미 보인다
pub(super) const VIEW_MODE_ICON: &str = egui_phosphor::regular::SQUARES_FOUR;

impl PanelState {
    /// 이 패널을 지금 쓰고 있는지 재 둔다 (FR-67 · D10).
    ///
    /// **이 패널 위의 누름·스크롤과, 어디서 왔든 글쇠 입력을 함께 센다** — egui는 글쇠가
    /// 어느 패널의 것인지 알려 주지 않는다. 넉넉히 세는 쪽이 안전하다: 이 값은 재조회를
    /// **한 주기 미루는** 데만 쓰여 과하게 세면 목록이 조금 늦게 갱신될 뿐이다.
    ///
    /// **마우스가 지나가는 것만으로는 세지 않는다** — 읽느라 커서를 올려 둔 것뿐인데
    /// 갱신이 영영 멎으면 자동 갱신이 있으나 마나가 된다
    fn note_input(&mut self, ui: &egui::Ui) {
        let rect = ui.max_rect();
        let (now, touched) = ui.ctx().input(|input| {
            let over = input
                .pointer
                .interact_pos()
                .is_some_and(|at| rect.contains(at));
            let pointer =
                over && (input.pointer.any_down() || input.smooth_scroll_delta != egui::Vec2::ZERO);
            let typed = input.events.iter().any(|event| {
                matches!(
                    event,
                    egui::Event::Key { pressed: true, .. } | egui::Event::Text(_)
                )
            });
            (input.time, pointer || typed)
        });
        if touched {
            self.last_input_at = now;
        }
    }

    /// 패널 하나를 그리고 이번 프레임의 조작을 처리한다.
    /// 세로 구성은 탭 스트립 / 주소창 / 상태 줄 / (폴더 트리 | 파일 목록)이며,
    /// 트리를 숨기면 목록이 그 폭까지 차지한다 (FR-9).
    ///
    /// 셸 메뉴 요청과 분할 요청은 실행하지 않고 반환한다 — 셸 메뉴는 모달이라 그리기가 끝난 뒤에
    /// 띄워야 하고, 분할은 트리를 바꾸므로 이 패널을 그리는 도중에 할 수 없다
    // 인자가 여덟인 이유는 `show_layout`과 같다 — 그리기에 필요한 자원과 앱이 정한 규칙이
    // 그만큼이고, 묶어 넘기면 여기서 다시 풀어야 한다
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        icons: &mut IconCache,
        textures: &mut IconTextures,
        remote: RemoteView<'_>,
        menu_state: PanelMenuState,
        targets: TransferTargets,
        favorites: &[FavoriteEntry],
        drives: &[DriveRow],
    ) -> PanelOutcome {
        self.note_input(ui);
        let thumbs_before = self.thumb_textures.len();
        self.thumb_textures.sync(ui.ctx(), &self.thumbs);
        if self.thumb_textures.len() != thumbs_before {
            ui.ctx().request_repaint();
        }
        let strip = crate::ui::tabs::show_tab_strip(ui, &self.tabs, remote, menu_state, targets);
        let tab = self.tabs.active();
        // 주소 스트립은 로컬·원격이 같은 부품이다 (FR-31) — 갈리는 것은 가리키는 곳과
        // 그 탭의 히스토리뿐이라, 그 둘만 소스에 맞춰 골라 넘긴다
        let (target, can_back, can_forward) = match &tab.source {
            TabSource::Local(path) => (
                AddressTarget::Local(path.as_path()),
                tab.history.can_back(),
                tab.history.can_forward(),
            ),
            TabSource::Remote { path, .. } => (
                AddressTarget::Remote(path),
                tab.remote_history.can_back(),
                tab.remote_history.can_forward(),
            ),
            // zip 뿌리에서도 뒤로 갈 수 있다 — zip 이 있는 폴더로 나온다 (FR-78)
            TabSource::Zip { archive, inner } => (
                AddressTarget::Zip { archive, inner },
                true,
                tab.zip_history.can_forward(),
            ),
        };
        let address = self
            .address
            .show(ui, target, can_back, can_forward, self.list.filter());
        let nav = address.nav;
        if let Some(text) = address.filter {
            self.change_filter(&text, &crate::ui::egui_view::repaint_of(ctx));
        }
        if address.filter_submitted {
            self.start_search(&crate::ui::egui_view::repaint_of(ctx));
        }

        // 상태 줄은 트리 위까지 걸쳐 **패널 전폭**을 쓴다 — 트리 토글이 자기가 여는 트리
        // 위쪽에 서야 무엇을 여는 버튼인지 읽힌다 (2026-08-16 사용자 결정).
        // 연결되지 않은 원격 탭은 항목 수를 모른다 (인벤토리 #95)
        let connected = !matches!(
            &self.tabs.active().source,
            TabSource::Remote { phase, .. } if *phase != TabPhase::Ok
        );
        self.show_status_bar(ui, connected);
        ui.separator();

        // 트리는 상태 줄 아래 좌측 고정폭을 차지한다.
        // 여기서 나뉘므로 트리와 목록은 저절로 같은 높이에서 시작한다
        let area = ui.available_rect_before_wrap();
        let split_x = area.left() + TREE_WIDTH.min(area.width());
        let mut tree_outcome = None;
        let content = if self.tree_visible {
            let tree_rect = egui::Rect::from_min_max(area.min, egui::pos2(split_x, area.bottom()));
            ui.painter().rect_filled(tree_rect, 0.0, theme::SURFACE_BG);
            ui.painter().vline(
                split_x,
                area.y_range(),
                egui::Stroke::new(TREE_BORDER, theme::TREE_LINE),
            );
            // 원격 탭이면 지금 보는 곳의 최상단을 뿌리로 삼는다 (#94 — 툴팁도 함께 갈린다)
            let source = match self.remote_tree_root() {
                Some((conn, root)) => TreeSource::Remote {
                    conn,
                    root,
                    cache: remote.tree,
                },
                None => TreeSource::Local,
            };
            tree_outcome = ui
                .scope_builder(
                    // 이름을 붙이지 않으면 형제 영역과 같은 id를 갖게 되고, 그 안의 위젯 id까지
                    // 함께 겹친다(egui는 이름 없는 하위 영역에 전부 같은 이름을 준다)
                    egui::UiBuilder::new()
                        .id_salt("tree")
                        .max_rect(tree_rect.shrink(TREE_PAD)),
                    |ui| {
                        ui.set_clip_rect(tree_rect);
                        self.tree
                            .show(ui, source, favorites, drives, icons, textures)
                    },
                )
                .inner
                .into();
            egui::Rect::from_min_max(egui::pos2(split_x + TREE_BORDER, area.top()), area.max)
        } else {
            // 트리를 감추면 그 코드가 통째로 건너뛰어져 우클릭 메뉴가 스스로 닫히지 못한다 —
            // 여기서 비우지 않으면 다시 켤 때 옛 메뉴가 그대로 떠 있다 (FR-56)
            self.tree.close_menu();
            area
        };
        let (action, remote_action, drop, remote_menu) = ui
            .scope_builder(
                egui::UiBuilder::new().id_salt("content").max_rect(content),
                |ui| {
                    ui.set_clip_rect(content);
                    self.show_content(ui, icons, textures, remote, targets)
                },
            )
            .inner;

        // 탭·탐색은 여기서 바로 처리해도 된다(모달이 없다). 셸 메뉴만 호출부로 올려보낸다
        let mut tree_requests = Vec::new();
        let mut favorite = None;
        if let Some(outcome) = tree_outcome {
            // 즐겨찾기 목록은 앱이 하나만 들고 있으므로 조작은 값으로 올려보낸다
            favorite = outcome.favorite;
            match outcome.chosen {
                // 트리에서 고른 폴더로 목록이 이동한다 (Acceptance ⑤)
                Some(TreeChoice::Local(path)) => {
                    self.navigate(path, &crate::ui::egui_view::repaint_of(ctx))
                }
                Some(TreeChoice::Remote(path)) => self.navigate_remote(path),
                None => {}
            }
            for request in outcome.requests {
                match request {
                    // 로컬 열거는 트리가 직접 워커를 띄운다 — 연결이 필요 없다
                    TreeRequest::Local(path) => self.tree.start_local_load(path, ctx),
                    // 원격은 앱이 보낸다 — 연결을 아는 것은 앱이다
                    remote => tree_requests.push(remote),
                }
            }
        }
        let closed_conn = strip.tab.and_then(|tab_action| {
            self.handle_tab(tab_action, &crate::ui::egui_view::repaint_of(ctx))
        });
        if let Some(nav) = nav {
            self.handle_nav(nav, &crate::ui::egui_view::repaint_of(ctx));
        }
        // 확정된 이름은 메뉴 요청과 갈래가 달라 먼저 꺼낸다 — 한 프레임에 둘이 함께
        // 일어나지 않으므로(편집 중에는 우클릭 메뉴가 열리지 않는다) 순서는 문제되지 않는다
        let rename = self.take_rename(&action);
        PanelOutcome {
            rename,
            menu: self.handle_list_action(action, &crate::ui::egui_view::repaint_of(ctx)),
            // 드롭다운·드롭존에서 고른 사이트는 명령으로 올려 보낸다 —
            // 새 탭 생성·연결은 앱이 한다 (T13 착지 규약).
            // 마지막 탭을 닫은 프레임에는 패널 닫기가 우선이다 — 그 패널은 사라진다
            command: if std::mem::take(&mut self.close_requested) {
                Some(Command::ClosePanel)
            } else {
                strip.open_site.map(Command::OpenSiteTab).or(strip.command)
            },
            remote: remote_action,
            remote_url: self.pending_remote_url.take(),
            closed_conn,
            drop,
            remote_menu,
            favorite,
            tree_requests,
            drive_observed: self.observed_drive.take(),
            created: self.created.take(),
        }
    }

    /// 패널 상태 줄 — 트리 토글·보기 버튼·진행 상황과 항목 수를 **패널 전폭**에 둔다.
    ///
    /// 트리 위가 아니라 트리를 포함한 폭을 쓰는 이유는, 토글이 여는 것이 왼쪽 트리라서
    /// 버튼이 그 트리 위쪽에 있어야 무엇을 여는지 읽히기 때문이다 (2026-08-16 사용자 결정)
    fn show_status_bar(&mut self, ui: &mut egui::Ui, connected: bool) {
        // 클로저 밖에서 정한다 — `Sides`의 클로저가 `self`를 통째로 빌린다 (인벤토리 #94)
        let tree_tip = self.tree_toggle_tooltip();
        let current_view = self.view_mode();
        // 보기 팝업에서 고른 모드 — `Sides` 클로저가 끝난 뒤 적용한다(아래 토글 주석과 같은 이유)
        let mut picked_view = None;
        // 왼쪽에 트리 토글·보기 버튼·진행 상황, 오른쪽 끝에 항목 수를 둔다 (사용자 요청 7).
        // `Sides`는 오른쪽 것을 먼저 자리잡게 하므로, 오류 문구가 길어져도 항목 수가 밀리지 않는다
        egui::Sides::new().show(
            ui,
            |ui| {
                if ui
                    .selectable_label(self.tree_visible, TREE_TOGGLE_ICON)
                    .on_hover_text(tree_tip)
                    .clicked()
                {
                    // `Sides` 클로저 안이라 `&mut self` 메서드를 부를 수 없어 필드를 직접 뒤집는다.
                    // 토글 진입점이 이 버튼 하나뿐이라 규칙이 흩어질 여지도 없다
                    self.tree_visible = !self.tree_visible;
                }
                // 보기 모드 전환의 진입점 (FR-23) — 트리 토글 바로 오른쪽에 선다(2026-09-29 사용자 요청)
                let view_button = ui
                    .selectable_label(false, VIEW_MODE_ICON)
                    .on_hover_text(crate::i18n::menu_view());
                egui::Popup::menu(&view_button).show(|ui| {
                    theme::menu_style(ui);
                    crate::ui::menu::view_items(ui, current_view, &mut picked_view);
                });
                if self.load.is_loading() || self.zip_load.is_loading() {
                    ui.spinner();
                    ui.colored_label(theme::TEXT_MUTED, crate::i18n::tree_loading());
                }
                if self.search.is_running() {
                    ui.spinner();
                    ui.colored_label(theme::TEXT_MUTED, crate::i18n::search_running());
                } else if self.list.is_searching() && self.search.truncated() {
                    ui.colored_label(
                        theme::TEXT_MUTED,
                        crate::i18n::dynamic::search_truncated(workers::SEARCH_LIMIT),
                    );
                }
                if !self.status.is_empty() {
                    ui.colored_label(theme::TEXT_MUTED, &self.status);
                }
                // 비교 중이면 그 요약 — 같은 폴더면 칠할 것이 없어 켜졌는지 알 수 없다 (FR-79)
                if let Some((only, differs)) = self.list.compare_counts() {
                    ui.colored_label(
                        theme::TEXT_MUTED,
                        crate::i18n::dynamic::compare_summary(only, differs),
                    );
                }
            },
            |ui| {
                // 오른쪽 경계에 붙지 않게 띄운다 (2026-08-16 사용자 요청) —
                // 이 클로저는 오른쪽에서 왼쪽으로 쌓이므로 먼저 넣은 공백이 바깥 여백이 된다
                ui.add_space(COUNT_RIGHT_PAD);
                if !connected {
                    // 연결되지 않은 원격 패널은 항목 수를 모른다 — 0으로 보이면
                    // "빈 폴더"라는 없는 말을 하게 된다 (인벤토리 #95)
                    ui.colored_label(theme::TEXT_MUTED, remote_states::UNKNOWN_COUNT);
                } else if !self.load.is_loading() {
                    // 읽는 중에는 세지 않는다 — 이전 폴더의 수가 남아 새 폴더의 것처럼 보인다.
                    // 고른 것이 있으면 그 수와 파일 크기 합을 대신 보인다 (FR-72)
                    let text = match self.list.selection_summary() {
                        Some((count, bytes)) => crate::i18n::dynamic::selection_summary(
                            count,
                            &crate::panel::file_list::format_size(bytes),
                        ),
                        None => {
                            let (dirs, files) = self.list.counts();
                            crate::i18n::dynamic::item_counts(dirs, files)
                        }
                    };
                    ui.colored_label(theme::TEXT_MUTED, text);
                }
            },
        );
        if let Some(mode) = picked_view {
            self.set_view_mode(mode);
        }
    }

    /// 상태 줄 아래의 본문 — 트리 오른쪽 자리를 채운다.
    ///
    /// 원격 탭의 본문은 **연결 단계에 따라 통째로 달라진다**(README §4·§5) — 아직 연결하지
    /// 않았으면 안내 문구(또는 `다시 연결`), 연결 중이면 자리 표시 막대, 실패했으면 사유와 조치,
    /// 연결됐으면 로컬과 같은 파일 목록이다
    fn show_content(
        &mut self,
        ui: &mut egui::Ui,
        icons: &mut IconCache,
        textures: &mut IconTextures,
        remote: RemoteView<'_>,
        targets: TransferTargets,
    ) -> ContentOutcome {
        // 단계를 먼저 떼어 둔다 — 아래에서 목록(`&mut self.list`)을 그리는 동안 탭을 빌릴 수 없다
        let phase = match &self.tabs.active().source {
            TabSource::Remote { phase, .. } => Some(phase.clone()),
            TabSource::Local(_) | TabSource::Zip { .. } => None,
        };
        // 붙을 곳을 아는 탭인가 — 세션에서 되살아난 탭은 사이트를 알고 연결만 없다.
        // 사이트가 지워졌으면 알 수 없으므로 종전 안내를 그대로 보인다
        let site_known = matches!(
            &self.tabs.active().source,
            TabSource::Remote { site, .. } if remote.sites.get(*site).is_some()
        );
        match phase {
            Some(TabPhase::New) => {
                let action = if site_known {
                    remote_states::show_reconnect(ui).then_some(RemoteAction::Reconnect)
                } else {
                    remote_states::show_empty(ui);
                    None
                };
                (FileListAction::None, action, None, None)
            }
            Some(TabPhase::Connecting) => {
                // 취소는 자리 표시 막대 **위** 오른쪽에 둔다 (원본 `:223-228`의 상태 줄)
                let cancelled = ui
                    .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        remote_states::show_cancel(ui)
                    })
                    .inner;
                remote_states::show_skeleton(ui);
                (
                    FileListAction::None,
                    cancelled.then_some(RemoteAction::CancelConnect),
                    None,
                    None,
                )
            }
            Some(TabPhase::Error { message, kind }) => {
                let action =
                    remote_states::show_failed(ui, &message, kind).map(|chosen| match chosen {
                        FailedAction::Retry => RemoteAction::Retry,
                        FailedAction::OpenSettings => RemoteAction::OpenSettings,
                        FailedAction::ViewLog => RemoteAction::ViewLog,
                    });
                (FileListAction::None, action, None, None)
            }
            // 아직 아무것도 읽지 못한 채 읽는 중이면 목록 자리에 자리표시를 세운다 —
            // 빈칸을 보이면 "빈 폴더"라는 없는 말을 하게 되고, 시작 직후에는 그 빈칸이
            // 목록으로 바뀌는 것이 깜빡임으로 보인다(2026-08-14 사용자 보고)
            Some(TabPhase::Ok) | None if self.shows_loading_placeholder() => {
                remote_states::show_skeleton(ui);
                (FileListAction::None, None, None, None)
            }
            // 연결된 원격 탭은 로컬과 **같은 목록 부품**으로 그린다 (T8)
            Some(TabPhase::Ok) | None => {
                let (action, drop) = self.show_list(ui, icons, textures);
                // 메뉴는 목록을 그린 **뒤에** 띄운다 — 먼저 그리면 목록이 그 위를 덮는다
                let menu = self.show_remote_menu(ui, phase == Some(TabPhase::Ok), targets);
                (action, None, drop, menu)
            }
        }
    }

    /// 파일 목록 본문 — 로컬 탭과 연결된 원격 탭이 함께 쓴다.
    ///
    /// 목록 위에서 시작한 끌기와 이 목록에 놓인 드롭도 여기서 다룬다 (FR-38) —
    /// 두 쪽 다 "지금 이 탭이 어디를 보고 있는가"를 알아야 해서 목록 부품이 아니라 패널의 몫이다
    fn show_list(
        &mut self,
        ui: &mut egui::Ui,
        icons: &mut IconCache,
        textures: &mut IconTextures,
    ) -> (FileListAction, Option<DropOutcome>) {
        // 이번 프레임에 화면에 보인 파일들을 받는다. `request`는 아직 없으면 만들라고
        // 시키고, 이미 있으면 최근 사용으로 올린다 — 보이는 썸네일이 축출되지 않게 하는
        // 유일한 지점이다(그리기는 텍스처만 보고 픽셀 캐시를 건드리지 않는다)
        let mut visible = Vec::new();
        let list_rect = ui.available_rect_before_wrap();
        let mut sizes = DirSizes {
            known: self.sizes.known(),
            wanted: Vec::new(),
        };
        let interaction = self.list.show(
            ui,
            icons,
            textures,
            &self.thumb_textures,
            &mut visible,
            &mut sizes,
        );
        // 보이는 폴더 행 중 크기를 모르는 것만 요청한다 (FR-71)
        let wanted = sizes.wanted;
        self.sizes
            .request(wanted, &crate::ui::egui_view::repaint_of(ui.ctx()));
        // 도장이 바뀐 파일(같은 이름의 새 내용)은 `request`가 다시 만든다
        for (path, stamp) in visible {
            self.thumbs.request(&path, stamp);
        }
        if let Some(delay) = self.thumb_wakeup() {
            ui.ctx().request_repaint_after(delay);
        }
        // 다 읽었는데 아무것도 없으면 그 사실을 적는다 (2026-08-16 검토).
        // **목록을 대신 그리지 않고 그 위에 얹는다** — 목록 자리가 그대로 있어야
        // 빈 폴더에 파일을 끌어다 놓을 수 있다.
        // 세는 것은 `counts()`다 — `..` 줄은 항목이 아니라 거기에 들지 않는다
        if self.list.counts() == (0, 0) && !self.load.is_loading() {
            // 비어 있어서인지 읽지 못해서인지, 읽지 못했다면 왜인지를 갈라 적는다
            // (2026-08-16·2026-08-17 사용자 요청)
            let hint = self
                .blocked_hint()
                .unwrap_or_else(crate::i18n::list_empty_folder);
            ui.painter().text(
                egui::pos2(
                    list_rect.center().x,
                    list_rect.top() + empty_hint_top(self.list.view_mode()),
                ),
                egui::Align2::CENTER_TOP,
                hint,
                egui::FontId::proportional(EMPTY_HINT_FONT_PX),
                theme::TEXT_MUTED,
            );
        }

        // 끌기 시작 — 무엇을 싣는지는 지금 보고 있는 곳이 정한다
        let started = interaction.drag_started.map(|index| {
            let source = &self.tabs.active().source;
            let remote_dir = source.remote_path().cloned();
            let source_site = match source {
                TabSource::Remote { site, .. } => Some(*site),
                TabSource::Local(_) | TabSource::Zip { .. } => None,
            };
            (
                self.list.drag_items(index, remote_dir.as_ref()),
                source_site,
            )
        });
        // 커서를 따라오는 그림의 수명은 `drag_preview::next_item`이 쥔다 (FR-38 — plan D10).
        // **페이로드를 세우기 전에** 부르므로 시작 프레임의 `has_payload`는 거짓인데,
        // 그 함수가 시작 신호를 먼저 보므로 이번 프레임의 그림이 버려지지 않는다
        self.drag_preview = drag_preview::next_item(
            self.drag_preview.take(),
            started.as_ref().map(|(items, _)| items.as_slice()),
            egui::DragAndDrop::has_payload_of_type::<FileDrag>(ui.ctx()),
        );
        if let Some((items, source_site)) = started
            && !items.is_empty()
        {
            egui::DragAndDrop::set_payload(ui.ctx(), FileDrag { items, source_site });
        }
        if let Some(item) = &self.drag_preview {
            drag_preview::show(ui.ctx(), icons, textures, &self.thumb_textures, item);
        }

        // 드롭 — 이 목록 위에서 손을 놓았는가
        let drop = self.take_drop(ui, list_rect);
        (interaction.action, drop)
    }

    /// 원격 목록의 우클릭 메뉴를 그린다 (FR-39).
    ///
    /// 고른 것과 **그때의 대상 경로들**을 함께 올린다 — 대화가 뜨는 동안 선택이 바뀔 수 있어,
    /// 나중에 다시 읽으면 사용자가 고른 것과 다른 항목에 명령이 갈 수 있다
    fn show_remote_menu(
        &mut self,
        ui: &mut egui::Ui,
        connected: bool,
        targets: TransferTargets,
    ) -> Option<RemoteMenuPick> {
        let at = self.remote_menu_at?;
        if !self.is_remote() {
            // 원격 탭이 아니면 열 메뉴가 없다 — 요청도 함께 지운다
            self.remote_menu_at = None;
            return None;
        }
        // 단축키 라우팅(`ui::app::remote::route_to_remote`)과 **같은 함수**로 대상을 고른다 —
        // 두 길이 각자 고르면 메뉴와 단축키가 다른 항목에 명령을 걸 수 있다(품질 리뷰 S1)
        let picked = self.selected_remote();
        let mut chosen = None;
        // 창 가장자리에서 눌러도 메뉴가 밖으로 넘어가지 않게 안으로 당긴다 — 셸 메뉴는
        // OS가 해 주는 일이라(D21) 우리가 그리는 이쪽에서는 직접 해야 한다 (quality 리뷰 m1)
        let viewport = ui.ctx().input(|input| input.viewport_rect());
        let at = clamp_menu_pos(
            viewport,
            crate::ui::egui_view::pos2(at),
            remote_menu::menu_size(ui.style()),
        );
        let response = egui::Area::new(ui.id().with("원격 메뉴"))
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
                        chosen =
                            remote_menu::show_remote_menu(ui, picked.len(), connected, targets);
                    });
            })
            .response;
        // 바깥을 누르거나 Esc면 닫는다 — 메뉴가 화면에 눌어붙지 않게 한다
        let outside = ui.input(|input| {
            input.pointer.any_click()
                && input
                    .pointer
                    .interact_pos()
                    .is_none_or(|pos| !response.rect.contains(pos))
        });
        let escape = ui.input(|input| input.key_pressed(egui::Key::Escape));
        if chosen.is_some() || outside || escape {
            self.remote_menu_at = None;
        }
        chosen.map(|action| (action, picked))
    }

    fn take_drop(&mut self, ui: &egui::Ui, list_rect: egui::Rect) -> Option<DropOutcome> {
        let released = ui.input(|input| input.pointer.any_released());
        if !released {
            return None;
        }
        let pointer = ui.input(|input| input.pointer.interact_pos())?;
        if !list_rect.contains(pointer) {
            return None;
        }
        // 받지 않는 자리(zip 탭)면 페이로드를 가져가지 않는다 — 놓은 것은 아무 데도 가지 않는다
        let target = self.drop_target()?;
        let drag = egui::DragAndDrop::take_payload::<FileDrag>(ui.ctx())?;
        Some(DropOutcome {
            items: drag.items.clone(),
            source_site: drag.source_site,
            target,
        })
    }
}
