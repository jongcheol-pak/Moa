//! GPUI(gpui-component) UI 계층 — 화면 구성·입력 처리 전부.
//!
//! 이 모듈은 `app`(레이아웃 트리·워크스페이스·세션)·`panel`(탭 모델·히스토리·정렬)의
//! 순수 로직과 `fs`(열거·감시·아이콘·셸)를 조립해 그린다. 단방향이며 하위 모듈은 `ui`를 모른다.
#[allow(dead_code)]
pub mod about_dialog;
pub mod address_bar;
pub mod app;
pub mod app_icon;
pub mod bulk_rename_dialog;
pub mod dialog;
#[allow(dead_code)]
pub mod dock;
pub mod drag_preview;
pub mod file_list;
#[allow(dead_code)]
pub mod font_scan;
pub mod geom;
pub mod icon;
pub mod icon_tex;
#[allow(dead_code)]
pub mod license_dialog;
pub mod list_common;
pub mod list_details;
pub mod list_grid;
#[allow(dead_code)]
pub mod log_panel;
pub mod menu;
pub mod palette;
pub mod panel;
pub mod preview;
#[allow(dead_code)]
pub mod queue_panel;
#[allow(dead_code)]
pub mod remote_menu;
#[allow(dead_code)]
pub mod remote_states;
pub mod repaint;
pub mod session;
#[allow(dead_code)]
pub mod settings_dialog;
pub mod shell_context_menu;
pub mod shell_host;
pub mod sidebar;
#[allow(dead_code)]
pub mod site_manager;
pub mod splitter;
pub mod status_bar;
pub mod tabs;
pub mod theme;
pub mod titlebar;
#[allow(dead_code)]
pub mod toast;
pub mod tray;
pub mod tree;
pub mod view;
pub mod view_mode;
pub mod widgets;
pub mod window;
pub mod window_start;

#[cfg(test)]
mod tests {
    /// 검사 대상이 되는 부분만 남긴 소스 — 주석 줄과 **시험 모듈**을 걷어낸다.
    /// 시험이 적은 문자열이 얹히면 규약을 어긴 생산 코드가 가려진다
    fn 생산_코드만(source: &str) -> String {
        let 본문 = match source.find("#[cfg(test)]") {
            Some(at) => &source[..at],
            None => source,
        };
        본문
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join(
                "
",
            )
    }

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

    fn 짝_없는_더블클릭(source: &str) -> bool {
        let code = 생산_코드만(source).replace(' ', "");
        code.contains("click_count()==2") || code.contains("click_count==2")
    }

    #[test]
    fn 더블클릭을_보는_곳은_트리플클릭도_함께_본다() {
        let ui_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui");
        let mut sources = Vec::new();
        ui_sources(&ui_dir, &mut sources);
        assert!(!sources.is_empty(), "ui 소스를 하나도 읽지 못했다");

        // 이 파일은 규약을 설명하느라 그 문자열을 코드에 담는다
        let self_path = ui_dir.join("mod.rs");
        let mut 발견 = Vec::new();
        for path in sources {
            if path == self_path {
                continue;
            }
            let source = std::fs::read_to_string(&path).expect("소스를 읽지 못했다");
            if 짝_없는_더블클릭(&source) {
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
            "트리플클릭을 함께 보지 않는 곳(앞선 클릭 뒤의 더블클릭이 죽는다): {발견:?}"
        );
    }

    fn 직접_쓴_메뉴_행(source: &str) -> bool {
        let code = 생산_코드만(source);
        ["PopupMenuItem::", ".menu(", ".menu_with_", ".menu_element("]
            .iter()
            .any(|needle| code.contains(needle))
    }

    fn 직접_쓴_대화(source: &str) -> bool {
        let code = 생산_코드만(source);
        let bare_new = code.match_indices("Dialog::new(").any(|(at, _)| {
            !code[..at]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric() || c == '_')
        });
        bare_new || code.contains("open_dialog(") || code.contains("gpui_component::dialog")
    }

    fn 규약_위반(skip: &str, detect: fn(&str) -> bool) -> Vec<String> {
        let ui_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui");
        let mut sources = Vec::new();
        ui_sources(&ui_dir, &mut sources);
        assert!(!sources.is_empty(), "ui 소스를 하나도 읽지 못했다");
        let skip = ui_dir.join(skip);
        sources
            .into_iter()
            .filter(|path| *path != skip && *path != ui_dir.join("mod.rs"))
            .filter(|path| detect(&std::fs::read_to_string(path).expect("소스를 읽지 못했다")))
            .map(|path| {
                path.strip_prefix(&ui_dir)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .into_owned()
            })
            .collect()
    }

    #[test]
    fn 팝업_메뉴_행은_공용_부품을_거친다() {
        let 발견 = 규약_위반("view/popup.rs", 직접_쓴_메뉴_행);
        assert!(
            발견.is_empty(),
            "view::popup 을 거치지 않고 메뉴 행을 직접 만든 곳: {발견:?}"
        );
    }

    #[test]
    fn 모달_대화는_공용_셸을_거친다() {
        let 발견 = 규약_위반("dialog.rs", 직접_쓴_대화);
        assert!(
            발견.is_empty(),
            "ui::dialog 셸을 거치지 않고 대화를 직접 띄운 곳: {발견:?}"
        );
    }

    #[test]
    fn 검사기는_직접_쓴_메뉴를_찾는다() {
        assert!(직접_쓴_메뉴_행(
            "menu.item(PopupMenuItem::new(\"x\"))"
        ));
        assert!(직접_쓴_메뉴_행("menu.menu(\"열기\", Box::new(Open))"));
        assert!(직접_쓴_메뉴_행(
            "menu.menu_with_check(\"보기\", true, action)"
        ));
        assert!(!직접_쓴_메뉴_행(
            "menu.item(menu_item(key, label, \"\", true, f))"
        ));
        assert!(!직접_쓴_메뉴_행(
            "// PopupMenuItem::new 는 popup 만 쓴다"
        ));
        assert!(직접_쓴_대화(
            "window.open_dialog(cx, |dialog, _, _| dialog)"
        ));
        assert!(직접_쓴_대화("let d = Dialog::new(window, cx);"));
        assert!(!직접_쓴_대화(
            "settings_dialog: SettingsDialog::new(),"
        ));
        assert!(!직접_쓴_대화(
            "crate::ui::dialog::modal(dialog, body, on, cx)"
        ));
    }

    #[test]
    fn 검사기는_짝의_유무를_가른다() {
        // 검사기 자신을 시험한다 — 늘 거짓을 돌려주면 위 시험이 아무것도 보증하지 못한다
        assert!(짝_없는_더블클릭("if event.click_count() == 2 {"));
        assert!(!짝_없는_더블클릭("if event.click_count() >= 2 {"));
        // 주석에 적힌 것은 세지 않는다
        assert!(!짝_없는_더블클릭(
            "// `click_count() == 2`는 세 번째 클릭을 놓친다"
        ));
    }
}
