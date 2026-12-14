use super::*;
use eframe::egui;

impl ViewMode {
    /// 항목 하나가 차지하는 칸 크기 (plan 시각 속성 표).
    /// `Rows` 흐름(자세히·내용)의 가로값은 뜻이 없다 — 폭 전체를 쓰므로 높이만 유효하다
    pub fn cell_size(self) -> egui::Vec2 {
        match self {
            ViewMode::ExtraLargeIcons => egui::vec2(280.0, 320.0),
            ViewMode::LargeIcons => egui::vec2(120.0, 150.0),
            ViewMode::MediumIcons => egui::vec2(76.0, 100.0),
            ViewMode::Tiles => egui::vec2(220.0, 64.0),
            ViewMode::SmallIcons | ViewMode::List => egui::vec2(200.0, 20.0),
            ViewMode::Content => egui::vec2(0.0, 48.0),
            ViewMode::Details => egui::vec2(0.0, 20.0),
        }
    }
}

/// 격자 배치 결과 — 몇 열 몇 줄인지와 콘텐츠 전체 크기
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridMetrics {
    pub mode: ViewMode,
    /// 가로로 놓이는 칸 수 (`Vertical` 흐름에서는 열 수)
    pub columns: usize,
    /// 세로로 놓이는 칸 수
    pub rows: usize,
    pub cell: egui::Vec2,
}

/// 뷰포트 크기에 맞춰 항목을 어떻게 배치할지 계산한다.
///
/// `Horizontal`은 폭에 맞춰 열 수를 정하고 줄이 늘어나며(세로 스크롤),
/// `Vertical`은 높이에 맞춰 줄 수를 정하고 열이 늘어난다(가로 스크롤).
/// `Rows`는 한 줄에 하나씩 폭 전체를 쓴다
pub fn grid_metrics(mode: ViewMode, viewport: egui::Vec2, item_count: usize) -> GridMetrics {
    let mut cell = mode.cell_size();
    if mode.flow() == Flow::Rows {
        // 한 줄에 하나씩 **폭 전체**를 쓰는 모드다 — `cell_size`의 가로값은 뜻이 없으므로
        // 여기서 뷰포트 폭으로 채운다. 그래야 행 배경·선택 표시가 오른쪽 끝까지 간다
        cell.x = viewport.x.max(0.0);
    }
    if item_count == 0 {
        // 빈 폴더는 두 축 모두 0이어야 한다 — 한쪽만 0으로 두면 그릴 것이 없는데도
        // 콘텐츠 크기가 남아 스크롤 막대가 허공을 가리킨다
        return GridMetrics {
            mode,
            columns: 0,
            rows: 0,
            cell,
        };
    }
    let (columns, rows) = match mode.flow() {
        Flow::Rows => (1, item_count),
        Flow::Horizontal => {
            let columns = fit_count(viewport.x, cell.x);
            (columns, item_count.div_ceil(columns))
        }
        Flow::Vertical => {
            let rows = fit_count(viewport.y, cell.y);
            (item_count.div_ceil(rows), rows)
        }
    };
    GridMetrics {
        mode,
        columns,
        rows,
        cell,
    }
}

impl GridMetrics {
    /// 콘텐츠 전체 크기 — 스크롤 막대의 범위가 이 값에서 나온다
    pub fn content_size(&self) -> egui::Vec2 {
        egui::vec2(
            span(self.columns, self.cell.x),
            span(self.rows, self.cell.y),
        )
    }

    /// `index`번째 항목이 놓일 자리 (원점 기준 상대 좌표).
    /// 범위를 넘는 인덱스도 계산은 되지만 호출부가 항목 수로 걸러야 한다
    pub fn item_rect(&self, index: usize) -> egui::Rect {
        let (column, row) = match self.mode.flow() {
            // 위→아래로 채운 뒤 오른쪽 열로 넘어간다
            Flow::Vertical => (index / self.rows.max(1), index % self.rows.max(1)),
            // 왼→오른쪽으로 채운 뒤 다음 줄로 넘어간다
            Flow::Horizontal | Flow::Rows => {
                (index % self.columns.max(1), index / self.columns.max(1))
            }
        };
        let min = egui::pos2(
            column as f32 * (self.cell.x + GRID_SPACING),
            row as f32 * (self.cell.y + GRID_SPACING),
        );
        egui::Rect::from_min_size(min, self.cell)
    }

    /// 세로 스크롤 위치로부터 그려야 할 인덱스 범위 (가상 스크롤).
    ///
    /// `Vertical` 흐름(목록)은 가로로 늘어나므로 세로 범위로는 거를 것이 없어 전 범위를
    /// 돌려준다 — **실제 컷은 호출부가 `is_rect_visible`로 한다**(`ui::list_grid`).
    /// 여기서 가로까지 계산하려면 스크롤 오프셋을 알아야 하는데, 그것은 그리는 쪽만 안다
    pub fn visible_range(
        &self,
        viewport_top: f32,
        viewport_bottom: f32,
        item_count: usize,
    ) -> std::ops::Range<usize> {
        if item_count == 0 || self.rows == 0 {
            return 0..0;
        }
        match self.mode.flow() {
            Flow::Vertical => 0..item_count,
            Flow::Horizontal | Flow::Rows => {
                let pitch = self.cell.y + GRID_SPACING;
                let first_row = (viewport_top / pitch).floor().max(0.0) as usize;
                let last_row = (viewport_bottom / pitch).ceil() as usize + 1;
                let first = first_row.saturating_mul(self.columns.max(1));
                let last = last_row.saturating_mul(self.columns.max(1)).min(item_count);
                first.min(item_count)..last
            }
        }
    }
}
