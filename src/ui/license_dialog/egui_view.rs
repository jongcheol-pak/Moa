use super::*;
use eframe::egui;

impl LicenseDialog {
    /// 대화를 그린다. 닫혀 있으면 아무것도 그리지 않는다
    pub fn show(&mut self, ctx: &egui::Context) {
        if !self.open {
            return;
        }
        let data = licenses::load();
        self.selected = clamp_selection(self.selected, data.crates.len());

        let buttons = [dialog::ButtonSpec::strong(i18n::close())];
        let shell = dialog::show_fixed(
            ctx,
            egui::Id::new("라이선스 대화"),
            egui::vec2(DIALOG_WIDTH, DIALOG_HEIGHT),
            &buttons,
            |ui, rect| {
                let header =
                    egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), HEADER_HEIGHT));
                show_header(ui, header);
                let content = egui::Rect::from_min_max(
                    egui::pos2(rect.left() + BODY_PAD_X, header.bottom() + BODY_PAD_TOP),
                    // 버튼 줄과의 간격은 셸이 이미 뺐다 (`dialog::BODY_GAP_BOTTOM`)
                    egui::pos2(rect.right() - BODY_PAD_X, rect.bottom()),
                );
                let left = egui::Rect::from_min_size(
                    content.min,
                    egui::vec2(LEFT_WIDTH, content.height()),
                );
                let right = egui::Rect::from_min_max(
                    egui::pos2(left.right() + BODY_GAP, content.top()),
                    content.max,
                );
                self.show_list(ui, left, data);
                self.show_detail(ui, right, data);
            },
        );
        if shell.clicked.is_some() || shell.should_close {
            self.close();
        }
    }

    /// 좌측 — 안내 한 줄과 구성 요소 목록
    pub(super) fn show_list(&mut self, ui: &mut egui::Ui, column: egui::Rect, data: &LicenseData) {
        // 안내는 열 폭에 맞춰 접힌다 — 언어에 따라 한 줄이 되기도 두 줄이 되기도 해서
        // 높이를 상수로 박지 않고 그려진 것을 재어 아래를 잡는다
        let intro = ui.painter().layout(
            i18n::licenses_intro().to_owned(),
            egui::FontId::proportional(BODY_FONT_PX),
            theme::TEXT_MUTED,
            column.width(),
        );
        let intro_bottom = column.top() + intro.size().y;
        ui.painter().galley(column.min, intro, theme::TEXT_MUTED);
        let count = ui.painter().layout_no_wrap(
            i18n::dynamic::licenses_component_count(data.crates.len()),
            egui::FontId::proportional(BODY_FONT_PX),
            theme::TEXT_DIM,
        );
        let count_bottom = intro_bottom + INTRO_LINE_GAP + count.size().y;
        ui.painter().galley(
            egui::pos2(column.left(), intro_bottom + INTRO_LINE_GAP),
            count,
            theme::TEXT_DIM,
        );
        let well = egui::Rect::from_min_max(
            egui::pos2(column.left(), count_bottom + INTRO_GAP),
            column.max,
        );
        ui.painter().rect(
            well,
            0.0,
            theme::WELL_BG,
            egui::Stroke::new(1.0, theme::PANE_BORDER),
            egui::StrokeKind::Inside,
        );
        if data.crates.is_empty() {
            ui.painter().text(
                well.center(),
                egui::Align2::CENTER_CENTER,
                i18n::licenses_unavailable(),
                egui::FontId::proportional(BODY_FONT_PX),
                theme::TEXT_DIM,
            );
            return;
        }

        let rows = egui::Rect::from_min_max(
            egui::pos2(well.left() + LIST_PAD_X, well.top() + LIST_PAD_Y),
            egui::pos2(well.right() - LIST_PAD_X, well.bottom() - LIST_PAD_Y),
        );
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rows));
        child.set_clip_rect(rows);
        egui::ScrollArea::vertical()
            .id_salt("라이선스 목록")
            .auto_shrink([false; 2])
            .show_rows(&mut child, ROW_HEIGHT, data.crates.len(), |ui, range| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for index in range {
                    if show_row(ui, &data.crates[index], index == self.selected) {
                        self.selected = index;
                    }
                }
            });
    }

    /// 우측 — 고른 항목의 이름·SPDX·저작권과 전문들
    pub(super) fn show_detail(&self, ui: &mut egui::Ui, column: egui::Rect, data: &LicenseData) {
        let Some(entry) = data.crates.get(self.selected) else {
            return;
        };
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(column)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        child.set_clip_rect(column);
        child.spacing_mut().item_spacing.y = DETAIL_GAP;
        egui::ScrollArea::vertical()
            .id_salt("라이선스 전문")
            .auto_shrink([false; 2])
            .show(&mut child, |ui| {
                ui.label(
                    egui::RichText::new(format!("{} {}", entry.name, entry.version))
                        .size(TITLE_FONT_PX)
                        .color(theme::TEXT),
                );
                ui.label(
                    egui::RichText::new(&entry.spdx)
                        .size(BODY_FONT_PX)
                        .color(theme::TEXT_MUTED),
                );
                if !entry.authors.is_empty() {
                    ui.label(
                        egui::RichText::new(format!(
                            "{}: {}",
                            i18n::licenses_copyright(),
                            entry.authors.join(", ")
                        ))
                        .size(BODY_FONT_PX)
                        .color(theme::TEXT_MUTED),
                    );
                }
                if entry.bundled {
                    ui.label(
                        egui::RichText::new(i18n::licenses_bundled_note())
                            .size(BODY_FONT_PX)
                            .color(theme::TEXT_DIM),
                    );
                }
                if entry.standard_text {
                    ui.label(
                        egui::RichText::new(i18n::licenses_standard_note())
                            .size(BODY_FONT_PX)
                            .color(theme::TEXT_DIM),
                    );
                }
                // 이중 라이선스는 전문이 둘 이상이다 — 선언 그대로 전부 보인다 (plan D4)
                for text in entry.texts(data) {
                    ui.add_space(TEXT_GAP);
                    ui.separator();
                    ui.label(
                        egui::RichText::new(&text.spdx)
                            .size(TEXT_TITLE_FONT_PX)
                            .color(theme::TEXT_BUTTON),
                    );
                    ui.label(
                        egui::RichText::new(&text.body)
                            .size(TEXT_FONT_PX)
                            .color(theme::TEXT_LOG),
                    );
                }
            });
    }
}

/// 제목 줄 — 설정 메뉴 항목과 같은 문구를 쓴다
pub(super) fn show_header(ui: &mut egui::Ui, rect: egui::Rect) {
    ui.painter().text(
        egui::pos2(rect.left() + HEADER_PAD_LEFT, rect.center().y),
        egui::Align2::LEFT_CENTER,
        i18n::titlebar_licenses(),
        egui::FontId::proportional(TITLE_FONT_PX),
        theme::TEXT,
    );
}

/// 목록 한 줄 — 눌렸으면 `true`
pub(super) fn show_row(ui: &mut egui::Ui, entry: &CrateEntry, selected: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), ROW_HEIGHT),
        egui::Sense::click(),
    );
    if selected {
        ui.painter().rect_filled(rect, 0.0, theme::ROW_HOT);
    } else if response.hovered() {
        ui.painter().rect_filled(rect, 0.0, theme::BORDER_SUBTLE);
    }
    let name_color = if selected {
        theme::TEXT_SELECTED
    } else {
        theme::TEXT
    };
    let version = ui.painter().layout_no_wrap(
        entry.version.clone(),
        egui::FontId::proportional(BODY_FONT_PX),
        theme::TEXT_DIM,
    );
    // 버전을 오른쪽에 붙이고 이름이 그 앞까지만 쓰게 한다 — 긴 이름은 말줄임된다
    let name_width = (rect.width() - ROW_PAD_X * 2.0 - version.size().x - VERSION_GAP).max(0.0);
    let name = ui.painter().layout(
        entry.name.clone(),
        egui::FontId::proportional(BODY_FONT_PX),
        name_color,
        name_width,
    );
    ui.painter().galley(
        egui::pos2(
            rect.left() + ROW_PAD_X,
            rect.center().y - name.size().y / 2.0,
        ),
        name,
        name_color,
    );
    ui.painter().galley(
        egui::pos2(
            rect.right() - ROW_PAD_X - version.size().x,
            rect.center().y - version.size().y / 2.0,
        ),
        version,
        theme::TEXT_DIM,
    );
    response.clicked()
}
