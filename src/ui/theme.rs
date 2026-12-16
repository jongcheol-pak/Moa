/// 팝업 메뉴 프레임의 모서리 반경 — 컨텍스트 메뉴·드롭다운이 모두 이 값을 쓴다.
/// 대화 팝업(`ui::dialog`)의 12px과는 별개다 — 그쪽은 버튼 줄을 낀 모달이라 부품이 다르다.
///
/// **이것은 프레임(팝업 껍데기)의 모서리이고, 그 안의 한 줄은 아래 `MENU_ITEM_*`이 정한다**
/// — 부품이 둘이라 값도 둘이다(껍데기 6px / 항목 4px)
pub const MENU_CORNER_RADIUS: u8 = 6;

/// 팝업 메뉴 프레임의 테두리 두께.
pub const MENU_FRAME_STROKE: f32 = 1.0;

// ── 메뉴 한 줄의 시각 토큰 (2026-08-20 사용자 요청) ──

/// 메뉴 한 줄의 높이
pub const MENU_ITEM_HEIGHT: f32 = 28.0;
/// 메뉴 한 줄의 좌우 여백 — 글자가 hover 하이라이트 끝에 붙지 않게 띄운다
pub const MENU_ITEM_PAD_X: f32 = 12.0;
/// 메뉴 한 줄의 hover 하이라이트 모서리 — 프레임(위 6px)보다 덜 둥글다
pub const MENU_ITEM_CORNER_RADIUS: u8 = 4;

/// 고른 글꼴이 없거나 읽히지 않을 때 쓰는 한글 글꼴 (FR-48)
pub const FALLBACK_FONT: &str = "Malgun Gothic";

const MISSING_FONT_PROBE: &str = "moa:missing-font-probe";

pub fn selected_row_background(hover: gpui::Hsla) -> gpui::Hsla {
    gpui::Hsla {
        l: (hover.l + 0.1).min(1.0),
        ..hover
    }
}

pub fn font_installed(text: &gpui::TextSystem, name: &str) -> bool {
    text.resolve_font(&gpui::font(name)) != text.resolve_font(&gpui::font(MISSING_FONT_PROBE))
}

/// 화면 글꼴 이름 — 고른 글꼴이 이 PC에 있으면 그것, 아니면 맑은 고딕 (FR-48).
/// 설정 값은 건드리지 않는다 — 글꼴을 다시 설치하면 되살아나야 한다
pub fn ui_font_family(text: &gpui::TextSystem, selected: Option<&str>) -> String {
    selected
        .filter(|name| font_installed(text, name))
        .unwrap_or(FALLBACK_FONT)
        .to_owned()
}

#[cfg(test)]
pub(crate) fn real_text_system() -> gpui::TextSystem {
    gpui::TextSystem::new(gpui_platform::current_platform(false).text_system())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 선택_배경은_마우스를_올린_배경보다_뚜렷이_밝다() {
        let hover = gpui::hsla(0.6, 0.1, 0.15, 1.0);
        let selected = selected_row_background(hover);
        assert!(
            selected.l >= hover.l + 0.08,
            "선택 {} 이 hover {} 와 구분되지 않는다",
            selected.l,
            hover.l
        );
    }

    #[test]
    fn 고른_글꼴이_없으면_맑은_고딕이다() {
        let text = real_text_system();
        assert_eq!(ui_font_family(&text, None), FALLBACK_FONT);
        assert_eq!(
            ui_font_family(&text, Some("이 PC에 없는 글꼴 이름")),
            FALLBACK_FONT
        );
    }

    #[test]
    fn 설치된_글꼴을_고르면_그_글꼴이다() {
        let text = real_text_system();
        assert_eq!(ui_font_family(&text, Some("굴림")), "굴림");
        assert_eq!(ui_font_family(&text, Some("맑은 고딕")), "맑은 고딕");
    }

    #[test]
    fn 없는_이름은_설치된_글꼴이_아니다() {
        let text = real_text_system();
        assert!(font_installed(&text, "맑은 고딕"));
        assert!(font_installed(&text, "Malgun Gothic"));
        assert!(!font_installed(&text, "없는글꼴이름XYZ"));
    }

    /// `src/ui` 아래의 `.rs`를 하위 폴더까지 모아 온다.
    ///
    /// **비재귀로 훑으면 `ui/app/`·`ui/panel/` 같은 하위가 통째로 빠진다** — 이 시험이
    /// 먼저 그 함정을 피했고, 모달·아이콘 규약 시험도 2026-08-20에 같은 방식으로 맞췄다
    fn ui_sources(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("ui 디렉터리") {
            let path = entry.expect("항목").path();
            if path.is_dir() {
                ui_sources(&path, out);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                out.push(path);
            }
        }
    }

    fn menu_frame_sets_corner(source: &str) -> bool {
        source
            .split("#[cfg(test)]")
            .next()
            .unwrap_or(source)
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .any(|line| line.replace(' ', "").contains(".rounded(px("))
    }

    #[test]
    fn 팝업_메뉴는_모서리를_따로_적지_않는다() {
        let ui_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui");
        let mut sources = Vec::new();
        ui_sources(&ui_dir, &mut sources);
        assert!(!sources.is_empty(), "ui 소스를 하나도 읽지 못했다");

        // 이 파일은 규약을 설명하느라 그 문자열을 주석에 담는다. **경로 전체로 견준다** —
        // 이름만 보면 하위 폴더에 같은 이름이 생겼을 때 그 파일까지 조용히 빠진다
        let self_path = ui_dir.join("theme.rs");
        let mut 발견 = Vec::new();
        for path in sources {
            if path == self_path || path.components().any(|part| part.as_os_str() == "tests") {
                continue;
            }
            let source = std::fs::read_to_string(&path).expect("소스를 읽지 못했다");
            if menu_frame_sets_corner(&source) {
                발견.push(
                    path.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                );
            }
        }
        assert!(
            발견.is_empty(),
            "메뉴 모서리를 따로 적은 곳(테마의 공통 값을 쓰도록 지운다): {발견:?}"
        );
    }

    #[test]
    fn 모서리_검사기는_숫자_반경을_잡고_테마_반경은_넘긴다() {
        assert!(menu_frame_sets_corner("div().rounded(px(6.0))"));
        assert!(!menu_frame_sets_corner("div().rounded(theme.radius)"));
        assert!(!menu_frame_sets_corner("// .rounded(px(6.0))"));
    }

    #[test]
    fn 메뉴_항목_토큰은_정해진_값이다() {
        // 값이 바뀌면 화면의 모든 메뉴가 함께 바뀐다 — 정본이 여기 하나임을 이 시험이 못 박는다
        assert_eq!(MENU_ITEM_HEIGHT, 28.0);
        assert_eq!(MENU_ITEM_PAD_X, 12.0);
        assert_eq!(MENU_ITEM_CORNER_RADIUS, 4);
    }

    #[test]
    fn 메뉴_모서리는_대화_모서리와_다른_부품이다() {
        // 둘을 한 값으로 묶으면 한쪽을 바꿀 때 다른 쪽이 조용히 따라간다 —
        // 메뉴는 버튼 줄이 없는 얇은 팝업이라 대화(12px)보다 덜 둥글다
        assert_ne!(MENU_CORNER_RADIUS, crate::ui::dialog::CORNER_RADIUS);
    }
}
