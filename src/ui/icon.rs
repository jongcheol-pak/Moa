#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    AppWindow,
    ArrowCircleDown,
    ArrowClockwise,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    ArrowSquareOut,
    ArrowUp,
    Broom,
    CaretDown,
    CaretRight,
    CaretUp,
    Check,
    CircleNotch,
    Clipboard,
    ClipboardText,
    Copy,
    CornersIn,
    DotOutline,
    FileArchive,
    FilePlus,
    FileZip,
    Folder,
    FolderOpen,
    FolderUp,
    Gear,
    GridFour,
    GridNine,
    HardDrives,
    Image,
    ListBullets,
    Minus,
    Pause,
    Pencil,
    PencilLine,
    Play,
    Plus,
    PuzzlePiece,
    Rows,
    Scissors,
    SidebarSimple,
    Square,
    SquaresFour,
    Star,
    Table,
    Trash,
    TreeView,
    UploadSimple,
    Wrench,
    X,
}

impl Icon {
    pub fn lucide(self) -> gpui_kit_assets::IconName {
        use gpui_kit_assets::IconName as L;
        match self {
            Icon::AppWindow => L::AppWindow,
            Icon::ArrowCircleDown => L::CircleArrowDown,
            Icon::ArrowClockwise => L::RotateCw,
            Icon::ArrowDown => L::ArrowDown,
            Icon::ArrowLeft => L::ArrowLeft,
            Icon::ArrowRight => L::ArrowRight,
            Icon::ArrowSquareOut => L::SquareArrowOutUpRight,
            Icon::ArrowUp => L::ArrowUp,
            Icon::Broom => L::BrushCleaning,
            Icon::CaretDown => L::ChevronDown,
            Icon::CaretRight => L::ChevronRight,
            Icon::CaretUp => L::ChevronUp,
            Icon::Check => L::Check,
            Icon::CircleNotch => L::LoaderCircle,
            Icon::Clipboard => L::ClipboardPaste,
            Icon::ClipboardText => L::ClipboardCopy,
            Icon::Copy => L::Copy,
            Icon::CornersIn => L::Minimize2,
            Icon::DotOutline => L::Dot,
            Icon::FileArchive => L::FileArchive,
            Icon::FilePlus => L::FilePlus,
            Icon::FileZip => L::FolderArchive,
            Icon::Folder => L::Folder,
            Icon::FolderOpen => L::FolderOpen,
            Icon::FolderUp => L::FolderUp,
            Icon::Gear => L::Settings,
            Icon::GridFour => L::Grid2x2,
            Icon::GridNine => L::Grid3x3,
            Icon::HardDrives => L::HardDrive,
            Icon::Image => L::Image,
            Icon::ListBullets => L::List,
            Icon::Minus => L::Minus,
            Icon::Pause => L::Pause,
            Icon::Pencil => L::Pencil,
            Icon::PencilLine => L::PencilLine,
            Icon::Play => L::Play,
            Icon::Plus => L::Plus,
            Icon::PuzzlePiece => L::Puzzle,
            Icon::Rows => L::LayoutList,
            Icon::Scissors => L::Scissors,
            Icon::SidebarSimple => L::PanelLeft,
            Icon::Square => L::Square,
            Icon::SquaresFour => L::LayoutGrid,
            Icon::Star => L::Star,
            Icon::Table => L::TableProperties,
            Icon::Trash => L::Trash,
            Icon::TreeView => L::ListTree,
            Icon::UploadSimple => L::Upload,
            Icon::Wrench => L::Wrench,
            Icon::X => L::X,
        }
    }
}

gpui_kit_assets::icon_assets!(
    ExtraIcons,
    [
        AppWindow,
        CircleArrowDown,
        RotateCw,
        SquareArrowOutUpRight,
        BrushCleaning,
        LoaderCircle,
        ClipboardPaste,
        ClipboardCopy,
        Minimize2,
        Dot,
        FileArchive,
        FilePlus,
        FolderArchive,
        Pencil,
        PencilLine,
        Puzzle,
        Scissors,
        LayoutGrid,
        LayoutList,
        FolderUp,
        Grid2x2,
        Grid3x3,
        Image,
        List,
        TableProperties,
        Trash,
        ListTree,
        Upload,
        Wrench,
        X,
    ]
);

pub struct Assets;

impl gpui::AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<std::borrow::Cow<'static, [u8]>>> {
        match ExtraIcons.load(path)? {
            Some(bytes) => Ok(Some(bytes)),
            None => gpui_kit_assets::Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<gpui::SharedString>> {
        let mut all = ExtraIcons.list(path)?;
        all.extend(gpui_kit_assets::Assets.list(path)?);
        Ok(all)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::AssetSource;

    #[test]
    fn 앱_아이콘은_모두_자산에서_읽힌다() {
        let all = [
            Icon::AppWindow,
            Icon::ArrowCircleDown,
            Icon::ArrowClockwise,
            Icon::ArrowDown,
            Icon::ArrowLeft,
            Icon::ArrowRight,
            Icon::ArrowSquareOut,
            Icon::ArrowUp,
            Icon::Broom,
            Icon::CaretDown,
            Icon::CaretRight,
            Icon::CaretUp,
            Icon::Check,
            Icon::CircleNotch,
            Icon::Clipboard,
            Icon::ClipboardText,
            Icon::Copy,
            Icon::CornersIn,
            Icon::DotOutline,
            Icon::FileArchive,
            Icon::FilePlus,
            Icon::FileZip,
            Icon::Folder,
            Icon::FolderOpen,
            Icon::Gear,
            Icon::HardDrives,
            Icon::Minus,
            Icon::Pause,
            Icon::Pencil,
            Icon::PencilLine,
            Icon::Play,
            Icon::Plus,
            Icon::PuzzlePiece,
            Icon::Scissors,
            Icon::SidebarSimple,
            Icon::Square,
            Icon::SquaresFour,
            Icon::Star,
            Icon::Trash,
            Icon::TreeView,
            Icon::UploadSimple,
            Icon::Wrench,
            Icon::X,
        ];
        for icon in all {
            let path = icon.lucide().path();
            assert!(
                matches!(Assets.load(&path), Ok(Some(_))),
                "{icon:?} 의 자산 {path} 를 읽지 못했다"
            );
        }
    }
}
