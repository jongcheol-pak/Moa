use super::*;
use eframe::egui;

/// 드래그 정렬 진행 상태
pub(super) struct Drag {
    from: usize,
    start: egui::Pos2,
    /// 임계를 넘어 실제 재정렬로 전환됐는가 — 넘기 전에는 단순 클릭일 수 있다
    active: bool,
}

impl WorkspaceSidebar {
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        list: &WorkspaceList,
        sites: &SiteStore,
        connected: &[SiteId],
        icons: &mut IconCache,
        textures: &mut IconTextures,
    ) -> Vec<SidebarAction> {
        ui.painter()
            .rect_filled(ui.max_rect(), 0.0, theme::WINDOW_BG);
        if self.edit_added {
            // 호출부가 추가를 처리해 활성이 새 항목으로 옮겨진 뒤다
            self.edit_added = false;
            self.begin_edit(list.active_index(), list);
        }
        let mut actions = Vec::new();
        // 두 섹션을 **한 스크롤 안에** 세로로 잇는다 — 원본도 사이드바 전체가 한 컬럼이라
        // 워크스페이스가 많으면 연결 섹션이 아래로 밀리며 함께 스크롤된다 (원본 `:36-69`)
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.show_header(ui, &mut actions);
                self.show_items(ui, list, icons, textures, &mut actions);
                self.show_connections(ui, sites, connected, &mut actions);
            });
        if actions.contains(&SidebarAction::Add) {
            self.edit_added = true;
        }
        actions
    }

    /// "워크스페이스" 제목과 추가(+) 버튼
    pub(super) fn show_header(&mut self, ui: &mut egui::Ui, actions: &mut Vec<SidebarAction>) {
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), HEADER_HEIGHT),
            egui::Sense::hover(),
        );
        ui.painter().text(
            egui::pos2(rect.left() + ITEM_MARGIN_X, rect.center().y),
            egui::Align2::LEFT_CENTER,
            crate::i18n::sidebar_workspaces(),
            egui::FontId::proportional(HEADER_FONT_PX),
            theme::TEXT_MUTED,
        );
        let plus = egui::Rect::from_min_size(
            egui::pos2(
                rect.right() - PLUS_MARGIN - PLUS_SIZE,
                rect.top() + (HEADER_HEIGHT - PLUS_SIZE) / 2.0,
            ),
            egui::Vec2::splat(PLUS_SIZE),
        );
        let resp = ui
            .interact(plus, ui.id().with("add"), egui::Sense::click())
            .on_hover_text(crate::i18n::sidebar_new_workspace());
        // 사이트 헤더의 두 버튼과 같은 함수를 쓴다 — hover 표현이 갈리지 않게
        header_glyph(
            ui,
            plus,
            egui_phosphor::regular::PLUS,
            PLUS_ICON_PX,
            resp.hovered(),
        );
        if resp.clicked() {
            actions.push(SidebarAction::Add);
        }
    }

    /// 카드 목록 — 스크롤·선택·이름 편집·드래그 정렬
    pub(super) fn show_items(
        &mut self,
        ui: &mut egui::Ui,
        list: &WorkspaceList,
        icons: &mut IconCache,
        textures: &mut IconTextures,
        actions: &mut Vec<SidebarAction>,
    ) {
        let can_remove = list.len() > 1;
        // 스크롤은 `show`가 두 섹션을 함께 감싼다 — 여기서 또 열면 스크롤이 중첩된다
        let mut first_top = None;
        for index in 0..list.len() {
            let (row, resp) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), ITEM_HEIGHT),
                egui::Sense::click_and_drag(),
            );
            ui.add_space(ITEM_GAP);
            if first_top.is_none() {
                first_top = Some(row.top());
            }
            let card = egui::Rect::from_min_max(
                egui::pos2(row.left() + ITEM_MARGIN_X, row.top()),
                egui::pos2((row.right() - ITEM_MARGIN_X).max(row.left()), row.bottom()),
            );
            if self.editing.as_ref().is_some_and(|(i, _)| *i == index) {
                self.show_edit(ui, card, index, actions);
            } else {
                draw_card(ui, card, list, index, resp.hovered(), icons, textures);
                self.handle_item_input(ui, &resp, index, list, can_remove, actions);
            }
        }
        self.finish_drag(ui, list, first_top, actions);
    }

    /// 카드 하나에 대한 클릭·컨텍스트 메뉴·드래그 입력
    pub(super) fn handle_item_input(
        &mut self,
        ui: &egui::Ui,
        resp: &egui::Response,
        index: usize,
        list: &WorkspaceList,
        can_remove: bool,
        actions: &mut Vec<SidebarAction>,
    ) {
        if resp.clicked() {
            actions.push(SidebarAction::Select(index));
        }
        // 선택된 항목에서 F2를 누르면 이름 편집 — 입력 중에는 텍스트 입력이 우선이라 여기서만 본다.
        //
        // **`owns_keys`가 없으면 이 판정이 전역이 된다** (FR-12): `ui.input`은 창 전체의 입력이라
        // 파일 목록에서 누른 F2까지 워크스페이스 이름 편집을 열었다
        // (`docs/plans/deferred.md` 2026-07-28). 마지막으로 누른 영역이 사이드바일 때만 받는다
        if self.owns_keys
            && index == list.active_index()
            && ui.input(|i| i.key_pressed(egui::Key::F2))
            && self.editing.is_none()
        {
            self.begin_edit(index, list);
        }
        resp.context_menu(|ui| {
            theme::menu_style(ui);
            if ui.button(crate::i18n::rename()).clicked() {
                self.begin_edit(index, list);
                ui.close();
            }
            if ui
                .add_enabled(can_remove, egui::Button::new(crate::i18n::delete()))
                .clicked()
            {
                actions.push(SidebarAction::Remove(index));
                ui.close();
            }
        });

        if resp.drag_started()
            && let Some(pos) = resp.interact_pointer_pos()
        {
            self.drag = Some(Drag {
                from: index,
                start: pos,
                active: false,
            });
        }
        // 임계를 넘어야 재정렬로 본다 — 그 전에는 클릭 제스처와 구분되지 않는다
        if resp.dragged()
            && let (Some(drag), Some(pos)) = (self.drag.as_mut(), resp.interact_pointer_pos())
            && (pos - drag.start).length() >= crate::ui::widgets::DRAG_THRESHOLD
        {
            drag.active = true;
        }
    }

    /// 드래그가 끝났으면 놓인 자리를 계산해 재정렬을 요청한다.
    /// 진행 중이면 놓일 자리에 삽입선을 그린다
    pub(super) fn finish_drag(
        &mut self,
        ui: &egui::Ui,
        list: &WorkspaceList,
        first_top: Option<f32>,
        actions: &mut Vec<SidebarAction>,
    ) {
        let (Some(drag), Some(first_top)) = (self.drag.as_ref(), first_top) else {
            return;
        };
        if !drag.active {
            // 임계를 못 넘은 제스처 — 클릭으로 이미 처리됐다
            if ui.input(|i| !i.pointer.any_down()) {
                self.drag = None;
            }
            return;
        }
        let Some(pos) = ui.input(|i| i.pointer.interact_pos()) else {
            return;
        };
        let insert_at = insert_index_at(pos.y, first_top, list.len());
        let line_y = first_top + insert_at as f32 * ITEM_PITCH - ITEM_GAP / 2.0;
        let full = ui.max_rect();
        ui.painter().rect_filled(
            egui::Rect::from_min_size(
                egui::pos2(
                    full.left() + ITEM_MARGIN_X,
                    line_y - crate::ui::widgets::INSERT_LINE_HEIGHT / 2.0,
                ),
                egui::vec2(
                    (full.width() - ITEM_MARGIN_X * 2.0).max(0.0),
                    crate::ui::widgets::INSERT_LINE_HEIGHT,
                ),
            ),
            0.0,
            theme::ACCENT,
        );
        if ui.input(|i| !i.pointer.any_down()) {
            if let Some(to) = crate::ui::widgets::reorder_target(drag.from, insert_at) {
                actions.push(SidebarAction::Reorder(drag.from, to));
            }
            self.drag = None;
        }
    }

    /// 카드 자리에 이름 입력칸을 띄운다. Enter·포커스 이동은 커밋, Esc는 취소
    pub(super) fn show_edit(
        &mut self,
        ui: &mut egui::Ui,
        card: egui::Rect,
        index: usize,
        actions: &mut Vec<SidebarAction>,
    ) {
        let Some((_, mut buffer)) = self.editing.take() else {
            return;
        };
        ui.painter().rect_filled(card, 0.0, theme::ROW_HOT);
        let edit_rect = egui::Rect::from_min_max(
            egui::pos2(card.left() + TEXT_X, card.top() + NAME_TOP),
            egui::pos2(
                (card.right() - TEXT_RIGHT_PAD).max(card.left() + TEXT_X),
                card.top() + NAME_TOP + NAME_FONT_PX + 8.0,
            ),
        );
        let resp = ui.put(
            edit_rect,
            egui::TextEdit::singleline(&mut buffer).font(egui::FontId::proportional(NAME_FONT_PX)),
        );
        if self.focus_edit {
            resp.request_focus();
            self.focus_edit = false;
        }
        if resp.lost_focus() {
            // Esc로 빠져나온 경우만 취소다 — 그 외(Enter·다른 곳 클릭)는 입력한 이름을 반영한다
            if !ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                actions.push(SidebarAction::Rename(index, buffer));
            }
            return;
        }
        self.editing = Some((index, buffer));
    }

    /// 메뉴에서 워크스페이스를 추가했을 때도 `+` 버튼과 같이 곧바로 이름을 고치게 한다 (FR-16).
    /// 새 항목의 인덱스는 호출부가 추가를 끝낸 다음 프레임에야 정해진다
    /// 연결 섹션 — 헤더(`⟳`·`+`)와 사이트 목록 (인벤토리 #1~10).
    ///
    /// **숨긴 사이트는 여기 나오지 않는다** — 목록에서 지운 사이트도 여기 든다.
    /// 어느 쪽이든 사이트 기록은 사이트 관리자에 그대로 남는다 (README §1)
    pub(super) fn show_connections(
        &mut self,
        ui: &mut egui::Ui,
        sites: &SiteStore,
        connected: &[SiteId],
        actions: &mut Vec<SidebarAction>,
    ) {
        ui.add_space(CONNECT_HEADER_TOP);
        self.show_connect_header(ui, sites, actions);
        // 사이트가 하나도 없으면 **다음에 할 일을 적는다** — 종전에는 헤더만 남아, 앱을 처음 연
        // 사람이 서버를 어디서 등록하는지 화면에서 알 수 없었다 (2026-08-16 검토)
        if sites.visible().next().is_none() {
            let (rect, _) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), SITE_ROW_HEIGHT),
                egui::Sense::hover(),
            );
            ui.painter().text(
                egui::pos2(rect.left() + ITEM_MARGIN_X, rect.center().y),
                egui::Align2::LEFT_CENTER,
                crate::i18n::sidebar_no_sites(),
                egui::FontId::proportional(HEADER_FONT_PX),
                theme::TEXT_MUTED,
            );
            return;
        }
        for record in sites.visible() {
            let live = connected.contains(&record.id);
            self.show_site_row(ui, record, live, actions);
        }
    }

    /// `연결` 제목과 우측 두 버튼 — 새로 고침(`⟳`)·연결 메뉴(`+`) (인벤토리 #1~3)
    pub(super) fn show_connect_header(
        &mut self,
        ui: &mut egui::Ui,
        sites: &SiteStore,
        actions: &mut Vec<SidebarAction>,
    ) {
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), HEADER_HEIGHT),
            egui::Sense::hover(),
        );
        ui.painter().text(
            egui::pos2(rect.left() + ITEM_MARGIN_X, rect.center().y),
            egui::Align2::LEFT_CENTER,
            crate::i18n::connect(),
            egui::FontId::proportional(HEADER_FONT_PX),
            theme::TEXT_MUTED,
        );

        let top = rect.top() + (HEADER_HEIGHT - PLUS_SIZE) / 2.0;
        let plus_rect = egui::Rect::from_min_size(
            egui::pos2(rect.right() - PLUS_MARGIN - PLUS_SIZE, top),
            egui::Vec2::splat(PLUS_SIZE),
        );
        let refresh_rect = egui::Rect::from_min_size(
            egui::pos2(plus_rect.left() - HEADER_BUTTON_GAP - PLUS_SIZE, top),
            egui::Vec2::splat(PLUS_SIZE),
        );

        let refresh = ui
            .interact(
                refresh_rect,
                ui.id().with("sites_refresh"),
                egui::Sense::click(),
            )
            .on_hover_text(crate::i18n::sidebar_refresh_sites());
        header_glyph(
            ui,
            refresh_rect,
            egui_phosphor::regular::ARROW_CLOCKWISE,
            REFRESH_FONT_PX,
            refresh.hovered(),
        );
        if refresh.clicked() {
            actions.push(SidebarAction::RefreshSites);
        }

        let plus = ui
            .interact(plus_rect, ui.id().with("sites_add"), egui::Sense::click())
            .on_hover_text(crate::i18n::sidebar_connect_menu());
        header_glyph(
            ui,
            plus_rect,
            egui_phosphor::regular::PLUS,
            PLUS_ICON_PX,
            plus.hovered(),
        );
        if plus.clicked() {
            actions.push(SidebarAction::OpenConnectMenu);
        }
        show_connect_menu(&plus, sites, actions);
    }

    /// 사이트 한 줄 — 클릭은 고르기, 더블클릭은 연결, 우클릭은 메뉴 (인벤토리 #4·#5·#9·#10)
    pub(super) fn show_site_row(
        &mut self,
        ui: &mut egui::Ui,
        record: &SiteRecord,
        connected: bool,
        actions: &mut Vec<SidebarAction>,
    ) {
        // 끌 수도 있다 — 패널 탭 스트립에 놓으면 그 패널의 새 탭으로 열린다 (FR-38·인벤토리 #15)
        let (rect, resp) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), SITE_ROW_HEIGHT),
            egui::Sense::click_and_drag(),
        );
        ui.add_space(SITE_ROW_GAP);
        let selected = self.selected_site == Some(record.id);
        if selected {
            ui.painter().rect_filled(rect, 0.0, theme::ROW_HOT);
        } else if resp.hovered() {
            ui.painter().rect_filled(rect, 0.0, theme::CARD_HOT);
        }
        // 고른 사이트만 왼쪽에 강조 띠가 붙는다 (원본 `border-left`)
        if selected {
            let edge =
                egui::Rect::from_min_size(rect.min, egui::vec2(SITE_EDGE_WIDTH, rect.height()));
            ui.painter().rect_filled(edge, 0.0, theme::ACCENT);
        }

        let dot_center = egui::pos2(
            rect.left() + SITE_EDGE_WIDTH + SITE_PAD_X + SITE_DOT / 2.0,
            rect.center().y,
        );
        // 연결돼 있으면 초록 점 — 아니면 흐린 점 (README `### Colors`)
        let dot_color = if connected {
            theme::OK_DOT
        } else {
            theme::TEXT_DIM
        };
        ui.painter()
            .circle_filled(dot_center, SITE_DOT / 2.0, dot_color);

        // 프로토콜을 먼저 오른쪽에 붙인다 — 이름이 길어도 밀려나지 않는다 (plan Edge Case)
        let proto = record.protocol.label();
        let proto_galley = ui.painter().layout_no_wrap(
            proto.to_owned(),
            egui::FontId::proportional(SITE_PROTO_PX),
            theme::TEXT_MUTED,
        );
        let proto_left = rect.right() - SITE_PAD_X - proto_galley.size().x;
        ui.painter().galley(
            egui::pos2(proto_left, rect.center().y - proto_galley.size().y / 2.0),
            proto_galley,
            theme::TEXT_MUTED,
        );

        let name_left = dot_center.x + SITE_DOT / 2.0 + SITE_GAP;
        let name_width = (proto_left - SITE_GAP - name_left).max(0.0);
        let name = elide(ui, &record.name, SITE_NAME_PX, theme::TEXT, name_width);
        ui.painter().galley(
            egui::pos2(name_left, rect.center().y - name.size().y / 2.0),
            name,
            theme::TEXT,
        );

        // 더블클릭이 연결이다 — 클릭은 고르기만 한다(잘못 눌러 연결이 열리지 않게)
        // 트리플클릭도 함께 받는다 — 앞선 클릭에서 0.6초 안에 든 더블클릭을 egui가
        // 트리플로 세어 `double_clicked()`가 서지 않는다 (`ui::list_grid`의 같은 자리 주석)
        if resp.double_clicked() || resp.triple_clicked() {
            self.selected_site = Some(record.id);
            actions.push(SidebarAction::ConnectSite(record.id));
        } else if resp.clicked() {
            self.selected_site = Some(record.id);
            actions.push(SidebarAction::SelectSite(record.id));
        }
        // 끌기 시작을 알린다 — 받는 쪽(탭 스트립)이 놓는 순간 이 값을 가져간다.
        // 좌표를 주고받지 않는 이유는 스트립이 스크롤 안에 있어 화면 좌표가 흔들리기 때문이다
        if resp.drag_started() {
            egui::DragAndDrop::set_payload(ui.ctx(), record.id);
        }
        if resp.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        show_site_context_menu(&resp, record, actions);
    }
}

/// 카드 하나를 그린다 (배경·강조 바·아이콘·이름·부제)
/// 헤더 우측 아이콘 글리프 — 평소 흐리고 마우스를 올리면 밝아진다 (인벤토리 #2·#3)
pub(super) fn header_glyph(ui: &egui::Ui, rect: egui::Rect, glyph: &str, size: f32, hovered: bool) {
    // 마우스가 올라가면 **배경을 깐다** — 탭의 닫기·새 탭 버튼과 같은 표현이다(같은 함수를 쓴다).
    // 글자색만 바꾸면 같은 아이콘 버튼인데 자리마다 반응이 달라 보인다 (사용자 결정)
    if hovered {
        crate::ui::widgets::hover_backdrop(ui.painter(), rect, theme::CONTROL_HOT);
    }
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        glyph,
        egui::FontId::proportional(size),
        if hovered {
            theme::TEXT
        } else {
            theme::TEXT_MUTED
        },
    );
}

/// 연결 메뉴 — `+` 버튼에서 열린다 (인벤토리 #6~8).
///
/// 목록에 **숨긴 사이트는 넣지 않는다** — 사이드바에서 감춘 것을 여기서 다시 보이면
/// 감춘 의미가 없다
pub(super) fn show_connect_menu(
    plus: &egui::Response,
    sites: &SiteStore,
    actions: &mut Vec<SidebarAction>,
) {
    egui::Popup::menu(plus).show(|ui| {
        theme::menu_style(ui);
        ui.set_width(CONNECT_MENU_WIDTH);
        ui.label(
            egui::RichText::new(crate::i18n::sidebar_saved_sites())
                .size(MENU_CAPTION_PX)
                .color(theme::TEXT_MUTED),
        );
        for record in sites.visible() {
            let button = egui::Button::new(egui::RichText::new(&record.name).color(theme::TEXT))
                .right_text(
                    egui::RichText::new(record.protocol.label())
                        .size(SITE_PROTO_PX)
                        .color(theme::TEXT_MUTED),
                );
            if ui.add(button).clicked() {
                actions.push(SidebarAction::ConnectSite(record.id));
                ui.close();
            }
        }
        ui.separator();
        let add = egui::Button::new(
            egui::RichText::new(crate::i18n::sidebar_site_manager()).color(theme::TEXT),
        );
        if ui.add(add).clicked() {
            actions.push(SidebarAction::OpenSiteManager);
            ui.close();
        }
    });
}

/// 사이트 우클릭 메뉴 — 사이트 이름 머리와 삭제 하나뿐이다 (인벤토리 #9·#10).
///
/// 여기서 지우면 **그 사이트의 연결·원격 탭·전송 큐 항목이 함께 걷힌다**(FR-29) —
/// 사이트 기록만 사이트 관리자에 남는다. 실제 걷어내기는 `ui::app::detach_site`가 한다
pub(super) fn show_site_context_menu(
    row: &egui::Response,
    record: &SiteRecord,
    actions: &mut Vec<SidebarAction>,
) {
    egui::Popup::context_menu(row).show(|ui| {
        theme::menu_style(ui);
        ui.set_width(SITE_MENU_WIDTH);
        ui.label(
            egui::RichText::new(&record.name)
                .size(MENU_CAPTION_PX)
                .color(theme::TEXT_MUTED),
        );
        ui.separator();
        let delete =
            egui::Button::new(egui::RichText::new(crate::i18n::delete()).color(theme::TEXT))
                .right_text(
                    egui::RichText::new(DELETE_SITE_SHORTCUT)
                        .size(SITE_PROTO_PX)
                        .color(theme::TEXT_MUTED),
                );
        // **이 줄만 파괴색으로 칠한다** — 도는 전송이 끊기고 큐가 비워지는, 되돌릴 수 없는
        // 조작이라 원본(`:359`)의 빨간 hover를 되살렸다. 2026-08-16에 그 색을 뺀 근거는
        // 「감출 뿐이라 되돌릴 수 있다」였는데 2026-08-21 요청으로 그 전제가 없어졌다.
        // **`scope`로 가둔다** — 지금은 이 버튼이 메뉴의 마지막 줄이라 새어도 칠할 것이
        // 없지만, 뒤에 줄이 하나 붙는 순간 그 줄이 조용히 빨개진다(`widgets`의 선례와 같다)
        let clicked = ui
            .scope(|ui| {
                ui.style_mut().visuals.widgets.hovered.weak_bg_fill = theme::MENU_HOT_DANGER;
                ui.add(delete).clicked()
            })
            .inner;
        if clicked {
            actions.push(SidebarAction::RemoveSite(record.id));
            ui.close();
        }
    });
}

pub(super) fn draw_card(
    ui: &egui::Ui,
    card: egui::Rect,
    list: &WorkspaceList,
    index: usize,
    hovered: bool,
    icons: &mut IconCache,
    textures: &mut IconTextures,
) {
    let item = &list.items()[index];
    let is_active = index == list.active_index();
    let fill = if is_active {
        theme::ROW_HOT
    } else if hovered {
        theme::CARD_HOT
    } else {
        theme::CARD_BG
    };
    let painter = ui.painter();
    painter.rect_filled(card, 0.0, fill);
    painter.rect_stroke(
        card,
        0.0,
        egui::Stroke::new(1.0, theme::BORDER_SUBTLE),
        egui::StrokeKind::Inside,
    );
    if is_active {
        painter.rect_filled(
            egui::Rect::from_min_size(card.min, egui::vec2(ACCENT_BAR_WIDTH, card.height())),
            0.0,
            theme::ACCENT,
        );
    }

    if let Some(texture) = textures.get(ui.ctx(), icons.himl(), icons.dir_icon()) {
        let icon = egui::Rect::from_min_size(
            egui::pos2(
                card.left() + ICON_X,
                card.top() + (ITEM_HEIGHT - ICON_SIZE) / 2.0,
            ),
            egui::Vec2::splat(ICON_SIZE),
        );
        ui.painter().image(
            texture.id(),
            icon,
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
    }

    let text_left = card.left() + TEXT_X;
    let text_width = (card.right() - TEXT_RIGHT_PAD - text_left).max(0.0);
    let name = elide(ui, &item.name, NAME_FONT_PX, theme::TEXT, text_width);
    let name_top = card.top() + NAME_TOP;
    ui.painter()
        .galley(egui::pos2(text_left, name_top), name, theme::TEXT);
    let subtitle = elide(
        ui,
        &item.subtitle,
        SUBTITLE_FONT_PX,
        theme::TEXT_FAINT,
        text_width,
    );
    ui.painter().galley(
        egui::pos2(text_left, name_top + NAME_FONT_PX + 4.0 + SUBTITLE_GAP),
        subtitle,
        theme::TEXT_FAINT,
    );
}

/// 한 줄로 말줄임한 텍스트 배치 — 이름·경로가 카드 폭을 넘으면 끝을 '…'로 줄인다
pub(super) fn elide(
    ui: &egui::Ui,
    text: &str,
    font_px: f32,
    color: egui::Color32,
    max_width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(
        text.to_owned(),
        egui::FontId::proportional(font_px),
        color,
    );
    job.wrap = egui::text::TextWrapping {
        max_width,
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    ui.painter().layout_job(job)
}
