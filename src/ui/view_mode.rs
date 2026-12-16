/// 파일 목록을 그리는 방식 (FR-23) — Windows 탐색기의 보기 메뉴와 같은 8종
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ViewMode {
    ExtraLargeIcons,
    LargeIcons,
    MediumIcons,
    SmallIcons,
    List,
    /// 이름·크기·종류·수정한 날짜 4열 (FR-4) — 기본값
    #[default]
    Details,
    Tiles,
    Content,
}

/// 항목이 채워지는 방향
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    /// 왼→오른쪽으로 채우고 넘치면 다음 줄 (아이콘 4종·타일)
    Horizontal,
    /// 위→아래로 채우고 넘치면 오른쪽 열 (목록)
    Vertical,
    /// 한 줄에 하나, 폭 전체 (자세히·내용)
    Rows,
}

/// 격자 간격 — 가로세로 모두 이만큼 띄운다 (plan 시각 속성 표)
pub const GRID_SPACING: f32 = 8.0;
/// 격자에서 이름이 차지할 최대 줄 수 (plan 시각 속성 표)
pub const GRID_NAME_ROWS: usize = 2;

impl ViewMode {
    /// 메뉴에 보이는 순서 — plan `### 참조 정합 인벤토리 — '보기' 하위 메뉴` 8행 그대로
    pub const ALL: [ViewMode; 8] = [
        ViewMode::ExtraLargeIcons,
        ViewMode::LargeIcons,
        ViewMode::MediumIcons,
        ViewMode::SmallIcons,
        ViewMode::List,
        ViewMode::Details,
        ViewMode::Tiles,
        ViewMode::Content,
    ];

    /// 메뉴에 표시할 문구 (인벤토리 표 원문)
    pub fn label(self) -> &'static str {
        match self {
            ViewMode::ExtraLargeIcons => crate::i18n::view_extra_large_icons(),
            ViewMode::LargeIcons => crate::i18n::view_large_icons(),
            ViewMode::MediumIcons => crate::i18n::view_medium_icons(),
            ViewMode::SmallIcons => crate::i18n::view_small_icons(),
            ViewMode::List => crate::i18n::view_list(),
            ViewMode::Details => crate::i18n::view_details(),
            ViewMode::Tiles => crate::i18n::view_tiles(),
            ViewMode::Content => crate::i18n::view_content(),
        }
    }

    pub fn step(self, larger: bool) -> ViewMode {
        let Some(at) = Self::ALL.iter().position(|mode| *mode == self) else {
            return self;
        };
        let next = if larger {
            at.saturating_sub(1)
        } else {
            (at + 1).min(Self::ALL.len() - 1)
        };
        Self::ALL[next]
    }

    pub fn icon(self) -> crate::ui::icon::Icon {
        use crate::ui::icon::Icon;
        match self {
            ViewMode::ExtraLargeIcons => Icon::Square,
            ViewMode::LargeIcons => Icon::Image,
            ViewMode::MediumIcons => Icon::GridFour,
            ViewMode::SmallIcons => Icon::GridNine,
            ViewMode::List => Icon::ListBullets,
            ViewMode::Details => Icon::Table,
            ViewMode::Tiles => Icon::SquaresFour,
            ViewMode::Content => Icon::Rows,
        }
    }

    /// 세션에 저장할 키 — **variant 이름과 따로 둔다**.
    /// serde derive를 쓰면 나중에 variant 이름만 바꿔도 저장 파일이 못 읽히게 된다
    pub fn as_key(self) -> &'static str {
        match self {
            ViewMode::ExtraLargeIcons => "extra_large_icons",
            ViewMode::LargeIcons => "large_icons",
            ViewMode::MediumIcons => "medium_icons",
            ViewMode::SmallIcons => "small_icons",
            ViewMode::List => "list",
            ViewMode::Details => "details",
            ViewMode::Tiles => "tiles",
            ViewMode::Content => "content",
        }
    }

    /// 저장된 키로 되살린다. 모르는 키는 기본값(자세히)으로 — 설정 파일이 손상되거나
    /// 옛 버전이 쓰던 키가 남아 있어도 목록이 안 그려지는 상태로 시작하지 않게 한다
    pub fn from_key(key: &str) -> ViewMode {
        ViewMode::ALL
            .into_iter()
            .find(|mode| mode.as_key() == key)
            .unwrap_or_default()
    }

    /// 항목 아이콘의 한 변 (px) — 인벤토리 표의 아이콘 크기
    pub fn icon_px(self) -> f32 {
        match self {
            ViewMode::ExtraLargeIcons => 256.0,
            ViewMode::LargeIcons => 96.0,
            ViewMode::MediumIcons => 48.0,
            ViewMode::Tiles => 48.0,
            ViewMode::Content => 32.0,
            ViewMode::SmallIcons | ViewMode::List | ViewMode::Details => 16.0,
        }
    }

    /// 항목이 채워지는 방향
    pub fn flow(self) -> Flow {
        match self {
            ViewMode::ExtraLargeIcons
            | ViewMode::LargeIcons
            | ViewMode::MediumIcons
            | ViewMode::SmallIcons
            | ViewMode::Tiles => Flow::Horizontal,
            ViewMode::List => Flow::Vertical,
            ViewMode::Details | ViewMode::Content => Flow::Rows,
        }
    }

    /// 항목 하나가 차지하는 칸 크기 (plan 시각 속성 표).
    /// `Rows` 흐름(자세히·내용)의 가로값은 뜻이 없다 — 폭 전체를 쓰므로 높이만 유효하다
    pub fn cell_size(self) -> crate::ui::geom::Point {
        let (x, y) = match self {
            ViewMode::ExtraLargeIcons => (280.0, 320.0),
            ViewMode::LargeIcons => (120.0, 150.0),
            ViewMode::MediumIcons => (76.0, 100.0),
            ViewMode::Tiles => (220.0, 64.0),
            ViewMode::SmallIcons | ViewMode::List => (200.0, 20.0),
            ViewMode::Content => (0.0, 48.0),
            ViewMode::Details => (0.0, 20.0),
        };
        crate::ui::geom::Point { x, y }
    }

    /// 이 모드가 자세히 보기인가 — 열·머리글이 있는 유일한 모드다
    pub fn is_details(self) -> bool {
        self == ViewMode::Details
    }

    pub fn uses_rows(self) -> bool {
        matches!(self, ViewMode::Details | ViewMode::Content)
    }

    /// 실제 썸네일을 보이는 모드인가 (FR-24).
    ///
    /// 자세히·목록은 16px 형식 아이콘을 유지한다 — 그 크기에서는 미리보기가 알아볼 수 없고,
    /// 파일마다 디스크를 읽는 비용만 남는다
    pub fn uses_thumbnails(self) -> bool {
        !matches!(self, ViewMode::Details | ViewMode::List)
    }
}

const WHEEL_NOTCH_PX: f32 = 50.0;

#[derive(Debug, Default)]
pub struct WheelSteps {
    lines: f32,
    pixels: f32,
}

impl WheelSteps {
    pub fn feed_lines(&mut self, lines: f32) -> i32 {
        self.lines = if lines.abs() >= 1.0 {
            lines
        } else {
            self.lines + lines
        };
        Self::take(&mut self.lines, 1.0)
    }

    pub fn feed_pixels(&mut self, pixels: f32) -> i32 {
        self.pixels += pixels;
        Self::take(&mut self.pixels, WHEEL_NOTCH_PX)
    }

    fn take(acc: &mut f32, threshold: f32) -> i32 {
        if acc.abs() < threshold {
            return 0;
        }
        let step = acc.signum() as i32;
        *acc = 0.0;
        step
    }
}

/// `available` 안에 `size`짜리 칸이 몇 개 들어가는가 — 칸 사이 간격을 감안한다.
///
/// **최소 1을 보장한다** — 0을 돌려주면 호출부가 그것으로 나누다 죽고, 칸이 뷰포트보다
/// 커도 한 칸은 그려서 스크롤로 볼 수 있어야 한다
pub(crate) fn fit_count(available: f32, size: f32) -> usize {
    // NaN·무한대·0 이하는 전부 여기서 걸러진다 — 아래 나눗셈이 뜻 없는 값을 내지 않게 한다
    if !size.is_finite() || size <= 0.0 || !available.is_finite() {
        return 1;
    }
    // n개가 들어가려면 n*size + (n-1)*spacing <= available
    let usable = available + GRID_SPACING;
    let each = size + GRID_SPACING;
    let count = (usable / each).floor();
    if count.is_finite() && count >= 1.0 {
        count as usize
    } else {
        1
    }
}

/// 칸 `count`개가 차지하는 길이 (사이 간격 포함)
pub(crate) fn span(count: usize, size: f32) -> f32 {
    if count == 0 {
        return 0.0;
    }
    count as f32 * size + (count - 1) as f32 * GRID_SPACING
}

pub(crate) fn per_line(mode: ViewMode, width: f32, height: f32) -> usize {
    let cell = mode.cell_size();
    if mode.uses_rows() {
        1
    } else if mode.flow() == Flow::Vertical {
        fit_count(height, cell.y)
    } else {
        fit_count(width, cell.x)
    }
}

pub(crate) fn line_count(len: usize, per_line: usize) -> usize {
    len.div_ceil(per_line.max(1))
}

pub(crate) fn line_items(line: usize, per_line: usize, len: usize) -> std::ops::Range<usize> {
    let start = (line * per_line).min(len);
    start..(start + per_line).min(len)
}

pub(crate) fn visible_lines(
    scroll: f32,
    viewport: f32,
    pitch: f32,
    count: usize,
) -> std::ops::Range<usize> {
    let pitch = pitch.max(1.0);
    let first = ((scroll / pitch).floor().max(0.0) as usize).min(count);
    let shown = ((viewport / pitch).ceil() as usize + 1).min(count - first);
    first..first + shown
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [ViewMode; 8] = [
        ViewMode::ExtraLargeIcons,
        ViewMode::LargeIcons,
        ViewMode::MediumIcons,
        ViewMode::SmallIcons,
        ViewMode::List,
        ViewMode::Details,
        ViewMode::Tiles,
        ViewMode::Content,
    ];

    #[test]
    fn 아이콘_격자는_가로로_채운_뒤_다음_줄로_넘어간다() {
        let cell = ViewMode::MediumIcons.cell_size();
        let width = span(4, cell.x) + 1.0;
        let per = per_line(ViewMode::MediumIcons, width, 10_000.0);
        assert_eq!(per, 4, "한 줄에 네 칸이 들어간다");
        assert_eq!(line_items(0, per, 10), 0..4);
        assert_eq!(
            line_items(1, per, 10),
            4..8,
            "다섯째 항목은 둘째 줄 첫 칸이다"
        );
        assert_eq!(line_items(2, per, 10), 8..10);
    }

    #[test]
    fn 목록은_세로로_채운_뒤_오른쪽_열로_넘어간다() {
        let cell = ViewMode::List.cell_size();
        let height = span(5, cell.y) + 1.0;
        let per = per_line(ViewMode::List, 10_000.0, height);
        assert_eq!(
            per, 5,
            "한 열에 다섯 줄이 들어간다 — 폭이 아니라 높이로 정한다"
        );
        assert_eq!(line_items(0, per, 12), 0..5, "첫 열이 위에서 아래로 찬다");
        assert_eq!(line_items(1, per, 12), 5..10);
        assert_eq!(line_count(12, per), 3);
    }

    #[test]
    fn 열_수는_뷰포트_폭에_맞춰_정해진다() {
        let cell = ViewMode::LargeIcons.cell_size();
        let narrow = per_line(ViewMode::LargeIcons, span(2, cell.x), 10_000.0);
        let wide = per_line(ViewMode::LargeIcons, span(6, cell.x), 10_000.0);
        assert_eq!((narrow, wide), (2, 6));
    }

    #[test]
    fn 폭이_한_칸보다_좁아도_한_열은_그린다() {
        for mode in ALL {
            assert_eq!(per_line(mode, 1.0, 1.0), 1, "{mode:?}");
        }
    }

    #[test]
    fn 자세히와_내용은_한_줄에_하나씩이다() {
        for mode in [ViewMode::Details, ViewMode::Content] {
            assert_eq!(per_line(mode, 10_000.0, 10_000.0), 1, "{mode:?}");
        }
    }

    #[test]
    fn 항목이_없으면_어느_흐름이든_빈_격자다() {
        for mode in ALL {
            let per = per_line(mode, 800.0, 600.0);
            assert_eq!(line_count(0, per), 0, "{mode:?}");
        }
    }

    #[test]
    fn 보이는_범위만_돌려준다() {
        assert_eq!(visible_lines(0.0, 300.0, 100.0, 50), 0..4);
    }

    #[test]
    fn 스크롤을_내리면_범위도_내려간다() {
        assert_eq!(visible_lines(1_000.0, 300.0, 100.0, 50), 10..14);
        assert_eq!(visible_lines(1_050.0, 300.0, 100.0, 50), 10..14);
    }

    #[test]
    fn 범위는_항목_수를_넘지_않는다() {
        assert_eq!(visible_lines(4_800.0, 300.0, 100.0, 50), 48..50);
        assert_eq!(visible_lines(99_999.0, 300.0, 100.0, 50), 50..50);
        assert_eq!(visible_lines(-50.0, 300.0, 100.0, 2), 0..2);
    }

    #[test]
    fn 칸은_서로_겹치지_않고_콘텐츠_크기는_칸과_간격의_합이다() {
        let size = 76.0;
        assert_eq!(span(0, size), 0.0);
        assert_eq!(span(3, size), 3.0 * size + 2.0 * GRID_SPACING);
        for count in 1..10 {
            assert!(
                span(count, size) + GRID_SPACING <= count as f32 * (size + GRID_SPACING),
                "{count} 칸 뒤의 칸이 앞 칸과 겹친다"
            );
        }
    }

    #[test]
    fn 여덟_모드가_모두_들어_있다() {
        // 인벤토리 표 8행과 1:1 — 하나라도 빠지면 메뉴에서 고를 수 없다.
        // 문구는 카탈로그가 정하므로 언어를 고정하고 **원문**과 견준다
        let _guard =
            crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);

        assert_eq!(ViewMode::ALL.len(), 8);
        let labels: Vec<&str> = ViewMode::ALL.iter().map(|m| m.label()).collect();
        assert_eq!(
            labels,
            [
                "아주 큰 아이콘",
                "큰 아이콘",
                "보통 아이콘",
                "작은 아이콘",
                "목록",
                "자세히",
                "타일",
                "내용",
            ]
        );
    }

    #[test]
    fn 기본값은_자세히다() {
        assert_eq!(ViewMode::default(), ViewMode::Details);
        assert!(ViewMode::default().is_details());
    }

    #[test]
    fn 저장_키는_왕복한다() {
        for mode in ViewMode::ALL {
            assert_eq!(
                ViewMode::from_key(mode.as_key()),
                mode,
                "{mode:?} 왕복 실패"
            );
        }
    }

    #[test]
    fn 저장_키는_서로_겹치지_않는다() {
        // 겹치면 복원 시 다른 모드로 되살아난다
        let mut keys: Vec<&str> = ViewMode::ALL.iter().map(|m| m.as_key()).collect();
        keys.sort_unstable();
        let before = keys.len();
        keys.dedup();
        assert_eq!(keys.len(), before);
    }

    #[test]
    fn 모르는_키는_자세히로_돌아간다() {
        assert_eq!(ViewMode::from_key(""), ViewMode::Details);
        assert_eq!(ViewMode::from_key("없는_모드"), ViewMode::Details);
        assert_eq!(ViewMode::from_key("Details"), ViewMode::Details);
    }

    #[test]
    fn 보기_모드마다_쓸_아이콘_단계가_정해진다() {
        // 모드의 아이콘 크기와 시스템 이미지 리스트 단계를 잇는 계약이다 —
        // 어긋나면 모드를 바꿔도 아이콘 크기가 그대로다.
        // (이 대조는 상위 계층인 `ui`에 둔다 — `fs`는 `ui`를 모른다는 의존 방향 때문)
        use crate::fs::icons::IconSize;
        let mapping = [
            (ViewMode::Details, IconSize::Small),
            (ViewMode::List, IconSize::Small),
            (ViewMode::SmallIcons, IconSize::Small),
            (ViewMode::Content, IconSize::Large),
            (ViewMode::MediumIcons, IconSize::ExtraLarge),
            (ViewMode::Tiles, IconSize::ExtraLarge),
            (ViewMode::LargeIcons, IconSize::Jumbo),
            (ViewMode::ExtraLargeIcons, IconSize::Jumbo),
        ];
        for (mode, expected) in mapping {
            assert_eq!(
                IconSize::for_px(mode.icon_px()),
                expected,
                "{mode:?}({}px)",
                mode.icon_px()
            );
        }
    }

    #[test]
    fn 썸네일은_자세히와_목록을_뺀_모드에서만_쓴다() {
        // 16px 자리에 미리보기를 넣어도 알아볼 수 없고 디스크만 읽는다 (FR-24)
        assert!(!ViewMode::Details.uses_thumbnails());
        assert!(!ViewMode::List.uses_thumbnails());
        for mode in [
            ViewMode::ExtraLargeIcons,
            ViewMode::LargeIcons,
            ViewMode::MediumIcons,
            ViewMode::SmallIcons,
            ViewMode::Tiles,
            ViewMode::Content,
        ] {
            assert!(mode.uses_thumbnails(), "{mode:?}");
        }
    }

    #[test]
    fn 작은_아이콘과_목록은_흐름이_다르다() {
        // 사용자 요청 8번의 핵심 구분 — 둘 다 16px이지만 채우는 방향이 반대다
        assert_eq!(ViewMode::SmallIcons.flow(), Flow::Horizontal);
        assert_eq!(ViewMode::List.flow(), Flow::Vertical);
        assert_eq!(ViewMode::SmallIcons.icon_px(), ViewMode::List.icon_px());
    }

    #[test]
    fn 휠_한_칸은_메뉴_순서로_한_모드씩_넘기고_끝에서_멈춘다() {
        assert_eq!(ViewMode::Details.step(true), ViewMode::List);
        assert_eq!(ViewMode::Details.step(false), ViewMode::Tiles);
        assert_eq!(
            ViewMode::ExtraLargeIcons.step(true),
            ViewMode::ExtraLargeIcons
        );
        assert_eq!(ViewMode::Content.step(false), ViewMode::Content);
        assert_eq!(ViewMode::LargeIcons.step(true), ViewMode::ExtraLargeIcons);
    }

    #[test]
    fn 휠_줄_단위는_노치마다_한_칸이고_조각은_모아서_넘긴다() {
        let mut wheel = WheelSteps::default();
        assert_eq!(wheel.feed_lines(3.0), 1);
        assert_eq!(wheel.feed_lines(-3.0), -1);
        assert_eq!(wheel.feed_lines(0.4), 0);
        assert_eq!(wheel.feed_lines(0.4), 0);
        assert_eq!(wheel.feed_lines(0.4), 1);
    }

    #[test]
    fn 휠_픽셀_단위는_한_노치_분량이_쌓여야_넘긴다() {
        let mut wheel = WheelSteps::default();
        assert_eq!(wheel.feed_pixels(20.0), 0);
        assert_eq!(wheel.feed_pixels(20.0), 0);
        assert_eq!(wheel.feed_pixels(20.0), 1);
        assert_eq!(wheel.feed_pixels(-70.0), -1);
    }

    #[test]
    fn 여덟_모드의_아이콘은_서로_다르다() {
        let icons: std::collections::HashSet<_> = ALL.iter().map(|mode| mode.icon()).collect();
        assert_eq!(icons.len(), 8, "같은 아이콘을 쓰는 모드가 있다");
    }
}
