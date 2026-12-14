use super::*;
use eframe::egui;

impl QuickOpen {
    /// 그린다 — 줄을 고르면(`Enter`·클릭) 그 대상을 돌려주고 닫힌다
    pub fn show(&mut self, ctx: &egui::Context) -> Option<Target> {
        let open = self.open.as_mut()?;
        // 입력란이 화살표·Enter·Esc 를 먹기 전에 먼저 거둔다 — 한 줄 입력란은 위아래 화살표로
        // 커서를 줄 끝으로 옮기고 Enter 로 포커스를 놓는다
        let (down, up, enter, escape) = ctx.input_mut(|input| {
            (
                input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
                input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                input.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
                input.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
            )
        });
        if escape {
            self.open = None;
            return None;
        }
        if down && open.cursor + 1 < open.shown.len() {
            open.cursor += 1;
        }
        if up {
            open.cursor = open.cursor.saturating_sub(1);
        }
        let mut clicked = None;
        let shell = dialog::show(
            ctx,
            egui::Id::new("quick_open_palette"),
            BODY_WIDTH,
            &[],
            |ui| clicked = draw_body(ui, open),
        );
        if let Some(row) = clicked {
            open.cursor = row;
        }
        let chosen = if enter || clicked.is_some() {
            open.chosen()
        } else {
            None
        };
        if chosen.is_some() || shell.should_close {
            self.open = None;
        }
        chosen
    }
}

/// 입력란과 후보 줄들 — 눌린 줄의 `shown` 자리를 돌려준다
pub(super) fn draw_body(ui: &mut egui::Ui, open: &mut Open) -> Option<usize> {
    let size = egui::vec2(BODY_WIDTH, widgets::FORM_FIELD_HEIGHT);
    let before = open.query.clone();
    let field = widgets::text_field(ui, "quick_open_query", &mut open.query, size, true, false);
    if open.first_frame {
        open.first_frame = false;
        ui.memory_mut(|memory| memory.request_focus(field.id));
    }
    if open.query.is_empty() {
        let rect = field.rect.shrink2(egui::vec2(10.0, 0.0));
        ui.painter().text(
            egui::pos2(rect.left(), rect.center().y),
            egui::Align2::LEFT_CENTER,
            crate::i18n::palette_placeholder(),
            egui::FontId::proportional(widgets::FORM_FONT_PX),
            theme::TEXT_DIM,
        );
    }
    if open.query != before {
        open.refresh();
    }
    ui.add_space(8.0);
    if open.shown.is_empty() {
        ui.label(egui::RichText::new(crate::i18n::palette_empty()).color(theme::TEXT_MUTED));
        return None;
    }
    let mut clicked = None;
    egui::ScrollArea::vertical()
        .max_height(LIST_MAX_HEIGHT)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            for (row, &index) in open.shown.iter().enumerate() {
                let candidate = &open.candidates[index];
                let (rect, response) = ui
                    .allocate_exact_size(egui::vec2(BODY_WIDTH, ROW_HEIGHT), egui::Sense::click());
                if row == open.cursor {
                    ui.scroll_to_rect(rect, None);
                }
                draw_row(ui, rect, candidate, row == open.cursor, response.hovered());
                if response.clicked() {
                    clicked = Some(row);
                }
            }
        });
    clicked
}

/// 한 줄 — 이름 · 흐린 경로 · 오른쪽 끝의 출처
pub(super) fn draw_row(
    ui: &egui::Ui,
    rect: egui::Rect,
    candidate: &Candidate,
    current: bool,
    hovered: bool,
) {
    let fill = if current {
        theme::MENU_HOT
    } else if hovered {
        theme::ROW_HOT
    } else {
        egui::Color32::TRANSPARENT
    };
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, theme::MENU_ITEM_CORNER_RADIUS, fill);
    let font = egui::FontId::proportional(widgets::FORM_FONT_PX);
    let source = match candidate.source {
        Source::Recent => crate::i18n::palette_source_recent(),
        Source::Favorite => crate::i18n::palette_source_favorite(),
        Source::Tab => crate::i18n::palette_source_tab(),
        Source::Workspace => crate::i18n::palette_source_workspace(),
    };
    let source_rect = painter.text(
        egui::pos2(rect.right() - 10.0, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        source,
        font.clone(),
        theme::TEXT_DIM,
    );
    let left = rect.left() + 10.0;
    let label = crate::ui::list_common::elided_galley_colored(
        &painter,
        candidate.label.clone(),
        font.clone(),
        BODY_WIDTH * 0.4,
        theme::TEXT,
    );
    let label_width = label.size().x;
    painter.galley(
        egui::pos2(left, rect.center().y - label.size().y / 2.0),
        label,
        theme::TEXT,
    );
    let detail_left = left + label_width + 12.0;
    let detail_width = (source_rect.left() - 12.0 - detail_left).max(0.0);
    let detail = crate::ui::list_common::elided_galley_colored(
        &painter,
        candidate.detail.clone(),
        font,
        detail_width,
        theme::TEXT_MUTED,
    );
    painter.galley(
        egui::pos2(detail_left, rect.center().y - detail.size().y / 2.0),
        detail,
        theme::TEXT_MUTED,
    );
}
