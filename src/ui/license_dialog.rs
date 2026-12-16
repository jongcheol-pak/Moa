//! 오픈소스 라이선스 대화 (FR-57).
//!
//! 타이틀바 설정 메뉴의 `오픈소스 라이선스`가 연다. 왼쪽에 구성 요소 목록, 오른쪽에 고른
//! 것의 라이선스 전문을 두는 좌우 2단이며, 크기는 사이트 관리자와 같은 1080×680이다 —
//! 같은 창에서 뜨는 큰 대화가 서로 다른 크기면 판이 흔들려 보인다.
//!
//! 고지 자료는 `app::licenses`가 exe에 담긴 자산에서 읽는다(대화를 처음 열 때 한 번).
//! 이 모듈은 그리기만 하고 자료를 만들지 않는다.

/// 오픈소스 라이선스 대화 — 열림 상태와 고른 자리만 든다.
///
/// 자료를 자기 안에 복사하지 않는 이유: 자산은 `'static`이고 바뀌지 않아 사본이 필요 없다
#[derive(Debug, Default)]
pub struct LicenseDialog {
    open: bool,
    selected: usize,
}

impl LicenseDialog {
    pub fn new() -> LicenseDialog {
        LicenseDialog::default()
    }

    pub fn open(&mut self) {
        self.open = true;
        self.selected = 0;
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn close(&mut self) {
        self.open = false;
    }
}

/// 고른 자리를 목록 안으로 되돌린다 — 목록이 비었으면 0이다
fn clamp_selection(selected: usize, count: usize) -> usize {
    if count == 0 || selected < count {
        selected.min(count.saturating_sub(1))
    } else {
        0
    }
}

const DIALOG_WIDTH: f32 = 1080.0;
const BODY_HEIGHT: f32 = 520.0;
const LEFT_WIDTH: f32 = 320.0;
const ROW_HEIGHT: f32 = 24.0;
const TEXT_FONT_PX: f32 = 12.0;

impl LicenseDialog {
    pub fn select(&mut self, index: usize) {
        self.selected = index;
    }

    pub fn selected(&self) -> usize {
        self.selected
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LicenseEvent {
    Select(usize),
    Close,
}

pub type OnLicense = std::rc::Rc<dyn Fn(LicenseEvent, &mut gpui::Window, &mut gpui::App)>;

fn detail(
    data: &crate::app::licenses::LicenseData,
    selected: usize,
    cx: &gpui::App,
) -> gpui::AnyElement {
    use crate::i18n;
    use gpui::{
        InteractiveElement, IntoElement, ParentElement, Styled, div, prelude::FluentBuilder, px,
    };
    use gpui_component::ActiveTheme;
    let theme = cx.theme();
    let Some(entry) = data.crates.get(selected) else {
        return div().into_any_element();
    };
    let muted = theme.muted_foreground;
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .debug_selector(|| "license-detail-name".into())
                .text_base()
                .child(format!("{} {}", entry.name, entry.version)),
        )
        .child(div().text_color(muted).child(entry.spdx.clone()))
        .when(!entry.authors.is_empty(), |column| {
            column.child(div().text_color(muted).child(format!(
                "{}: {}",
                i18n::licenses_copyright(),
                entry.authors.join(", ")
            )))
        })
        .when(entry.bundled, |column| {
            column.child(div().text_color(muted).child(i18n::licenses_bundled_note()))
        })
        .when(entry.standard_text, |column| {
            column.child(
                div()
                    .text_color(muted)
                    .child(i18n::licenses_standard_note()),
            )
        })
        .children(
            entry
                .texts(data)
                .into_iter()
                .enumerate()
                .map(|(index, text)| {
                    div()
                        .debug_selector(move || format!("license-text-{index}"))
                        .mt_3()
                        .pt_2()
                        .border_t_1()
                        .border_color(theme.border)
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().child(text.spdx.clone()))
                        .child(
                            div()
                                .text_size(px(TEXT_FONT_PX))
                                .text_color(muted)
                                .child(text.body.clone()),
                        )
                }),
        )
        .into_any_element()
}

pub fn view(dialog: &LicenseDialog, on: OnLicense, cx: &gpui::App) -> gpui::AnyElement {
    use crate::i18n;
    use crate::ui::dialog::{ButtonSpec, Dialog, modal};
    use gpui::{
        InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div,
        prelude::FluentBuilder, px,
    };
    use gpui_component::ActiveTheme;
    use gpui_component::scroll::ScrollableElement as _;
    let data = crate::app::licenses::load();
    let selected = clamp_selection(dialog.selected, data.crates.len());
    let theme = cx.theme();
    let rows = data.crates.iter().enumerate().map(|(index, entry)| {
        let pick = on.clone();
        div()
            .id(gpui::ElementId::Name(format!("license-row-{index}").into()))
            .debug_selector(move || format!("license-row-{index}"))
            .h(px(ROW_HEIGHT))
            .px_2()
            .flex()
            .items_center()
            .gap_2()
            .rounded(theme.radius)
            .cursor_pointer()
            .hover(|row| row.bg(theme.list_hover))
            .when(index == selected, |row| {
                row.bg(theme.list_active)
                    .child(div().debug_selector(move || format!("license-row-{index}-selected")))
            })
            .child(div().truncate().child(entry.name.clone()))
            .child(
                div()
                    .text_color(theme.muted_foreground)
                    .child(entry.version.clone()),
            )
            .on_click(move |_, window, cx| pick(LicenseEvent::Select(index), window, cx))
    });
    let list = if data.crates.is_empty() {
        div()
            .flex_1()
            .flex()
            .items_center()
            .justify_center()
            .text_color(theme.muted_foreground)
            .child(i18n::licenses_unavailable())
            .into_any_element()
    } else {
        div()
            .debug_selector(|| "license-list".into())
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .id("license-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .p_1()
                    .children(rows),
            )
            .into_any_element()
    };
    let left = div()
        .w(px(LEFT_WIDTH))
        .h_full()
        .min_h_0()
        .flex_none()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_color(theme.muted_foreground)
                .child(i18n::licenses_intro()),
        )
        .child(
            div()
                .text_color(theme.muted_foreground)
                .child(i18n::dynamic::licenses_component_count(data.crates.len())),
        )
        .child(
            div()
                .mt_1()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .border_1()
                .border_color(theme.border)
                .bg(theme.secondary)
                .child(list),
        );
    let right = div()
        .debug_selector(|| "license-detail".into())
        .flex_1()
        .h_full()
        .min_h_0()
        .flex()
        .flex_col()
        .child(
            div()
                .id("license-detail")
                .flex_1()
                .min_h_0()
                .overflow_y_scrollbar()
                .child(detail(data, selected, cx)),
        );
    let body = div()
        .h(px(BODY_HEIGHT))
        .flex()
        .gap_5()
        .text_sm()
        .child(left)
        .child(right)
        .into_any_element();
    let buttons = [ButtonSpec::strong(i18n::close())];
    let close = on.clone();
    modal(
        Dialog {
            id: "licenses",
            title: i18n::titlebar_licenses().into(),
            width: DIALOG_WIDTH,
            buttons: &buttons,
        },
        body,
        std::rc::Rc::new(move |_, window, cx| close(LicenseEvent::Close, window, cx)),
        cx,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::licenses::CrateEntry;
    use crate::app::licenses::{LicenseData, LicenseText};

    fn 항목(name: &str, indices: Vec<usize>) -> CrateEntry {
        CrateEntry {
            name: name.into(),
            version: "1.0.0".into(),
            spdx: "MIT OR Apache-2.0".into(),
            authors: Vec::new(),
            text_indices: indices,
            standard_text: false,
            bundled: false,
        }
    }

    #[test]
    fn 열면_첫_항목이_골라진다() {
        let mut dialog = LicenseDialog::new();
        assert!(!dialog.is_open());
        dialog.open();
        assert!(dialog.is_open());
        assert_eq!(dialog.selected, 0);
        dialog.close();
        assert!(!dialog.is_open());
    }

    #[test]
    fn 고른_자리가_목록을_벗어나면_되돌린다() {
        assert_eq!(clamp_selection(0, 0), 0);
        assert_eq!(clamp_selection(7, 0), 0);
        assert_eq!(clamp_selection(3, 10), 3);
        assert_eq!(clamp_selection(10, 10), 0);
        assert_eq!(clamp_selection(99, 3), 0);
    }

    #[test]
    fn 이중_라이선스는_전문을_차례대로_모두_준다() {
        let data = LicenseData {
            schema: 1,
            lock_fingerprint: 0,
            crates: vec![항목("foo", vec![1, 0])],
            texts: vec![
                LicenseText {
                    spdx: "MIT".into(),
                    body: "엠아이티".into(),
                },
                LicenseText {
                    spdx: "Apache-2.0".into(),
                    body: "아파치".into(),
                },
            ],
        };
        let labels: Vec<&str> = data.crates[0]
            .texts(&data)
            .iter()
            .map(|text| text.spdx.as_str())
            .collect();
        // `text_indices` 차례대로다 — 자산이 담은 순서를 화면이 바꾸지 않는다
        assert_eq!(labels, ["Apache-2.0", "MIT"]);
    }
}
