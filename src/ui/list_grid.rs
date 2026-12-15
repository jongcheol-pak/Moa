//! 자세히 보기를 뺀 나머지 보기 렌더 — 아이콘 4종·목록·타일·내용 (FR-23).
//!
//! 배치 계산은 `ui::view_mode`(순수 로직)가 하고 이 모듈은 그 자리에 그리기만 한다.
//! 선택·더블클릭·우클릭은 `ui::list_details`(자세히 보기)와 **같은 규칙**을 따른다 —
//! 보기 모드를 바꿨다고 조작법이 달라지면 안 되기 때문이다.
use crate::fs::enumerate::FileStamp;
use crate::fs::icons::IconCache;
use crate::panel::file_list::ListRow;
use crate::ui::list_common::{FileListAction, RenameEnd};
use crate::ui::view_mode::ViewMode;
use std::path::Path;

/// 아이콘과 이름 사이 간격 (세로 배치)
pub(crate) const ICON_TEXT_GAP: f32 = 4.0;
/// 셀 안쪽 좌우 여백 — 이름이 칸 가장자리에 닿지 않게 한다
pub(crate) const CELL_PAD_X: f32 = 4.0;
/// 셀 위쪽 여백
pub(crate) const CELL_PAD_TOP: f32 = 6.0;
/// 가로 배치(작은 아이콘·목록)에서 아이콘 왼쪽 여백
pub(crate) const ROW_ICON_X: f32 = 4.0;
/// 가로 배치에서 아이콘과 이름 사이 간격
pub(crate) const ROW_ICON_GAP: f32 = 4.0;
/// 타일·내용의 여러 줄 텍스트 사이 간격
pub(crate) const LINE_GAP: f32 = 2.0;
/// 내용 보기에서 오른쪽에 붙는 부가 정보(수정한 날짜·크기)가 차지할 폭.
/// 자세히 보기의 같은 두 열(각 150px, `list_details::Columns::DEFAULT`)보다 여유를 뒀다 —
/// 거기서는 열마다 따로 자르지만 여기서는 한 자리에 세로로 쌓기 때문이다
pub(crate) const CONTENT_META_WIDTH: f32 = 240.0;

/// 이번 프레임에 일어난 조작 — 목록 상태 변경은 호출부가 한다
#[derive(Default)]
pub struct GridOutcome {
    pub action: FileListAction,
    pub select_request: Option<(usize, crate::ui::geom::Modifiers)>,
    pub clear_selection: bool,
    /// 이 항목에서 끌기가 시작됐다 (FR-38) — 무엇을 실을지는 호출부가 정한다
    pub drag_started: Option<usize>,
    /// 이름 편집이 이번 프레임에 끝난 방식 (FR-64) — 상태를 접는 것은 호출부가 한다
    pub rename_end: Option<RenameEnd>,
    /// 화살표 `↑`·`↓` 한 걸음의 칸 수 (FR-77) — 가로로 흐르는 격자는 그린 한 행의 칸 수다.
    /// 세로로 흐르는 목록 보기·한 줄 하나인 보기는 다음 칸이 곧 아래 칸이라 1이다
    pub row_step: usize,
}

/// 행의 도장 — 썸네일·경로별 아이콘 캐시가 내용 변화를 가르는 데 쓴다(`fs::enumerate::FileStamp`)
pub(super) fn row_stamp<R: ListRow>(entry: &R) -> FileStamp {
    FileStamp {
        size: entry.size(),
        modified: entry.modified_key(),
    }
}

/// 보이는 항목에 한해 아이콘 인덱스를 조회한다 — 로드 시 전체를 미리 계산하면
/// exe가 많은 폴더에서 로드가 길어진다(PoC 실측 585ms → 84ms). 자세히 보기도 이 함수를 쓴다.
///
/// **확정된 값만 행 캐시에 담는다** — exe·lnk·ico는 워커가 파일 고유 아이콘을 찾는 동안
/// 확장자 아이콘을 잠정으로 받는데(`IconLookup::settled`), 그것을 담으면 그 행이 거기 굳는다.
/// 담지 않은 행은 다음 프레임에 다시 묻고, 결과가 거둬져 있으면 그때 담긴다
pub(super) fn resolve_icon<R: ListRow>(
    dir: &Path,
    entry: &R,
    index: usize,
    icon_indices: &mut [Option<i32>],
    icons: &mut IconCache,
    local_paths: bool,
) -> i32 {
    match icon_indices[index] {
        Some(cached) => cached,
        None => {
            let full = local_paths.then(|| entry.path_in(dir).to_string_lossy().into_owned());
            // 도장을 함께 넘긴다 — 같은 이름의 exe가 새 내용으로 바뀌면 다시 묻는다
            let looked_up = icons.icon_index(
                &entry.extension(),
                entry.is_dir(),
                full.as_deref().map(|path| (path, Some(row_stamp(entry)))),
            );
            if looked_up.settled {
                icon_indices[index] = Some(looked_up.index);
            }
            looked_up.index
        }
    }
}

/// 한 줄짜리 칸인가 — 아이콘과 이름이 가로로 나란히 놓이는 모드
pub(crate) fn is_single_row(mode: ViewMode) -> bool {
    matches!(mode, ViewMode::SmallIcons | ViewMode::List)
}

pub(crate) fn fit_art(slot: f32, size: (usize, usize), upscale: bool, scale: f32) -> (f32, f32) {
    let (w, h) = (size.0 as f32, size.1 as f32);
    if w <= 0.0 || h <= 0.0 || scale <= 0.0 {
        return (slot, slot);
    }
    let mut ratio = (slot / w).min(slot / h);
    if !upscale {
        ratio = ratio.min(1.0 / scale);
    }
    (w * ratio, h * ratio)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 가로가_긴_썸네일은_늘리지_않고_자리_안에_넣는다() {
        assert_eq!(fit_art(96.0, (256, 144), false, 1.0), (96.0, 54.0));
    }

    #[test]
    fn 세로가_긴_썸네일도_같은_규칙을_따른다() {
        assert_eq!(fit_art(48.0, (60, 120), false, 1.0), (24.0, 48.0));
    }

    #[test]
    fn 자리보다_작은_썸네일은_키우지_않는다() {
        assert_eq!(fit_art(96.0, (32, 32), false, 1.0), (32.0, 32.0));
    }

    #[test]
    fn 확대_금지는_화면_배율을_따른다() {
        assert_eq!(fit_art(96.0, (96, 96), false, 1.25), (76.8, 76.8));
    }

    #[test]
    fn 형식_아이콘은_작아도_자리를_채운다() {
        assert_eq!(fit_art(96.0, (16, 16), true, 1.0), (96.0, 96.0));
    }

    #[test]
    fn 정사각형_아이콘은_자리를_그대로_채운다() {
        assert_eq!(fit_art(96.0, (256, 256), true, 1.0), (96.0, 96.0));
    }

    #[test]
    fn 크기를_알_수_없으면_자리를_그대로_쓴다() {
        assert_eq!(fit_art(32.0, (0, 0), false, 1.0), (32.0, 32.0));
    }
    use crate::ui::view_mode::Flow;
    use crate::ui::view_mode::GRID_NAME_ROWS;

    use crate::fs::enumerate::FileEntry;

    fn entry(name: &str, is_dir: bool) -> FileEntry {
        let mut wide: Vec<u16> = name.encode_utf16().collect();
        wide.push(0);
        FileEntry {
            name: wide.into(),
            is_dir,
            size: 10,
            modified: 0,
            attributes: 0,
            location: None,
        }
    }

    #[test]
    fn 한_줄_칸은_작은_아이콘과_목록뿐이다() {
        // 나머지는 아이콘 위·이름 아래로 놓인다 — 이 판정이 뒤집히면 큰 아이콘이
        // 좁은 한 줄에 눌려 들어간다
        assert!(is_single_row(ViewMode::SmallIcons));
        assert!(is_single_row(ViewMode::List));
        for mode in [
            ViewMode::ExtraLargeIcons,
            ViewMode::LargeIcons,
            ViewMode::MediumIcons,
            ViewMode::Tiles,
        ] {
            assert!(
                !is_single_row(mode),
                "{mode:?}가 한 줄 칸으로 잘못 분류됐다"
            );
        }
    }

    #[test]
    fn 세로_배치에서_아이콘과_이름이_칸을_넘지_않는다() {
        // 아이콘(위) + 간격 + 이름 두 줄이 칸 높이 안에 들어가야 아래 칸을 침범하지 않는다.
        // 글꼴 높이는 대략 14px로 잡는다 — 실제 값은 화면에서 확인한다(F-8)
        const APPROX_LINE: f32 = 14.0;
        for mode in [
            ViewMode::ExtraLargeIcons,
            ViewMode::LargeIcons,
            ViewMode::MediumIcons,
        ] {
            let cell = mode.cell_size();
            let needed =
                CELL_PAD_TOP + mode.icon_px() + ICON_TEXT_GAP + APPROX_LINE * GRID_NAME_ROWS as f32;
            assert!(
                needed <= cell.y,
                "{mode:?}: 아이콘+이름({needed}px)이 칸 높이({}px)를 넘는다",
                cell.y
            );
        }
    }

    #[test]
    fn 한_줄_칸에서_아이콘과_이름이_겹치지_않는다() {
        for mode in [ViewMode::SmallIcons, ViewMode::List] {
            let cell = mode.cell_size();
            let text_left = ROW_ICON_X + mode.icon_px() + ROW_ICON_GAP;
            assert!(
                text_left + CELL_PAD_X < cell.x,
                "{mode:?}: 이름이 칸({}px) 밖에서 시작한다",
                cell.x
            );
            assert!(mode.icon_px() <= cell.y, "{mode:?}: 아이콘이 칸보다 높다");
        }
    }

    #[test]
    fn 타일_칸에_세_줄이_들어간다() {
        // 이름·종류·크기 3줄 + 간격이 칸 높이(64px)를 넘으면 아래 칸을 침범한다
        const APPROX_LINE: f32 = 14.0;
        let cell = ViewMode::Tiles.cell_size();
        let needed = APPROX_LINE * 3.0 + LINE_GAP * 2.0;
        assert!(
            needed <= cell.y,
            "3줄({needed}px)이 칸({}px)을 넘는다",
            cell.y
        );
        assert!(ViewMode::Tiles.icon_px() <= cell.y, "아이콘이 칸보다 높다");
    }

    #[test]
    fn 타일과_내용은_여러_줄_칸이다() {
        // 한 줄 칸으로 분류되면 종류·크기 줄이 사라진다
        for mode in [ViewMode::Tiles, ViewMode::Content] {
            assert!(!is_single_row(mode), "{mode:?}");
        }
    }

    #[test]
    fn 내용_보기는_이름과_부가정보_자리가_겹치지_않는다() {
        // 부가 정보 폭이 칸을 다 먹으면 이름이 0폭이 된다
        let text_left = ROW_ICON_X + ViewMode::Content.icon_px() + ROW_ICON_GAP;
        let wide = 900.0_f32;
        let meta_left = (wide - CELL_PAD_X - CONTENT_META_WIDTH).max(text_left);
        assert!(
            meta_left > text_left + 100.0,
            "일반적인 폭에서 이름 자리가 지나치게 좁다"
        );
        // 아주 좁은 패널에서도 겹치지 않고 최소한 이름 시작점 이상이어야 한다
        let narrow = 200.0_f32;
        let narrow_meta = (narrow - CELL_PAD_X - CONTENT_META_WIDTH).max(text_left);
        assert!(narrow_meta >= text_left);
    }

    #[test]
    fn 가로_흐름_모드는_격자로_배치된다() {
        // 흐름과 셀 크기는 view_mode가 정하고 이 모듈은 그대로 쓴다 — 계약 확인
        for mode in [
            ViewMode::ExtraLargeIcons,
            ViewMode::LargeIcons,
            ViewMode::MediumIcons,
            ViewMode::SmallIcons,
        ] {
            assert_eq!(mode.flow(), Flow::Horizontal, "{mode:?}");
        }
    }

    #[test]
    fn 잠정_아이콘은_행_캐시에_담지_않고_확정되면_담는다() {
        // 워커가 파일 고유 아이콘을 찾는 동안 받은 확장자 아이콘을 담으면 그 행이 거기 굳는다
        let exe = std::env::current_exe().expect("시험 실행 파일 경로");
        let dir = exe.parent().expect("실행 파일 폴더");
        let name = exe.file_name().expect("실행 파일 이름").to_string_lossy();
        let rows = [entry(&name, false)];
        // 기대값은 다른 인스턴스에서 얻는다 — 같은 인스턴스로 물으면 경로 캐시를 미리 채운다
        let expected = IconCache::new().icon_index_for_path(&exe.to_string_lossy());
        let mut icons = IconCache::new();
        let mut cached = vec![None];

        resolve_icon(dir, &rows[0], 0, &mut cached, &mut icons, true);
        assert_eq!(cached[0], None, "잠정 아이콘을 행 캐시에 담았다");

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while cached[0].is_none() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(10));
            icons.pump_path_icons();
            resolve_icon(dir, &rows[0], 0, &mut cached, &mut icons, true);
        }
        assert_eq!(
            cached[0],
            Some(expected),
            "확정된 아이콘이 행 캐시에 담기지 않았다"
        );
    }
}
