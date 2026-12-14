use super::*;
use eframe::egui;
/// 선택된 행의 이름 강조 (`:689-690`)
pub(super) const SELECTED_BG: egui::Color32 = egui::Color32::from_rgb(0x2A, 0x5F, 0xA8);
pub(super) const SELECTED_FG: egui::Color32 = egui::Color32::WHITE;
/// 비활성 탭 배경 (`:845`)
pub(super) const TAB_INACTIVE_BG: egui::Color32 = egui::Color32::from_rgb(0x19, 0x19, 0x19);

/// 목록을 끌어 차례를 바꾸는 중인 상태 (FR-27).
///
/// 워크스페이스 카드(`ui::sidebar`)·즐겨찾기(`ui::tree`)와 같은 벌이다 — 임계를 넘어야
/// 재정렬로 보고, 그 전에는 클릭이라 선택이 그대로 일어난다
#[derive(Debug)]
pub(super) struct SiteDrag {
    /// 끌기 시작한 줄의 자리 — `store.sites()`의 인덱스와 같다
    pub(super) from: usize,
    pub(super) start: egui::Pos2,
    /// 임계를 넘어 실제 재정렬로 전환됐는가
    pub(super) active: bool,
}

impl SiteManager {
    /// 대화를 그린다. 닫혀 있으면 아무것도 그리지 않는다.
    ///
    /// `connected`는 목록 행의 상태 점에 쓴다 — 연결 계층을 통째로 넘기지 않는 것은
    /// 사이드바와 같은 이유다(알아야 하는 것은 "연결이 있는가" 하나뿐이다)
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        store: &mut SiteStore,
        connected: &[SiteId],
    ) -> SiteManagerOutcome {
        if !self.open {
            return SiteManagerOutcome::None;
        }
        let mut outcome = SiteManagerOutcome::None;
        let mut body = BodyOutcome::default();
        // 왼쪽부터 연결·확인·취소 — PRD FR-27이 정한 순서다
        let buttons = [
            dialog::ButtonSpec::strong(crate::i18n::site_connect()),
            dialog::ButtonSpec::plain(crate::i18n::site_ok()),
            dialog::ButtonSpec::plain(crate::i18n::cancel()),
        ];
        let shell = dialog::show_fixed(
            ctx,
            egui::Id::new("사이트 관리자"),
            egui::vec2(DIALOG_WIDTH, DIALOG_HEIGHT),
            &buttons,
            |ui, rect| {
                // `rect`는 바닥 버튼 줄을 뺀 나머지다 — 그 아래쪽 한 줄을 오류 문구가 쓴다
                let header =
                    egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), HEADER_HEIGHT));
                let error_row = egui::Rect::from_min_max(
                    egui::pos2(rect.left(), rect.bottom() - ERROR_ROW_HEIGHT),
                    rect.max,
                );
                let body_rect = egui::Rect::from_min_max(
                    egui::pos2(rect.left(), header.bottom()),
                    egui::pos2(rect.right(), error_row.top()),
                );
                if self.show_header(ui, header) {
                    outcome = SiteManagerOutcome::Close;
                }
                body = self.show_body(ui, body_rect, store, connected);
                self.show_error_row(ui, error_row);
            },
        );
        // 위에 다른 대화가 떠 있는 동안에는 이 대화의 조작을 받지 않는다 — 그것이 답을 기다린다.
        // egui가 아래 모달의 입력을 막아 주지만 그 판정은 **다음 프레임**부터라, 묻기
        // 시작한 그 프레임에 이 대화의 버튼이 함께 눌리는 것을 여기서 막는다.
        // 내보내기·가져오기도 같다 (FR-59) — 파일 대화를 기다리는 동안도 포함한다
        let asking = self.pending_delete.is_some() || self.exchange != Exchange::Idle;
        if let Some(index) = shell.clicked.filter(|_| !asking) {
            let connect = index == CONNECT_BUTTON;
            outcome = match index {
                // **`확인(O)`은 등록할 것이 없으면 그냥 닫는다** — 목록 조작(이름 바꾸기·
                // 삭제·복제·차례)은 이미 `SiteStore`에 반영돼 있어, 이 버튼이 더 하는 일은
                // 오른쪽 초안을 반영하는 것뿐이다. 그 초안이 없는데 오류를 내면 사용자는
                // 지운 직후에 대화를 닫지 못한다
                CONFIRM_BUTTON if self.nothing_to_register(store) => SiteManagerOutcome::Close,
                // **`연결(C)`은 닫지 않고 알린다** — 연결은 대상을 요구하는 적극적 조작이라
                // 조용히 닫으면 사용자는 연결이 왜 안 됐는지 알 수 없다. 다만 까닭을 정확히
                // 적는다: 아래 `commit`으로 보내면 「호스트 주소를 입력해야 등록할 수
                // 있습니다」가 뜨는데, 이 상태의 진짜 원인은 **고를 사이트가 없는 것**이다
                CONNECT_BUTTON if self.nothing_to_register(store) => {
                    self.error = Some(crate::i18n::site_error_no_selection().to_owned());
                    SiteManagerOutcome::None
                }
                // 연결·확인은 등록을 거쳐야 한다 — 값이 모자라면 `commit`이 오류를 남기고
                // `None`을 주며, 그때는 대화를 그대로 둔다
                CONNECT_BUTTON | CONFIRM_BUTTON => match self.commit(store) {
                    Some(id) if connect => SiteManagerOutcome::RegisterAndConnect(id),
                    Some(id) => SiteManagerOutcome::Register(id),
                    None => SiteManagerOutcome::None,
                },
                _ => SiteManagerOutcome::Close,
            };
        }
        // 그리는 동안에는 목록을 빌려 읽고 있었다 — 변경은 여기서 적용한다
        if body.rename_done {
            self.finish_rename(store);
        }
        if let Some(id) = body.picked {
            self.select(store, id);
        }
        if let Some(action) = body.action {
            self.apply_list_action(action, store);
        }
        if let Some(action) = body.exchange {
            self.apply_exchange_action(action);
        }
        // 삭제 확인은 **관리자 위에** 뜬다 — 뒤의 대화는 그대로 두고 답만 기다린다
        self.show_delete_confirm(ctx, store);
        // 내보내기·가져오기 대화도 같은 자리다 (FR-59)
        self.show_exchange(ctx, store);
        if shell.should_close && !asking {
            outcome = SiteManagerOutcome::Close;
        }
        if !matches!(outcome, SiteManagerOutcome::None) {
            self.close(store);
        }
        outcome
    }

    /// 사이트 삭제 확인 (2026-08-16 검토) — 워크스페이스 삭제 대화와 같은 구성이다.
    ///
    /// 배경 클릭·`Esc`는 취소로 본다: 지우는 쪽이 기본값이 되면 실수로 지우게 된다
    pub(super) fn show_delete_confirm(&mut self, ctx: &egui::Context, store: &mut SiteStore) {
        let Some(id) = self.pending_delete else {
            return;
        };
        let Some(name) = store.get(id).map(|record| record.name.clone()) else {
            // 묻는 사이에 대상이 사라졌다 — 물을 것이 없다
            self.pending_delete = None;
            return;
        };
        let buttons = [
            dialog::ButtonSpec::strong(crate::i18n::delete()),
            dialog::ButtonSpec::plain(crate::i18n::cancel()),
        ];
        let shell = dialog::show(
            ctx,
            egui::Id::new("사이트 삭제 확인"),
            DELETE_CONFIRM_WIDTH,
            &buttons,
            |ui| {
                ui.heading(crate::i18n::site_delete_title());
                ui.add_space(8.0);
                ui.label(crate::i18n::dynamic::site_delete_confirm(&name));
                ui.label(crate::i18n::site_delete_detail());
            },
        );
        match shell.clicked {
            Some(0) => self.confirm_delete(id, store),
            Some(_) => self.pending_delete = None,
            None => {
                if shell.should_close {
                    self.pending_delete = None;
                }
            }
        }
    }

    /// 헤더 — 제목과 닫기 버튼. 닫기를 눌렀으면 `true` (`:386-388`)
    pub(super) fn show_header(&mut self, ui: &mut egui::Ui, rect: egui::Rect) -> bool {
        ui.painter().text(
            egui::pos2(rect.left() + HEADER_PAD_LEFT, rect.center().y),
            egui::Align2::LEFT_CENTER,
            crate::i18n::site_title(),
            egui::FontId::proportional(TITLE_FONT_PX),
            theme::TEXT,
        );
        let close = egui::Rect::from_min_size(
            egui::pos2(
                rect.right() - HEADER_PAD_RIGHT - CLOSE_WIDTH,
                rect.center().y - CLOSE_HEIGHT / 2.0,
            ),
            egui::vec2(CLOSE_WIDTH, CLOSE_HEIGHT),
        );
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(close));
        widgets::icon_button_styled(
            &mut child,
            // 아이콘 글꼴에서 가져온다 — `✕`(U+2715)는 이 앱의 글꼴에 없어 두부가 된다
            egui_phosphor::regular::X,
            close.size(),
            theme::CLOSE_HOT,
            theme::HEADER_TEXT,
            CLOSE_FONT_PX,
        )
        .clicked()
    }

    /// 본문 — 좌측 목록과 우측 탭·폼 (`:391-492`)
    pub(super) fn show_body(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        store: &SiteStore,
        connected: &[SiteId],
    ) -> BodyOutcome {
        let content = egui::Rect::from_min_max(
            egui::pos2(rect.left() + BODY_PAD_X, rect.top() + BODY_PAD_TOP),
            egui::pos2(rect.right() - BODY_PAD_X, rect.bottom()),
        );
        let left = egui::Rect::from_min_size(content.min, egui::vec2(LEFT_WIDTH, content.height()));
        let right = egui::Rect::from_min_max(
            egui::pos2(left.right() + BODY_GAP, content.top()),
            content.max,
        );
        let list = self.show_list(ui, left, store, connected);
        // **두 줄을 모두 그린 뒤에 고른다** — 즉시 모드라 그리기를 건너뛰면 그 줄이
        // 화면에서 사라진다. `ListAction`의 생산자가 둘이 되므로 뒤에 그린 아랫줄이
        // 이긴다: 포인터가 하나라 한 프레임에 두 칸이 함께 눌릴 일은 없고, 그래도
        // 겹치면 사용자가 마지막으로 누른 것을 택한다
        let top_action = self.show_list_buttons(ui, left);
        let bottom = self.show_bottom_buttons(ui, left, store);
        // 끌어 놓기가 가장 먼저 그려졌으므로 버튼 줄이 그것을 덮는다
        let action = bottom.list.or(top_action).or(list.action);
        let exchange = bottom.exchange.or(list.exchange);
        self.show_tabs(ui, right);
        // 이미 연결된 사이트의 전송 모드를 바꿨으면 그 사실을 알린다 (plan Edge Case)
        let transfer_hint = self.selected.is_some_and(|id| {
            connected.contains(&id)
                && store
                    .get(id)
                    .is_some_and(|record| record.transfer_mode != self.draft.transfer_mode)
        });
        self.show_tab_body(ui, right, transfer_hint);
        BodyOutcome {
            picked: list.picked,
            action,
            exchange,
            rename_done: list.rename_done,
        }
    }

    /// 사이트 목록을 두르는 웰 — 라벨 아래부터 윗줄 버튼 바로 위까지.
    ///
    /// **버튼 두 줄이 이 사각형과 좌우를 맞춘다**(`button_grid`) — 그리기와 따로 값으로
    /// 낼 수 있어야 시험이 화면 없이 그 정합을 잰다
    pub(super) fn well_rect(&self, column: egui::Rect) -> egui::Rect {
        egui::Rect::from_min_max(
            egui::pos2(column.left(), column.top() + LIST_LABEL_HEIGHT + LEFT_GAP),
            egui::pos2(
                column.right(),
                self.buttons_top(column) - GRID_PAD_TOP - LEFT_GAP,
            ),
        )
    }

    /// 좌측 목록 — 라벨 + 웰. 이 영역이 낸 조작을 한 벌로 돌려준다 (`:393-406`)
    pub(super) fn show_list(
        &mut self,
        ui: &mut egui::Ui,
        column: egui::Rect,
        store: &SiteStore,
        connected: &[SiteId],
    ) -> ListOutcome {
        ui.painter().text(
            egui::pos2(column.left(), column.top() + LIST_LABEL_HEIGHT / 2.0),
            egui::Align2::LEFT_CENTER,
            crate::i18n::site_list_label(),
            egui::FontId::proportional(widgets::FORM_FONT_PX),
            theme::HEADER_TEXT,
        );
        let well = self.well_rect(column);
        ui.painter().rect(
            well,
            0.0,
            theme::WELL_BG,
            egui::Stroke::new(1.0, theme::PANE_BORDER),
            egui::StrokeKind::Inside,
        );

        let rows = egui::Rect::from_min_max(
            egui::pos2(well.left() + LIST_PAD_X, well.top() + LIST_PAD_Y),
            egui::pos2(well.right() - LIST_PAD_X, well.bottom() - LIST_PAD_Y),
        );
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rows)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        child.spacing_mut().item_spacing.y = 0.0;
        let mut picked = None;
        let mut rename_done = false;
        // 줄에서 나온 조작 — 더블클릭 이름 바꾸기가 첫 생산자다
        let mut row_action = None;
        // **레코드마다 반드시 한 칸을 넣는다** — 이름 바꾸는 중인 줄도 자리를 차지하므로,
        // 한 칸이라도 건너뛰면 그 아래가 전부 밀려 엉뚱한 자리로 옮겨진다
        let mut row_rects = Vec::with_capacity(store.sites().len());
        // 편집기를 그리기 전에 빼 둔다 — 루프 안에서는 `renaming`을 빌리고 있어 함께 못 읽는다
        let focus = std::mem::take(&mut self.rename_focus);
        // **빈 자리 메뉴의 바탕을 줄보다 **먼저** 등록한다** (FR-27) — egui는 같은 레이어에서
        // **나중에 등록한 위젯을 위로** 본다(`hit_test.rs`의 *"In case of a tie, take the last
        // one = the one on top"*). 그래서 줄이 있는 자리는 줄이 잡고, 줄이 없는 빈 자리에서만
        // 이 바탕이 잡힌다. `ScrollArea`가 콘텐츠에 거는 배경 응답은 `Sense::DRAG`뿐이라
        // 2차 버튼을 가로채지 않는다
        let backdrop = child.interact(
            rows,
            child.id().with("사이트 목록 빈 자리"),
            egui::Sense::click(),
        );
        // **웰을 넘치면 스크롤한다** — 종전에는 `set_clip_rect`로 자르기만 해 넘친 사이트가
        // 아예 닿을 수 없었다(고를 수도, 끌어 옮길 수도 없었다). 사이드바와 같은 부품이다.
        //
        // `show`는 **모든 줄을 레이아웃한 뒤 잘라 보이므로** 화면 밖 줄의 사각형도 그대로
        // 잡힌다 — 위 「레코드마다 한 칸」이 스크롤 뒤에도 성립하는 근거다(줄만 그리는
        // `show_rows`를 쓰면 그 전제가 깨진다)
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(&mut child, |ui| {
                for (index, record) in store.sites().iter().enumerate() {
                    let selected = self.selected == Some(record.id);
                    let dot = if connected.contains(&record.id) {
                        theme::OK_DOT
                    } else {
                        theme::TEXT_DIM
                    };
                    // 이름 바꾸는 중인 줄만 편집기로 바뀐다 — 그 줄은 끌 수 없다(글자를 고르는 중이다)
                    if selected && let Some(name) = &mut self.renaming {
                        let (rect, done) = show_rename_row(ui, name, dot, focus);
                        row_rects.push(rect);
                        rename_done = done;
                        continue;
                    }
                    let response = show_site_row(ui, &record.name, dot, selected);
                    row_rects.push(response.rect);
                    if response.clicked() {
                        picked = Some(record.id);
                    }
                    // **더블클릭으로 이름을 바꾼다** (FR-27) — 첫 클릭이 위에서 이미 `picked`를
                    // 세웠고, `show`가 `picked`(→`select`)를 `action`보다 먼저 적용하므로
                    // 방금 고른 그 줄의 이름이 편집기로 열린다
                    // 트리플클릭도 함께 받는다 — 앞선 클릭에서 0.6초 안에 든 더블클릭을
                    // egui가 트리플로 세어 `double_clicked()`가 서지 않는다
                    // (`ui::list_grid`의 같은 자리 주석)
                    if response.double_clicked() || response.triple_clicked() {
                        row_action = Some(ListAction::StartRename);
                    }
                    // **우클릭한 줄을 함께 고른다** — 메뉴의 셋은 `apply_list_action`이
                    // `self.selected`로 처리하는데, `show`가 `picked`를 `action`보다 먼저
                    // 적용하므로 고르지 않았던 줄을 우클릭해도 그 줄이 대상이 된다
                    if response.secondary_clicked() {
                        picked = Some(record.id);
                        // **끌던 중 우클릭이면 끌기를 접는다** — egui는 버튼을 새로 누를 때
                        // 「클릭이라기엔 너무 움직였다」 표시를 지우므로, 끄는 중에 2차 버튼을
                        // 눌렀다 떼면 포인터 아래 줄에 클릭이 서서 메뉴가 뜬다. 끌기를 그대로
                        // 두면 그 뒤 1차 버튼을 뗄 때 사용자가 확인한 적 없는 재정렬까지
                        // 함께 들어간다
                        self.drag = None;
                    }
                    if let Some(action) = show_row_menu(&response) {
                        row_action = Some(action);
                    }
                    // 끌기 시작 — 임계를 넘기 전에는 아직 클릭일 수 있다
                    if response.drag_started()
                        && let Some(at) = response.interact_pointer_pos()
                    {
                        self.drag = Some(SiteDrag {
                            from: index,
                            start: at,
                            active: false,
                        });
                    }
                    if response.dragged()
                        && let (Some(drag), Some(at)) =
                            (self.drag.as_mut(), response.interact_pointer_pos())
                        && (at - drag.start).length() >= widgets::DRAG_THRESHOLD
                    {
                        drag.active = true;
                    }
                }
            });
        // **삽입선은 웰 안쪽(`rows`)에 긋는다** — 스크롤 영역의 콘텐츠 사각형은 줄 수만큼
        // 길어져 있어 그것을 폭으로 쓰면 선이 웰 밖으로 뻗는다
        // 빈 자리 우클릭도 같다 — 끌던 줄을 마지막 줄 아래 빈 곳으로 가져가 우클릭하면
        // 그 클릭은 이 바탕이 잡는다. 접는 것은 `finish_site_drag`보다 **먼저** 해야 한다
        // (그 함수가 이 프레임의 재정렬을 확정한다)
        if backdrop.secondary_clicked() {
            self.drag = None;
        }
        let dragged = self.finish_site_drag(&child, rows, &row_rects);
        let well_menu = show_well_menu(&backdrop, store).unwrap_or_default();
        ListOutcome {
            picked,
            rename_done,
            // 빈 자리 메뉴가 줄 메뉴를 이기고, 줄에서 나온 조작이 끌어 놓기를 이긴다 —
            // 포인터가 하나라 셋이 한 프레임에 함께 날 일은 없고(더블클릭은 임계를 못 넘어
            // 재정렬이 서지 않는다), 겹치면 위에 뜬 팝업에서 고른 것을 택한다
            action: well_menu.list.or(row_action).or(dragged),
            exchange: well_menu.exchange,
        }
    }

    /// 끌던 줄을 놓은 자리를 계산해 조작을 올린다. 끄는 중이면 놓일 자리에 선을 긋는다.
    ///
    /// 워크스페이스·즐겨찾기와 같은 얼개다 — 임계를 못 넘은 제스처는 클릭으로 이미
    /// 처리됐으므로 버튼을 떼는 순간 상태만 비운다. **다만 「떼었는가」의 판정 하나가
    /// 갈렸다** — 이 화면만 1차 버튼을 보고 그쪽 둘은 아직 모든 버튼을 본다(아래 가드 주석).
    ///
    /// `bounds`는 **줄들이 보이는 자리**(웰 안쪽 패딩까지 들어간 사각형)다 — 삽입선의 폭과
    /// 잘림 판정에 쓴다. 스크롤 영역의 콘텐츠 사각형은 줄 수만큼 길어져 있어 그것을 쓰면
    /// 선이 웰 밖으로 뻗는다
    pub(super) fn finish_site_drag(
        &mut self,
        ui: &egui::Ui,
        bounds: egui::Rect,
        row_rects: &[egui::Rect],
    ) -> Option<ListAction> {
        let drag = self.drag.as_ref()?;
        if !drag.active {
            // **1차 버튼만 본다** — `any_down()`은 `down` 배열을 통째로 훑어 **모든 버튼**을
            // 보므로, 끌던 중 우클릭하면 왼쪽을 떼어도 이 가드가 서지 않아 미완 끌기가
            // 남는다. 이 파일에 줄 우클릭 메뉴가 생기면서 그 조합이 실제로 닿게 됐다
            if ui.input(|i| !i.pointer.button_down(egui::PointerButton::Primary)) {
                self.drag = None;
            }
            return None;
        }
        let from = drag.from;
        // **위치를 못 얻으면 끌기를 접는다** — `?`로 빠져나가면 놓기 판정도 건너뛰어,
        // 그 프레임에 버튼을 뗐어도 `active`가 남아 선이 그대로 보인다 (`ui::tree`도 같다)
        let Some(at) = ui.input(|i| i.pointer.interact_pos()) else {
            self.drag = None;
            return None;
        };
        let insert_at = insert_index_at(at.y, row_rects);
        if let Some(y) = insert_line_y(insert_at, row_rects) {
            let line = egui::Rect::from_min_size(
                egui::pos2(bounds.left(), y - widgets::INSERT_LINE_HEIGHT / 2.0),
                egui::vec2(bounds.width(), widgets::INSERT_LINE_HEIGHT),
            );
            // 스크롤로 밀려 보이는 자리 밖에 놓일 곳이 잡히면 그 선은 그리지 않는다
            if bounds.intersects(line) {
                ui.painter().rect_filled(line, 0.0, theme::ACCENT);
            }
        }
        // 위 가드와 같은 이유로 1차 버튼만 본다 — 우클릭을 누른 채 놓으면 재정렬이
        // 커밋되지 않고 삽입선만 남았다
        if ui.input(|i| !i.pointer.button_down(egui::PointerButton::Primary)) {
            self.drag = None;
            return widgets::reorder_target(from, insert_at)
                .map(|to| ListAction::Reorder(from, to));
        }
        None
    }

    /// **윗줄** 버튼이 시작하는 y — 목록 웰의 아래끝을 정하는 데도 쓴다.
    ///
    /// 줄이 둘이 되면서 목록 웰이 한 줄 높이(28px)와 줄 간격(8px)만큼 짧아졌다 (plan D10)
    pub(super) fn buttons_top(&self, column: egui::Rect) -> f32 {
        column.bottom()
            - GRID_PAD_BOTTOM
            - GRID_BUTTON_HEIGHT * GRID_ROWS
            - GRID_GAP * (GRID_ROWS - 1.0)
    }

    /// 버튼 한 줄이 앉을 자리 — 좌우 끝은 **목록 웰과 같다**(`show_list`의 `well`).
    ///
    /// 원본의 좌우 여백 30px을 걷어낸 것이 요구 ④다(`GRID_GAP` 주석) — 이 함수 하나가
    /// 두 줄의 좌우를 정하므로 둘이 어긋날 길이 없다
    pub(super) fn button_grid(&self, column: egui::Rect, top: f32) -> egui::Rect {
        egui::Rect::from_min_max(
            egui::pos2(column.left(), top),
            egui::pos2(column.right(), top + GRID_BUTTON_HEIGHT),
        )
    }

    /// 한 줄에 세 칸을 균등하게 나눈 폭
    pub(super) fn button_width(grid: egui::Rect) -> f32 {
        (grid.width() - GRID_GAP * 2.0) / 3.0
    }

    /// 좌측 버튼 **윗줄** — `이름 바꾸기(R)`·`삭제(D)`·`복제(I)` (`:407-409`, 인벤토리 #63~65)
    pub(super) fn show_list_buttons(
        &mut self,
        ui: &mut egui::Ui,
        column: egui::Rect,
    ) -> Option<ListAction> {
        let grid = self.button_grid(column, self.buttons_top(column));
        let width = Self::button_width(grid);
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(grid)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        child.spacing_mut().item_spacing.x = GRID_GAP;
        // 고른 사이트가 없으면 셋 다 할 일이 없다 (인벤토리 #63~65 "사이트 선택 시")
        let enabled = self.selected.is_some();
        let mut action = None;
        for (label, candidate) in [
            (crate::i18n::site_rename(), ListAction::StartRename),
            (crate::i18n::site_delete(), ListAction::Delete),
            (crate::i18n::site_duplicate(), ListAction::Duplicate),
        ] {
            if button_cell(&mut child, label, enabled, width) {
                action = Some(candidate);
            }
        }
        action
    }

    /// 아랫줄 버튼이 시작하는 y
    pub(super) fn bottom_buttons_top(&self, column: egui::Rect) -> f32 {
        column.bottom() - GRID_PAD_BOTTOM - GRID_BUTTON_HEIGHT
    }

    /// 좌측 버튼 **아랫줄** — `새 사이트`(FR-27)·`내보내기`·`가져오기`(FR-59).
    ///
    /// 이 줄이 종전에는 `exchange` 자식 모듈에 있었다 — `새 사이트`가 들어오면서 더는
    /// 파일을 주고받는 줄이 아니라 여기로 옮겨 왔다. 활성 조건이 칸마다 다르다:
    /// `새 사이트`는 늘 누를 수 있고, **`내보내기`는 등록된 사이트가 없으면 비활성**이며
    /// (내보낼 것이 없다), `가져오기`는 목록이 비어 있어도 할 일이 있어 늘 활성이다
    pub(super) fn show_bottom_buttons(
        &mut self,
        ui: &mut egui::Ui,
        column: egui::Rect,
        store: &SiteStore,
    ) -> BottomOutcome {
        let grid = self.button_grid(column, self.bottom_buttons_top(column));
        let width = Self::button_width(grid);
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(grid)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        child.spacing_mut().item_spacing.x = GRID_GAP;

        let mut outcome = BottomOutcome::default();
        if button_cell(&mut child, crate::i18n::site_new(), true, width) {
            outcome.list = Some(ListAction::New);
        }
        for (label, candidate, enabled) in [
            (
                crate::i18n::site_export(),
                ExchangeAction::Export,
                !store.is_empty(),
            ),
            (crate::i18n::site_import(), ExchangeAction::Import, true),
        ] {
            if button_cell(&mut child, label, enabled, width) {
                outcome.exchange = Some(candidate);
            }
        }
        outcome
    }

    /// 우측 탭 줄 (`:415-417`, 인벤토리 #66~68)
    pub(super) fn show_tabs(&mut self, ui: &mut egui::Ui, column: egui::Rect) {
        let strip = egui::Rect::from_min_size(column.min, egui::vec2(column.width(), TAB_HEIGHT));
        let stroke = egui::Stroke::new(1.0, theme::PANE_BORDER);
        // 스트립 아래 선을 먼저 긋고 활성 탭이 그 위를 덮는다 — 활성 탭만 선이 끊긴다
        ui.painter().line_segment(
            [
                egui::pos2(strip.left(), strip.bottom() - 0.5),
                egui::pos2(strip.right(), strip.bottom() - 0.5),
            ],
            stroke,
        );
        let mut left = strip.left();
        for (tab, label) in [
            (ManagerTab::General, crate::i18n::site_tab_general()),
            (ManagerTab::Transfer, crate::i18n::site_tab_transfer()),
            (ManagerTab::Charset, crate::i18n::site_tab_charset()),
        ] {
            let text = ui.painter().layout_no_wrap(
                label.to_owned(),
                egui::FontId::proportional(widgets::FORM_FONT_PX),
                theme::TEXT,
            );
            let width = text.size().x + TAB_PAD_X * 2.0;
            let rect = egui::Rect::from_min_size(
                egui::pos2(left, strip.top()),
                egui::vec2(width, TAB_HEIGHT),
            );
            left += width;
            let active = self.tab == tab;
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
            let response = child.allocate_rect(rect, egui::Sense::click());
            ui.painter().rect_filled(
                rect,
                0.0,
                if active {
                    theme::SURFACE_BG
                } else {
                    TAB_INACTIVE_BG
                },
            );
            if active {
                // 아래쪽만 두르지 않는다 — 그 자리는 본문과 이어진다 (`:417` `border-bottom:none`)
                for [from, to] in [
                    [rect.left_top(), rect.right_top()],
                    [rect.left_top(), rect.left_bottom()],
                    [rect.right_top(), rect.right_bottom()],
                ] {
                    ui.painter().line_segment([from, to], stroke);
                }
            }
            ui.painter().galley(
                egui::pos2(
                    rect.left() + TAB_PAD_X,
                    rect.center().y - text.size().y / 2.0,
                ),
                text,
                theme::TEXT,
            );
            if response.clicked() {
                self.tab = tab;
            }
        }
    }

    /// 지금 고른 탭의 본문을 그린다 — 셋 중 하나만 그려진다
    pub(super) fn show_tab_body(
        &mut self,
        ui: &mut egui::Ui,
        column: egui::Rect,
        transfer_hint: bool,
    ) {
        match self.tab {
            ManagerTab::General => self.show_general(ui, column),
            ManagerTab::Transfer => self.show_transfer(ui, self.form_rect(column), transfer_hint),
            ManagerTab::Charset => self.show_charset(ui, self.form_rect(column)),
        }
    }

    /// 탭 본문이 앉는 자리 (`:421` — 탭 줄 아래 `padding 16px 2px 0`)
    pub(super) fn form_rect(&self, column: egui::Rect) -> egui::Rect {
        egui::Rect::from_min_max(
            egui::pos2(
                column.left() + FORM_PAD_X,
                column.top() + TAB_HEIGHT + FORM_PAD_TOP,
            ),
            egui::pos2(column.right() - FORM_PAD_X, column.bottom()),
        )
    }

    /// `전송 설정` 탭 (`:440-467`, 인벤토리 #76~81).
    ///
    /// 여기서 정한 `최대 동시 연결 수(M)`가 그대로 `SiteRecord`에 담겨 연결 관리자의
    /// 채널 배정이 된다 (FR-45·D4) — 화면만 있고 동작에 닿지 않으면 그 요구가 성립하지 않는다
    pub(super) fn show_transfer(
        &mut self,
        ui: &mut egui::Ui,
        form: egui::Rect,
        transfer_hint: bool,
    ) {
        let left = form.left() + TAB_BODY_PAD;
        let mut top = form.top() + TAB_BODY_PAD;

        text_row(
            ui,
            left,
            top,
            form.width(),
            crate::i18n::site_label_transfer_mode(),
            theme::HEADER_TEXT,
        );
        top += TEXT_ROW_HEIGHT + TRANSFER_GAP;

        // 전송 모드 라디오 3개 — 가로로 늘어선다 (`:443`)
        let mut row = self.row(
            ui,
            egui::Rect::from_min_size(
                egui::pos2(left + MARK_INDENT, top),
                egui::vec2(form.width() - MARK_INDENT, widgets::FORM_FIELD_HEIGHT),
            ),
        );
        row.spacing_mut().item_spacing.x = RADIO_GAP;
        let mut picked_mode = None;
        for (mode, label, hint) in transfer_options() {
            if widgets::radio_row(
                &mut row,
                label,
                self.draft.transfer_mode == mode,
                Some(hint),
            ) {
                picked_mode = Some(mode);
            }
        }
        if let Some(mode) = picked_mode {
            self.draft.transfer_mode = mode;
        }
        top += widgets::FORM_FIELD_HEIGHT + TRANSFER_GAP + CHECK_MARGIN_TOP;

        // 동시 연결 수 제한 — 이 체크가 아래 스피너의 활성 여부를 가른다 (Acceptance ②)
        let mut row = self.row(
            ui,
            egui::Rect::from_min_size(
                egui::pos2(left + MARK_INDENT, top),
                egui::vec2(form.width() - MARK_INDENT, widgets::FORM_FIELD_HEIGHT),
            ),
        );
        if widgets::check_row(
            &mut row,
            crate::i18n::site_label_limit(),
            self.draft.limit_on,
        ) {
            self.draft.limit_on = !self.draft.limit_on;
        }
        top += widgets::FORM_FIELD_HEIGHT + TRANSFER_GAP;

        let limit_on = self.draft.limit_enabled();
        let mut row = self.row(
            ui,
            egui::Rect::from_min_size(
                egui::pos2(left + SPINNER_INDENT, top),
                egui::vec2(form.width() - SPINNER_INDENT, widgets::SPINNER_HEIGHT),
            ),
        );
        widgets::form_inline_label(&mut row, crate::i18n::site_label_limit_value(), limit_on);
        self.draft.limit =
            widgets::spinner_field(&mut row, self.draft.limit, CONNECTION_LIMIT_RANGE, limit_on);

        if transfer_hint {
            top += widgets::SPINNER_HEIGHT + TRANSFER_GAP;
            text_row(
                ui,
                left,
                top,
                form.width(),
                crate::i18n::site_transfer_mode_notice(),
                theme::WARN,
            );
        }
    }

    /// `문자셋` 탭 (`:469-486`, 인벤토리 #82~87)
    pub(super) fn show_charset(&mut self, ui: &mut egui::Ui, form: egui::Rect) {
        let left = form.left() + TAB_BODY_PAD;
        let mut top = form.top() + TAB_BODY_PAD;

        for text in [
            crate::i18n::site_charset_heading(),
            crate::i18n::site_charset_label(),
        ] {
            text_row(ui, left, top, form.width(), text, theme::HEADER_TEXT);
            top += TEXT_ROW_HEIGHT + CHARSET_GAP;
        }

        // 라디오 2개 — 세로로 쌓인다 (`:473-479`)
        for (index, label) in charset_options().into_iter().enumerate() {
            let custom = index == 1;
            let mut row = self.row(
                ui,
                egui::Rect::from_min_size(
                    egui::pos2(left + MARK_INDENT, top),
                    egui::vec2(form.width() - MARK_INDENT, widgets::FORM_FIELD_HEIGHT),
                ),
            );
            if widgets::radio_row(&mut row, label, self.draft.charset_custom == custom, None) {
                self.draft.charset_custom = custom;
            }
            top += widgets::FORM_FIELD_HEIGHT + CHARSET_GAP;
        }

        // 인코딩 이름 — 직접 설정일 때만 활성이다 (Acceptance ③)
        let custom = self.draft.encoding_enabled();
        let mut row = self.row(
            ui,
            egui::Rect::from_min_size(
                egui::pos2(left + ENCODING_INDENT, top),
                egui::vec2(form.width() - ENCODING_INDENT, ENCODING_HEIGHT),
            ),
        );
        widgets::form_inline_label(&mut row, crate::i18n::site_label_encoding(), custom);
        widgets::text_field(
            &mut row,
            "encoding",
            &mut self.draft.encoding,
            egui::vec2(ENCODING_WIDTH, ENCODING_HEIGHT),
            custom,
            false,
        );
        top += ENCODING_HEIGHT + FOOTNOTE_MARGIN_TOP;

        // 알아듣지 못하는 이름이면 그 사실을 알린다 (plan Edge Case)
        if custom && !charset::is_known(&self.draft.charset()) {
            text_row(
                ui,
                left,
                top,
                form.width(),
                crate::i18n::site_charset_unknown_hint(),
                theme::WARN,
            );
            top += TEXT_ROW_HEIGHT + CHARSET_GAP;
        }
        text_row(
            ui,
            left,
            top,
            form.width(),
            crate::i18n::site_charset_warning(),
            theme::TEXT_MUTED,
        );
    }

    /// `일반` 탭의 폼 (`:421-436`, 인벤토리 #69~75)
    pub(super) fn show_general(&mut self, ui: &mut egui::Ui, column: egui::Rect) {
        let form = egui::Rect::from_min_max(
            egui::pos2(
                column.left() + FORM_PAD_X,
                column.top() + TAB_HEIGHT + FORM_PAD_TOP,
            ),
            egui::pos2(column.right() - FORM_PAD_X, column.bottom()),
        );
        let row_height = widgets::FORM_FIELD_HEIGHT;
        let row_rect = |index: usize| {
            egui::Rect::from_min_size(
                egui::pos2(
                    form.left(),
                    form.top() + index as f32 * (row_height + FORM_ROW_GAP),
                ),
                egui::vec2(form.width(), row_height),
            )
        };
        let field_width = form.width() - widgets::FORM_LABEL_WIDTH - widgets::FORM_GAP;

        // 프로토콜 — 바꾸면 포트 기본값이 따라온다 (Acceptance ③)
        let mut row = self.row(ui, row_rect(0));
        widgets::form_label(&mut row, crate::i18n::site_label_protocol(), true);
        let labels: Vec<&str> = protocol_options().iter().map(|(_, label)| *label).collect();
        if let Some(index) = widgets::dropdown_field(
            &mut row,
            "protocol",
            option_label(&protocol_options(), self.draft.protocol),
            field_width,
            true,
            &labels,
        ) {
            self.draft.set_protocol(protocol_options()[index].0);
        }

        // 호스트 + 포트 — 한 행에 둘이 온다 (`:430-435`)
        let mut row = self.row(ui, row_rect(1));
        widgets::form_label(&mut row, crate::i18n::site_label_host(), true);
        let port_label_width = row
            .painter()
            .layout_no_wrap(
                crate::i18n::site_label_port().to_owned(),
                egui::FontId::proportional(widgets::FORM_FONT_PX),
                theme::HEADER_TEXT,
            )
            .size()
            .x;
        let host_width = field_width
            - PORT_LABEL_MARGIN
            - widgets::FORM_GAP
            - port_label_width
            - widgets::FORM_GAP
            - PORT_WIDTH;
        widgets::text_field(
            &mut row,
            "host",
            &mut self.draft.host,
            egui::vec2(host_width, widgets::FORM_FIELD_HEIGHT),
            true,
            false,
        );
        row.add_space(PORT_LABEL_MARGIN);
        widgets::form_inline_label(&mut row, crate::i18n::site_label_port(), true);
        if widgets::text_field(
            &mut row,
            "port",
            &mut self.draft.port,
            egui::vec2(PORT_WIDTH, widgets::FORM_FIELD_HEIGHT),
            true,
            false,
        )
        .changed()
        {
            self.draft.port_edited = true;
        }

        // 암호화 — FTP 계열에만 뜻이 있다 (인벤토리 #72)
        let mut row = self.row(ui, row_rect(2));
        let encryption_enabled = self.draft.encryption_enabled();
        widgets::form_label(
            &mut row,
            crate::i18n::site_label_encryption(),
            encryption_enabled,
        );
        let labels: Vec<&str> = encryption_options()
            .iter()
            .map(|(_, label)| *label)
            .collect();
        if let Some(index) = widgets::dropdown_field(
            &mut row,
            "encryption",
            option_label(&encryption_options(), self.draft.encryption),
            field_width,
            encryption_enabled,
            &labels,
        ) {
            self.draft.encryption = encryption_options()[index].0;
        }

        // 로그온 유형 — `키 파일`은 SFTP에서만 선다 (D7)
        let options = logon_options(self.draft.protocol);
        let mut row = self.row(ui, row_rect(3));
        widgets::form_label(&mut row, crate::i18n::site_label_logon(), true);
        let labels: Vec<&str> = options.iter().map(|(_, label)| *label).collect();
        if let Some(index) = widgets::dropdown_field(
            &mut row,
            "logon",
            option_label(&options, self.draft.logon),
            field_width,
            true,
            &labels,
        ) {
            self.draft.logon = options[index].0;
        }

        // 사용자·비밀번호·키 — 로그온 유형이 셋의 활성을 각자 정한다 (Acceptance ④·D9)
        let user = self.draft.user_enabled();
        let password = self.draft.password_enabled();
        let key = self.draft.key_enabled();

        let mut row = self.row(ui, row_rect(4));
        widgets::form_label(&mut row, crate::i18n::site_label_user(), user);
        widgets::text_field(
            &mut row,
            "user",
            &mut self.draft.user,
            egui::vec2(field_width, widgets::FORM_FIELD_HEIGHT),
            user,
            false,
        );

        let mut row = self.row(ui, row_rect(5));
        widgets::form_label(&mut row, crate::i18n::site_label_password(), password);
        widgets::text_field(
            &mut row,
            "password",
            &mut self.draft.password,
            egui::vec2(field_width, widgets::FORM_FIELD_HEIGHT),
            password,
            true,
        );

        // 키 파일 경로 — 입력칸 옆에 `찾아보기`가 선다 (FR-66)
        let mut row = self.row(ui, row_rect(6));
        widgets::form_label(&mut row, crate::i18n::site_label_key_path(), key);
        let browse_label = crate::i18n::site_key_browse();
        let browse_width = widgets::design_button_width(&row, browse_label, BROWSE_PAD_X);
        widgets::text_field(
            &mut row,
            "key_path",
            &mut self.draft.key_path,
            egui::vec2(
                field_width - browse_width - widgets::FORM_GAP,
                widgets::FORM_FIELD_HEIGHT,
            ),
            key,
            false,
        );
        let clicked = row
            .add_enabled_ui(key, |ui| {
                widgets::design_button(
                    ui,
                    browse_label,
                    if key { theme::TEXT } else { theme::TEXT_DIM },
                    BROWSE_PAD_X,
                    egui::vec2(browse_width, widgets::FORM_FIELD_HEIGHT),
                )
                .clicked()
            })
            .inner;
        if clicked {
            self.request_key_file();
        }

        // 키 암호 — 비밀번호와 같이 가려 보인다
        let mut row = self.row(ui, row_rect(7));
        widgets::form_label(&mut row, crate::i18n::site_label_key_passphrase(), key);
        widgets::text_field(
            &mut row,
            "key_passphrase",
            &mut self.draft.key_passphrase,
            egui::vec2(field_width, widgets::FORM_FIELD_HEIGHT),
            key,
            true,
        );
    }

    /// 폼 한 행을 그릴 자리 — 라벨과 필드가 가로로 늘어선다
    pub(super) fn row(&self, ui: &mut egui::Ui, rect: egui::Rect) -> egui::Ui {
        let mut row = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        row.spacing_mut().item_spacing.x = widgets::FORM_GAP;
        row
    }

    /// 바닥 버튼 줄 바로 위의 오류 문구 (인벤토리 #88).
    ///
    /// 버튼은 공통 셸이 그리므로 여기서는 사유 한 줄만 남긴다 — 오류가 없으면 빈 줄이다
    pub(super) fn show_error_row(&self, ui: &egui::Ui, rect: egui::Rect) {
        let Some(error) = &self.error else {
            return;
        };
        // 본문과 같은 선에서 시작한다
        ui.painter().text(
            egui::pos2(rect.left() + BODY_PAD_X, rect.center().y),
            egui::Align2::LEFT_CENTER,
            error,
            egui::FontId::proportional(widgets::FORM_FONT_PX),
            theme::ERROR_TEXT,
        );
    }
}

/// 버튼 줄의 한 칸 — 비활성이면 글자가 흐려지고 눌리지 않는다. 눌렸으면 `true`.
///
/// 두 줄이 활성 조건만 다르고 그리는 방식이 같아 여기 모았다(윗줄 셋 · 아랫줄의
/// `새 사이트` · 아랫줄 나머지 둘 — 같은 여섯 줄이 세 자리에 되풀이되던 것이다)
pub(super) fn button_cell(ui: &mut egui::Ui, label: &str, enabled: bool, width: f32) -> bool {
    ui.add_enabled_ui(enabled, |ui| {
        widgets::design_button(
            ui,
            label,
            if enabled {
                theme::TEXT_BUTTON
            } else {
                theme::TEXT_DIM
            },
            0.0,
            egui::vec2(width, GRID_BUTTON_HEIGHT),
        )
    })
    .inner
    .clicked()
}

/// 마우스 y가 줄들 사이 어디에 놓이는가 — `0..=rows.len()`.
/// 줄 가운데를 지났으면 그 줄 아래로 본다.
///
/// **`ui::tree`의 즐겨찾기 정렬과 같은 셈**이다 — 이름 바꾸는 중인 줄이 편집기로 바뀌어
/// 높이가 갈릴 수 있어, 고정 피치로 나누는 사이드바 방식이 아니라 실제 사각형으로 잰다
pub(super) fn insert_index_at(y: f32, rows: &[egui::Rect]) -> usize {
    rows.iter().filter(|rect| y > rect.center().y).count()
}

/// 그 삽입 자리에 그을 가로선의 y — 줄이 하나도 없으면 `None`
pub(super) fn insert_line_y(insert_at: usize, rows: &[egui::Rect]) -> Option<f32> {
    match insert_at {
        0 => Some(rows.first()?.top()),
        _ => Some(rows.get(insert_at - 1)?.bottom()),
    }
}

/// 목록의 한 줄 — 아이콘·이름. 클릭과 끌기를 함께 보므로 응답을 그대로 돌려준다 (`:396-404`)
pub(super) fn show_site_row(
    ui: &mut egui::Ui,
    name: &str,
    dot: egui::Color32,
    selected: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), LIST_ROW_HEIGHT),
        egui::Sense::click_and_drag(),
    );
    let text_left = paint_row_icon(ui, rect, dot);
    let text = ui.painter().layout(
        name.to_owned(),
        egui::FontId::proportional(widgets::FORM_FONT_PX),
        theme::TEXT,
        (rect.right() - text_left - LIST_NAME_PAD_X * 2.0).max(0.0),
    );
    let color = if selected {
        // 고른 줄은 이름 뒤에만 강조가 깔린다 — 행 전체가 아니다 (`:403`)
        ui.painter().rect_filled(
            egui::Rect::from_min_size(
                egui::pos2(text_left, rect.center().y - text.size().y / 2.0),
                text.size() + egui::vec2(LIST_NAME_PAD_X * 2.0, 0.0),
            ),
            0.0,
            SELECTED_BG,
        );
        SELECTED_FG
    } else {
        theme::TEXT
    };
    ui.painter().galley(
        egui::pos2(
            text_left + LIST_NAME_PAD_X,
            rect.center().y - text.size().y / 2.0,
        ),
        text,
        color,
    );
    response
}

/// 우클릭 메뉴 팝업의 폭 — 가장 긴 라벨을 실제 글꼴로 재어 정한다 (`MENU_PAD_X` 주석)
pub(super) fn menu_width(ui: &egui::Ui, labels: &[&str]) -> f32 {
    let font = egui::FontId::proportional(widgets::FORM_FONT_PX);
    let widest = labels
        .iter()
        .map(|label| {
            ui.painter()
                .layout_no_wrap((*label).to_owned(), font.clone(), theme::TEXT)
                .size()
                .x
        })
        .fold(0.0_f32, f32::max);
    (widest + MENU_PAD_X).max(MENU_MIN_WIDTH)
}

/// 줄 우클릭 메뉴를 그린다 — 고른 조작을 돌려준다 (FR-27).
///
/// `SiteManager`·`SiteStore`를 모르고 응답 하나만 받는다 — 목록을 빌려 읽는 루프 안에서
/// 불리므로 빌림이 겹치지 않아야 한다
pub(super) fn show_row_menu(response: &egui::Response) -> Option<ListAction> {
    let mut picked = None;
    egui::Popup::context_menu(response).show(|ui| {
        theme::menu_style(ui);
        let items = row_menu_items();
        let labels: Vec<&str> = items.iter().map(|(label, _)| *label).collect();
        ui.set_width(menu_width(ui, &labels));
        for (label, action) in items {
            if ui
                .add(egui::Button::new(
                    egui::RichText::new(label).color(theme::TEXT),
                ))
                .clicked()
            {
                picked = Some(action);
                ui.close();
            }
        }
    });
    picked
}

/// 빈 자리 우클릭 메뉴를 그린다 — 고른 조작을 돌려준다 (FR-27).
///
/// 목록을 읽기만 하므로 `&SiteStore`만 받는다 — `show_row_menu`와 같은 얼개다
pub(super) fn show_well_menu(
    response: &egui::Response,
    store: &SiteStore,
) -> Option<BottomOutcome> {
    let mut picked = None;
    egui::Popup::context_menu(response).show(|ui| {
        theme::menu_style(ui);
        let items = well_menu_items(store);
        let labels: Vec<&str> = items.iter().map(|(label, ..)| *label).collect();
        ui.set_width(menu_width(ui, &labels));
        for (label, outcome, enabled) in items {
            let button = egui::Button::new(egui::RichText::new(label).color(if enabled {
                theme::TEXT
            } else {
                theme::TEXT_DIM
            }));
            if ui.add_enabled(enabled, button).clicked() {
                picked = Some(outcome);
                ui.close();
            }
        }
    });
    picked
}

/// 이름 바꾸는 중인 줄 — 편집이 끝났으면 `true` (Enter 또는 포커스를 잃었을 때).
/// `focus`는 편집기가 처음 뜬 프레임에만 참이다
pub(super) fn show_rename_row(
    ui: &mut egui::Ui,
    name: &mut String,
    dot: egui::Color32,
    focus: bool,
) -> (egui::Rect, bool) {
    // **클릭을 감지한다** — 그리기에는 쓰지 않지만, 이 줄이 빈 자리 메뉴의 바탕보다
    // 위에 서서 2차 클릭을 삼켜야 한다(바탕은 `ScrollArea` 앞에 깔려 있다). `hover()`로
    // 두면 아이콘 자리처럼 편집기가 덮지 않는 좁은 구간의 우클릭이 바탕에 닿아,
    // 편집 중인 줄 위에 `새 사이트`·`내보내기`·`가져오기`가 뜬다
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), LIST_ROW_HEIGHT),
        egui::Sense::click(),
    );
    let text_left = paint_row_icon(ui, rect, dot);
    let edit_rect = egui::Rect::from_min_max(egui::pos2(text_left, rect.top()), rect.max);
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(edit_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let response = child.add(
        egui::TextEdit::singleline(name)
            .id_salt("사이트 이름 바꾸기")
            .font(egui::FontId::proportional(widgets::FORM_FONT_PX))
            .desired_width(edit_rect.width()),
    );
    // 포커스는 처음 한 번만 청한다 — 매 프레임 청하면 `has_focus`가 늘 참이라
    // `lost_focus()`가 영영 거짓이 되고(egui `Memory::lost_focus`), 다른 곳을 눌러
    // 편집을 마치는 길이 통째로 막힌다
    if focus {
        response.request_focus();
        return (rect, false);
    }
    let done = response.lost_focus() || child.input(|input| input.key_pressed(egui::Key::Enter));
    (rect, done)
}

/// 행 왼쪽의 문서 아이콘 — 원본은 작은 사각형 조각으로 그린다 (`:397-402`).
/// 글꼴 글리프에 기대지 않으려고 여기서도 직접 그리며, 아래쪽 점만 연결 상태색이다.
/// 이름이 시작할 x를 돌려준다
pub(super) fn paint_row_icon(ui: &egui::Ui, rect: egui::Rect, dot: egui::Color32) -> f32 {
    let icon = egui::Rect::from_min_size(
        egui::pos2(
            rect.left() + LIST_ROW_PAD_LEFT,
            rect.center().y - LIST_ICON / 2.0,
        ),
        egui::vec2(LIST_ICON, LIST_ICON),
    );
    let painter = ui.painter();
    painter.rect_filled(
        egui::Rect::from_min_size(icon.min + egui::vec2(3.0, 2.0), egui::vec2(10.0, 12.0)),
        1.0,
        egui::Color32::from_rgb(0x9A, 0xA3, 0xAA),
    );
    for offset in [4.0, 8.0] {
        painter.rect_filled(
            egui::Rect::from_min_size(icon.min + egui::vec2(5.0, offset), egui::vec2(6.0, 2.0)),
            0.0,
            theme::CONTROL_BG,
        );
    }
    painter.rect_filled(
        egui::Rect::from_min_size(icon.min + egui::vec2(5.0, 11.0), egui::vec2(2.0, 2.0)),
        0.0,
        dot,
    );
    icon.right() + LIST_ROW_GAP
}

/// 탭 본문의 한 줄 텍스트 — 폭을 넘으면 말줄임한다
pub(super) fn text_row(
    ui: &egui::Ui,
    left: f32,
    top: f32,
    width: f32,
    text: &str,
    color: egui::Color32,
) {
    let galley = ui.painter().layout(
        text.to_owned(),
        egui::FontId::proportional(widgets::FORM_FONT_PX),
        color,
        width,
    );
    ui.painter().galley(egui::pos2(left, top), galley, color);
}
