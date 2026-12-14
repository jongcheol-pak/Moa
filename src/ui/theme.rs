/// 팝업 메뉴 프레임의 모서리 반경 — 컨텍스트 메뉴·드롭다운이 모두 이 값을 쓴다.
///
/// **정본을 여기 둔 이유**: 종전에는 메뉴마다 `Frame::menu`에 `.corner_radius(0)`을
/// 덧붙이거나 붙이지 않아, 같은 우클릭 메뉴인데 원격 목록은 각지고 설정 메뉴는 둥글었다
/// (2026-08-19 사용자 보고). `apply_dark`가 이 값을 egui 스타일에 세우면
/// `Frame::menu`가 그것을 읽으므로 각 메뉴는 아무것도 적지 않아도 같은 모양이 된다.
/// 대화 팝업(`ui::dialog`)의 12px과는 별개다 — 그쪽은 버튼 줄을 낀 모달이라 부품이 다르다.
///
/// **이것은 프레임(팝업 껍데기)의 모서리이고, 그 안의 한 줄은 아래 `MENU_ITEM_*`이 정한다**
/// — 부품이 둘이라 값도 둘이다(껍데기 6px / 항목 4px)
pub const MENU_CORNER_RADIUS: u8 = 6;

/// 팝업 메뉴 프레임의 테두리 두께.
///
/// 세 메뉴(원격 목록·트리 즐겨찾기·컨텍스트 메뉴)가 `Frame::menu`의 테두리를 이 값으로
/// 덮어쓰고, **화면 밖 보정(`ui::menu::menu_frame_pad`)도 같은 값을 읽는다** — 그리는 값과
/// 재는 값이 갈리면 메뉴가 화면 끝에서 잘린다
pub const MENU_FRAME_STROKE: f32 = 1.0;

// ── 메뉴 한 줄의 시각 토큰 (2026-08-20 사용자 요청) ──
//
// 종전에는 같은 뜻의 값이 파일마다 다시 정의돼 있어 메뉴마다 모습이 갈렸다 — 우클릭 메뉴는
// hover가 각지고(0px), 설정·사이드바 메뉴는 문구가 하이라이트 끝에 붙고(좌우 2px), 행 높이도
// 18·26·28로 흩어져 설정 메뉴만 작아 보였다. 값의 정본을 여기 하나로 모으고, 각 메뉴는
// `menu_style`을 거치거나(egui 버튼 경로) `widgets::menu_row`를 쓴다(직접 그리는 경로).
//
// 글자 크기는 토큰으로 두지 않는다 — 이미 전 메뉴가 egui 기본 13px로 같고, 여기서 따로
// 정하면 메뉴만 앱의 다른 화면과 다른 크기를 갖게 된다(`ui::dialog`가 버튼 글꼴을 정하지
// 않는 것과 같은 이유)

/// 메뉴 한 줄의 높이 — `menu_style`이 `interact_size.y`로 세우고, 직접 그리는 쪽은 이 값으로 자리를 잡는다
pub const MENU_ITEM_HEIGHT: f32 = 28.0;
/// 메뉴 한 줄의 좌우 여백 — 글자가 hover 하이라이트 끝에 붙지 않게 띄운다
pub const MENU_ITEM_PAD_X: f32 = 12.0;
/// 메뉴 한 줄의 hover 하이라이트 모서리 — 프레임(위 6px)보다 덜 둥글다
pub const MENU_ITEM_CORNER_RADIUS: u8 = 4;

/// 고른 글꼴이 없거나 읽히지 않을 때 쓰는 한글 글꼴 (FR-48)
pub const FALLBACK_FONT: &str = "Malgun Gothic";

/// 화면 글꼴 이름 — 고른 글꼴이 이 PC에서 읽히면 그것, 아니면 맑은 고딕 (FR-48).
/// 설정 값은 건드리지 않는다 — 글꼴을 다시 설치하면 되살아나야 한다
pub fn ui_font_family(selected: Option<&str>) -> String {
    selected
        .filter(|name| crate::app::fonts::load_font(name).is_some())
        .unwrap_or(FALLBACK_FONT)
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 고른_글꼴이_없으면_맑은_고딕이다() {
        assert_eq!(ui_font_family(None), FALLBACK_FONT);
        assert_eq!(
            ui_font_family(Some("이 PC에 없는 글꼴 이름")),
            FALLBACK_FONT
        );
    }

    #[test]
    fn 설치된_글꼴을_고르면_그_글꼴이다() {
        assert_eq!(ui_font_family(Some("Malgun Gothic")), "Malgun Gothic");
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

    /// `Frame::menu(...)`로 시작하는 체인 안에서 `.corner_radius(`를 부르는가.
    ///
    /// 같은 파일에 메뉴가 아닌 프레임(대화 셸 등)이 함께 있을 수 있어 파일 전체를
    /// 훑지 않고 **그 호출에서 이어지는 구간만** 본다. 체인은 `.show(`에서 끝난다
    fn menu_frame_sets_corner(source: &str) -> bool {
        let mut rest = source;
        while let Some(at) = rest.find("Frame::menu(") {
            let tail = &rest[at..];
            let end = tail.find(".show(").unwrap_or(tail.len());
            if tail[..end].contains(".corner_radius(") {
                return true;
            }
            rest = &tail[end.min(tail.len())..];
            // 진행이 없으면(찾은 자리가 끝) 무한히 돌지 않도록 끊는다
            if rest.is_empty() {
                break;
            }
        }
        false
    }

    #[test]
    fn 팝업_메뉴는_모서리를_따로_적지_않는다() {
        // 규약: 메뉴 모서리의 정본은 `theme::MENU_CORNER_RADIUS` 하나이고, 각 메뉴는
        // `Frame::menu`가 읽어 가게 둔다. 문서로만 두면 다음 작업자가 다시 `.corner_radius(0)`을
        // 붙여도 아무것도 걸리지 않아, 같은 우클릭 메뉴인데 어떤 것은 각지고 어떤 것은
        // 둥근 상태로 되돌아간다 (2026-08-19 사용자 보고가 그 상태였다)
        let ui_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui");
        let mut sources = Vec::new();
        ui_sources(&ui_dir, &mut sources);
        assert!(!sources.is_empty(), "ui 소스를 하나도 읽지 못했다");

        // 이 파일은 규약을 설명하느라 그 문자열을 주석에 담는다. **경로 전체로 견준다** —
        // 이름만 보면 하위 폴더에 같은 이름이 생겼을 때 그 파일까지 조용히 빠진다
        let self_path = ui_dir.join("theme.rs");
        let mut 발견 = Vec::new();
        for path in sources {
            if path == self_path
                || path == ui_dir.join("theme").join("egui_view.rs")
                || path.components().any(|part| part.as_os_str() == "tests")
            {
                continue;
            }
            let source = std::fs::read_to_string(&path).expect("소스를 읽지 못했다");
            // **값을 가리지 않고 잡는다** — `.corner_radius(0)`만 찾으면 `.corner_radius(2)`나
            // `.corner_radius(CornerRadius::ZERO)`로 적은 곳이 규약을 어긴 채 통과한다.
            // 메뉴 프레임을 만드는 자리에서는 모서리를 **아예 적지 않는 것**이 규약이다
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

    /// 검사 대상이 되는 부분만 남긴 소스 — 주석 줄과 **시험 모듈**을 걷어낸다.
    ///
    /// 주석에 팝업 구문 이름(`Popup::menu`·`SubMenuButton` 등)을 적은 파일이 있으면, 이것이
    /// 없으면 그 파일의 팝업 수가 부풀어 거짓 실패한다.
    ///
    /// **시험 모듈을 빼는 이유**: 시험이 부르는 `menu_style`이 호출 수에 얹히면 그만큼
    /// 여유가 생겨, 그 파일에 팝업을 하나 더 만들며 규약을 빠뜨려도 검사가 통과한다
    /// (`titlebar.rs`가 실제로 생산 1 + 시험 1이었다)
    fn code_only(source: &str) -> String {
        let 본문 = source.split("#[cfg(test)]").next().unwrap_or(source);
        본문
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// 이 파일이 여는 팝업 목록의 수.
    ///
    /// `Frame::menu(`는 팝업을 여는 것이 아니라 **그 껍데기 모양을 적는 것**이라, 같은 파일에
    /// 팝업을 여는 구문이 있으면 그 팝업의 프레임을 지정한 것으로 보고 따로 세지 않는다
    /// (`widgets.rs`의 드롭다운이 그 형태다). **컨텍스트 메뉴도 함께 본다** — `Popup::menu(`만
    /// 보면 우클릭 메뉴에 프레임을 지정한 파일이 이중으로 세어져 거짓 실패한다
    fn menu_openers(source: &str) -> usize {
        let code = code_only(source);
        let popup = code.matches("Popup::menu(").count();
        let context =
            code.matches("Popup::context_menu(").count() + code.matches(".context_menu(").count();
        // 하위 메뉴는 부모 스타일을 잇지 않는 별도 `Area`라 자체 호출이 필요하다
        // egui의 `ui.menu_button(`도 함께 본다 — 지금 이 레포에 쓰는 곳은 없지만, 규약이
        // 지키려는 것은 **앞으로 만들 메뉴**라 진입 API가 늘 때마다 사각이 생기면 뜻이 없다.
        // 점을 붙여 좁히는 이유: 그냥 `menu_button(`으로 찾으면 이 레포의 함수 이름
        // (`show_menu_button`)까지 잡혀 거짓 실패한다(실측)
        let submenu = code.matches("SubMenuButton").count() + code.matches(".menu_button(").count();
        let frame = if popup + context > 0 {
            0
        } else {
            code.matches("Frame::menu(").count()
        };
        popup + context + submenu + frame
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
