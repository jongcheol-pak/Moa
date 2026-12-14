use crate::ui::geom::{Key, Modifiers, Point};
use crate::ui::icon::Icon;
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

pub fn glyph(icon: Icon) -> &'static str {
    match icon {
        Icon::AppWindow => egui_phosphor::regular::APP_WINDOW,
        Icon::ArrowCircleDown => egui_phosphor::regular::ARROW_CIRCLE_DOWN,
        Icon::ArrowClockwise => egui_phosphor::regular::ARROW_CLOCKWISE,
        Icon::ArrowDown => egui_phosphor::regular::ARROW_DOWN,
        Icon::ArrowLeft => egui_phosphor::regular::ARROW_LEFT,
        Icon::ArrowRight => egui_phosphor::regular::ARROW_RIGHT,
        Icon::ArrowSquareOut => egui_phosphor::regular::ARROW_SQUARE_OUT,
        Icon::ArrowUp => egui_phosphor::regular::ARROW_UP,
        Icon::Broom => egui_phosphor::regular::BROOM,
        Icon::CaretDown => egui_phosphor::regular::CARET_DOWN,
        Icon::CaretRight => egui_phosphor::regular::CARET_RIGHT,
        Icon::CaretUp => egui_phosphor::regular::CARET_UP,
        Icon::Check => egui_phosphor::regular::CHECK,
        Icon::CircleNotch => egui_phosphor::regular::CIRCLE_NOTCH,
        Icon::Clipboard => egui_phosphor::regular::CLIPBOARD,
        Icon::ClipboardText => egui_phosphor::regular::CLIPBOARD_TEXT,
        Icon::Copy => egui_phosphor::regular::COPY,
        Icon::CornersIn => egui_phosphor::regular::CORNERS_IN,
        Icon::DotOutline => egui_phosphor::regular::DOT_OUTLINE,
        Icon::FileArchive => egui_phosphor::regular::FILE_ARCHIVE,
        Icon::FilePlus => egui_phosphor::regular::FILE_PLUS,
        Icon::FileZip => egui_phosphor::regular::FILE_ZIP,
        Icon::Folder => egui_phosphor::regular::FOLDER,
        Icon::FolderOpen => egui_phosphor::regular::FOLDER_OPEN,
        Icon::Gear => egui_phosphor::regular::GEAR,
        Icon::HardDrives => egui_phosphor::regular::HARD_DRIVES,
        Icon::Minus => egui_phosphor::regular::MINUS,
        Icon::Pause => egui_phosphor::regular::PAUSE,
        Icon::Pencil => egui_phosphor::regular::PENCIL,
        Icon::PencilLine => egui_phosphor::regular::PENCIL_LINE,
        Icon::Play => egui_phosphor::regular::PLAY,
        Icon::Plus => egui_phosphor::regular::PLUS,
        Icon::PuzzlePiece => egui_phosphor::regular::PUZZLE_PIECE,
        Icon::Scissors => egui_phosphor::regular::SCISSORS,
        Icon::SidebarSimple => egui_phosphor::regular::SIDEBAR_SIMPLE,
        Icon::Square => egui_phosphor::regular::SQUARE,
        Icon::SquaresFour => egui_phosphor::regular::SQUARES_FOUR,
        Icon::Star => egui_phosphor::regular::STAR,
        Icon::Trash => egui_phosphor::regular::TRASH,
        Icon::TreeView => egui_phosphor::regular::TREE_VIEW,
        Icon::UploadSimple => egui_phosphor::regular::UPLOAD_SIMPLE,
        Icon::Wrench => egui_phosphor::regular::WRENCH,
        Icon::X => egui_phosphor::regular::X,
    }
}

pub fn egui_mods(modifiers: Modifiers) -> egui::Modifiers {
    egui::Modifiers {
        ctrl: modifiers.ctrl,
        command: modifiers.ctrl,
        shift: modifiers.shift,
        alt: modifiers.alt,
        mac_cmd: false,
    }
}

pub fn egui_key(key: Key) -> egui::Key {
    match key {
        Key::ArrowDown => egui::Key::ArrowDown,
        Key::ArrowLeft => egui::Key::ArrowLeft,
        Key::ArrowRight => egui::Key::ArrowRight,
        Key::ArrowUp => egui::Key::ArrowUp,
        Key::B => egui::Key::B,
        Key::Backslash => egui::Key::Backslash,
        Key::C => egui::Key::C,
        Key::Delete => egui::Key::Delete,
        Key::F2 => egui::Key::F2,
        Key::F5 => egui::Key::F5,
        Key::N => egui::Key::N,
        Key::P => egui::Key::P,
        Key::Space => egui::Key::Space,
        Key::T => egui::Key::T,
        Key::V => egui::Key::V,
        Key::W => egui::Key::W,
        Key::X => egui::Key::X,
        Key::Z => egui::Key::Z,
    }
}

pub fn pos2(point: Point) -> egui::Pos2 {
    egui::pos2(point.x, point.y)
}

pub fn point(pos: egui::Pos2) -> Point {
    Point::new(pos.x, pos.y)
}
