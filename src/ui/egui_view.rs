use crate::ui::geom::{Modifiers, Point};
use crate::ui::repaint::Repaint;
use eframe::egui;

/// egui 컨텍스트로 다시 그리기를 이행하는 손잡이
pub fn repaint_of(ctx: &egui::Context) -> Repaint {
    let ctx = ctx.clone();
    Repaint::new(move |delay| match delay {
        None => ctx.request_repaint(),
        Some(after) => ctx.request_repaint_after(after),
    })
}

pub fn mods(modifiers: egui::Modifiers) -> Modifiers {
    Modifiers {
        ctrl: modifiers.ctrl,
        shift: modifiers.shift,
        alt: modifiers.alt,
    }
}

pub fn pos2(point: Point) -> egui::Pos2 {
    egui::pos2(point.x, point.y)
}

pub fn point(pos: egui::Pos2) -> Point {
    Point::new(pos.x, pos.y)
}
