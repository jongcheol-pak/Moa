use super::*;
use eframe::egui;

impl BulkRenameDialog {
    /// 고른 항목들로 연다 — 그 폴더들의 이름 목록은 워커가 모은다
    pub fn open(&mut self, items: Vec<Item>, ctx: &egui::Context) {
        let dirs: Vec<PathBuf> = items
            .iter()
            .filter_map(|item| item.path.parent().map(std::path::Path::to_path_buf))
            .collect();
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            // 받을 쪽이 이미 닫혔으면(대화를 닫았다) 보내지 못해도 무해하다
            let _ = tx.send(scan_names(&dirs));
            ctx.request_repaint();
        });
        self.open_with(items, rx);
    }

    /// 그린다 — `적용`을 누르면 셸에 걸 `(경로, 새 이름)` 목록을 돌려주고 닫힌다
    pub fn show(&mut self, ctx: &egui::Context) -> Option<Vec<(PathBuf, String)>> {
        let open = self.open.as_mut()?;
        open.poll_names();
        if open.names_rx.is_some() {
            // 워커가 끝나면 다시 그리게 하지만, 그 사이에도 스스로 깨어나 확인한다
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        let rows = open.rows();
        let ready = open.ready();
        let can_apply = open.can_apply(&rows);
        let buttons = [
            dialog::ButtonSpec::strong(crate::i18n::bulk_apply()).enabled_if(can_apply),
            dialog::ButtonSpec::plain(crate::i18n::cancel()),
        ];
        let shell = dialog::show(
            ctx,
            egui::Id::new("bulk_rename_dialog"),
            BODY_WIDTH,
            &buttons,
            |ui| draw_body(ui, open, &rows, ready),
        );
        let applied = match shell.clicked {
            Some(0) if can_apply => bulk_rename::pairs(&rows),
            _ => None,
        };
        if applied.is_some() || shell.clicked == Some(1) || shell.should_close {
            self.open = None;
        }
        applied
    }
}

pub(super) fn draw_body(
    ui: &mut egui::Ui,
    open: &mut Open,
    rows: &[bulk_rename::Row],
    ready: bool,
) {
    ui.label(
        egui::RichText::new(crate::i18n::bulk_rename_title())
            .size(TITLE_FONT_PX)
            .color(theme::TEXT),
    );
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        for (mode, label) in [
            (Mode::Replace, crate::i18n::bulk_mode_replace()),
            (Mode::Number, crate::i18n::bulk_mode_number()),
            (Mode::Regex, crate::i18n::bulk_mode_regex()),
        ] {
            if ui.selectable_label(open.mode == mode, label).clicked() {
                open.mode = mode;
            }
        }
    });
    ui.add_space(8.0);
    let field = egui::vec2(BODY_WIDTH / 2.0 - 8.0, widgets::FORM_FIELD_HEIGHT);
    match open.mode {
        Mode::Replace => {
            labeled_pair(
                ui,
                (crate::i18n::bulk_find(), "bulk_find", &mut open.find),
                (crate::i18n::bulk_with(), "bulk_with", &mut open.with),
                field,
            );
        }
        Mode::Number => {
            labeled_pair(
                ui,
                (crate::i18n::bulk_prefix(), "bulk_prefix", &mut open.prefix),
                (crate::i18n::bulk_suffix(), "bulk_suffix", &mut open.suffix),
                field,
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(crate::i18n::bulk_start()).color(theme::HEADER_TEXT));
                ui.add(egui::DragValue::new(&mut open.start).range(0..=999_999));
                ui.add_space(12.0);
                ui.label(egui::RichText::new(crate::i18n::bulk_digits()).color(theme::HEADER_TEXT));
                ui.add(egui::DragValue::new(&mut open.digits).range(1..=9));
                ui.add_space(12.0);
                ui.checkbox(&mut open.keep_name, crate::i18n::bulk_keep_name());
            });
        }
        Mode::Regex => {
            labeled_pair(
                ui,
                (
                    crate::i18n::bulk_pattern(),
                    "bulk_pattern",
                    &mut open.pattern,
                ),
                (
                    crate::i18n::bulk_with(),
                    "bulk_regex_with",
                    &mut open.regex_with,
                ),
                field,
            );
        }
    }
    ui.add_space(6.0);
    ui.checkbox(&mut open.include_ext, crate::i18n::bulk_include_ext());
    ui.add_space(8.0);
    if !ready {
        ui.label(egui::RichText::new(crate::i18n::bulk_scanning()).color(theme::TEXT_DIM));
        ui.add_space(4.0);
    }
    draw_table(ui, rows);
}

/// 라벨이 위에 붙은 입력칸 둘을 나란히 그린다
pub(super) fn labeled_pair(
    ui: &mut egui::Ui,
    left: (&str, &str, &mut String),
    right: (&str, &str, &mut String),
    size: egui::Vec2,
) {
    ui.horizontal(|ui| {
        for (label, id, value) in [left, right] {
            ui.vertical(|ui| {
                ui.label(egui::RichText::new(label).color(theme::HEADER_TEXT));
                widgets::text_field(ui, id, value, size, true, false);
            });
        }
    });
}

/// 미리보기 표 — 현재 이름 · 새 이름(막힌 줄은 사유)
pub(super) fn draw_table(ui: &mut egui::Ui, rows: &[bulk_rename::Row]) {
    let half = BODY_WIDTH / 2.0 - 8.0;
    ui.horizontal(|ui| {
        header_cell(ui, crate::i18n::bulk_col_current(), half);
        header_cell(ui, crate::i18n::bulk_col_new(), half);
    });
    egui::ScrollArea::vertical()
        .max_height(TABLE_MAX_HEIGHT)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            for row in rows {
                let current = row
                    .from
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default();
                ui.horizontal(|ui| {
                    cell(ui, &current, half, theme::TEXT);
                    match row.block {
                        Some(block) => cell(
                            ui,
                            &format!("{} — {}", row.to, block_text(block)),
                            half,
                            theme::ERROR_TEXT,
                        ),
                        None if row.unchanged() => cell(ui, &row.to, half, theme::TEXT_DIM),
                        None => cell(ui, &row.to, half, theme::TEXT),
                    }
                });
            }
        });
}

pub(super) fn header_cell(ui: &mut egui::Ui, text: &str, width: f32) {
    cell(ui, text, width, theme::HEADER_TEXT);
}

/// 폭이 고정된 한 칸 — 넘치는 글은 줄임표로 자른다
pub(super) fn cell(ui: &mut egui::Ui, text: &str, width: f32, color: egui::Color32) {
    ui.add_sized(
        [width, 20.0],
        egui::Label::new(egui::RichText::new(text).color(color)).truncate(),
    );
}
