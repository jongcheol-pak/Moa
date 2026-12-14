use super::*;
use eframe::egui;

impl ExplorerApp {
    /// 원격 대화들을 그리고 확인된 명령을 연결에 보낸다 (FR-39).
    ///
    /// **확인이든 취소든 대화는 그 자리에서 닫힌다** — 취소를 "아직 안 골랐다"와 같이 다루면
    /// 다음 프레임에 같은 대화가 다시 떠 빠져나올 수 없다 (spec 리뷰 M1)
    pub(crate) fn show_remote_dialogs(&mut self, ctx: &egui::Context) {
        let Some(dialog) = self.remote_ops.dialog else {
            return;
        };
        let Some(conn) = self.remote_ops.conn else {
            self.remote_ops.dialog = None;
            return;
        };
        match dialog {
            RemoteDialog::Rename | RemoteDialog::NewFolder => {
                let rename = dialog == RemoteDialog::Rename;
                let title = if rename {
                    crate::i18n::rename()
                } else {
                    crate::i18n::menu_new_folder()
                };
                let outcome = remote_menu::show_name_dialog(
                    ctx,
                    title,
                    &mut self.remote_ops.name,
                    &mut self.remote_ops.error,
                );
                let Some(name) = settle_dialog(outcome, &mut self.remote_ops.dialog) else {
                    return;
                };
                let command = if rename {
                    self.remote_ops.targets.first().and_then(|item| {
                        Some(ConnCommand::Rename {
                            from: item.path.clone(),
                            to: item.path.parent()?.join(&name),
                        })
                    })
                } else {
                    self.remote_dir(conn)
                        .map(|dir| ConnCommand::Mkdir(dir.join(&name)))
                };
                if let Some(command) = command {
                    self.manager.send(conn, command);
                }
            }
            RemoteDialog::Chmod => {
                let outcome = remote_menu::show_chmod_dialog(
                    ctx,
                    &mut self.remote_ops.permissions,
                    &mut self.remote_ops.octal,
                );
                let Some(mode) = settle_dialog(outcome, &mut self.remote_ops.dialog) else {
                    return;
                };
                for item in std::mem::take(&mut self.remote_ops.targets) {
                    self.manager.send(
                        conn,
                        ConnCommand::Chmod {
                            path: item.path,
                            mode,
                        },
                    );
                }
            }
            RemoteDialog::Delete => {
                let outcome = remote_menu::show_delete_confirm(ctx, &self.remote_ops.targets);
                let Some(()) = settle_dialog(outcome, &mut self.remote_ops.dialog) else {
                    return;
                };
                for item in std::mem::take(&mut self.remote_ops.targets) {
                    // 파일이냐 폴더냐는 목록이 알려 준 그대로 쓴다 — 폴더에 파일 삭제 명령을
                    // 보내면 서버가 거절할 뿐이고, 그 사유가 로그와 상태 줄에 남는다 (D22)
                    self.manager
                        .send(conn, delete_command(item.path, item.is_dir));
                }
            }
        }
    }

    /// 사이드바 목록에서 지운 사이트의 **실행 중 상태를 통째로 걷어낸다** (FR-29).
    ///
    /// 사이트 기록은 남기고(사이트 관리자에 그대로 있다) 연결·원격 탭·전송만 거둔다.
    /// 그러지 않으면 지웠는데도 전송 큐 화면의 연결별 탭에 그 서버가 계속 선다 —
    /// 그 탭은 **큐에 항목이 있거나 연결이 열려 있으면** 서기 때문이다(`ui::queue_panel`).
    ///
    /// **순서가 이 함수의 핵심이다** (plan D2):
    /// 1. 확인 대기를 먼저 버린다 — 연결을 닫으면 그것이 「겹침 없음」으로 큐에 들어간다
    /// 2. 원격 탭을 닫는다 — 패널이 비면 닫고, 마지막 패널이면 로컬 탭으로 되돌린다(FR-2)
    /// 3. **연결이 살아 있는 동안** 전송을 취소하고 큐를 비운다 — `TransferRunner::cancel`은
    ///    워커에 명령을 보내야 받다 만 `.part`를 정리 대상으로 잡는다
    /// 4. 연결을 접고 곧바로 `forget_connection` — 워커가 사라지면 완료 통지가 오지 않아
    ///    그 `.part`가 영영 남는다
    pub(crate) fn detach_site(
        &mut self,
        site: SiteId,
        area: LayoutRect,
        ctx: &egui::Context,
        now: f64,
    ) {
        let name = self.sites.get(site).map(|record| record.name.clone());
        self.sites.hide(site);

        // 1. 이 사이트로 물어 둔 확인은 답을 받을 곳이 없다
        self.drop_site_conflicts(site);

        // 2. 그 사이트를 가리키는 원격 탭을 모든 워크스페이스에서 닫는다
        for view in self.views.values_mut() {
            let mut emptied: Vec<PanelId> = Vec::new();
            for (id, panel) in view.panels.iter_mut() {
                // 그 사이트 탭만 남아 마지막 하나를 닫지 못한 패널이다
                if panel.close_site_tabs(site, &crate::ui::egui_view::repaint_of(ctx)) {
                    emptied.push(*id);
                }
            }
            for panel in emptied {
                view.close_panel(panel, area);
                // 마지막 패널은 닫히지 않는다 (FR-2) — 그때는 로컬 시작 폴더 탭을 세우고
                // 남은 원격 탭을 마저 닫는다(세션 복원이 사이트 잃은 탭을 되돌리는 것과 같다)
                if let Some(state) = view.panels.get_mut(&panel) {
                    state.new_tab(&crate::ui::egui_view::repaint_of(ctx));
                    state.close_site_tabs(site, &crate::ui::egui_view::repaint_of(ctx));
                }
            }
        }

        // 2-1. 아직 한 번도 열지 않은 워크스페이스는 뷰가 없다 (D1 지연 생성) — 저장된
        //      상태에서 직접 걷어낸다. 그러지 않으면 그 탭이 그대로 다시 저장돼
        //      (`collect_session`) 다음에 그 워크스페이스를 열 때 지운 사이트가 되살아난다.
        //      **빼지 않고 로컬 시작 폴더로 바꾼다** — 탭 목록이 비면 그 패널을 되살릴 수
        //      없고(`PanelState::from_tabs`가 `None`), 활성 탭 번호도 어긋난다
        for state in self.restored.values_mut() {
            crate::ui::session::detach_site_from_state(state, site, &crate::ui::app::start_dir());
        }

        // 3. 연결이 살아 있는 동안 전송을 그만두고 큐에서 뺀다
        let ids: Vec<TransferId> = self
            .queue
            .site_items(site)
            .iter()
            .map(|item| item.id)
            .collect();
        for id in &ids {
            self.runner.cancel(&self.manager, *id);
        }
        self.queue.remove(&ids);

        // 4. 연결을 접는다. 접힌 뒤에는 워커의 통지가 오지 않으므로 실행기가 붙들고 있던
        //    자리(취소 뒤 정리를 기다리던 `.part`)를 그 자리에서 거둔다
        for conn in self.site_connections(site) {
            self.release_conn(conn);
            self.runner.forget_connection(conn);
        }

        // 5. 늦게 도착할 워커 결과를 버릴 표시를 세우고, 도크가 그 사이트를 고른 채면 `전체`로
        self.detached_sites.insert(site);
        if self.dock.site == Some(site) {
            self.dock.site = None;
        }
        self.persist_session();
        if let Some(name) = name {
            self.toast
                .show(crate::i18n::dynamic::site_removed(&name), now);
        }
    }
}
