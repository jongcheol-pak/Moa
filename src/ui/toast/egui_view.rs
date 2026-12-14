use super::*;
use eframe::egui;

impl Toast {
    /// 화면에 그린다. 떠 있는 동안에는 다시 그리도록 요청해 시간이 흘러도 화면이 갱신된다 —
    /// 입력이 없으면 egui는 프레임을 돌리지 않아, 이것이 없으면 알림이 사라지지 않은 채 굳는다
    pub fn show_ui(&self, ctx: &egui::Context) {
        let now = ctx.input(|input| input.time);
        if !self.is_visible(now) {
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(100));

        let screen = ctx.content_rect();
        let font = egui::FontId::proportional(FONT_PX);
        let text =
            ctx.fonts_mut(|fonts| fonts.layout_no_wrap(self.text.clone(), font, theme::TEXT));
        let width = PAD_X * 2.0 + DOT + GAP + text.size().x;
        let rect = egui::Rect::from_min_size(
            egui::pos2(
                screen.right() - MARGIN_RIGHT - width,
                screen.bottom() - MARGIN_BOTTOM - HEIGHT,
            ),
            egui::vec2(width, HEIGHT),
        );

        // 알림은 다른 무엇보다 위에 뜬다 — 도크·상태 표시줄에 가리면 알릴 뜻이 없다
        egui::Area::new(egui::Id::new("원격 알림"))
            .order(egui::Order::Foreground)
            .fixed_pos(rect.min)
            .interactable(false)
            .show(ctx, |ui| {
                let painter = ui.painter();
                painter.rect(
                    rect,
                    0.0,
                    theme::HEADER_BG,
                    egui::Stroke::new(1.0, theme::BORDER_CONTROL),
                    egui::StrokeKind::Inside,
                );
                painter.circle_filled(
                    egui::pos2(rect.left() + PAD_X + DOT / 2.0, rect.center().y),
                    DOT / 2.0,
                    theme::TEXT_DIM,
                );
                painter.galley(
                    egui::pos2(
                        rect.left() + PAD_X + DOT + GAP,
                        rect.center().y - text.size().y / 2.0,
                    ),
                    text,
                    theme::TEXT,
                );
            });
    }
}
