//! 모달 대화의 공통 껍데기 — 여덟 대화가 같은 모서리·같은 하단 버튼을 쓴다.
//!
//! **새로 만드는 대화도 이 모듈을 거친다** — 대화를 직접 띄우면 `ui::tests::모달_대화는_공용_셸을_거친다`가 잡는다.

/// 프레임 네 모서리 반경 (2026-08-15 사용자 결정)
pub const CORNER_RADIUS: u8 = 12;

/// 하단 버튼 줄 높이.
///
/// 기준 디자인에서 버튼 줄이 팝업 폭의 약 16%였고, 그 비율은 iOS alert의 규격(폭 270pt에
/// 버튼 44pt)과 같다. 종전 값(원격 대화 30 · 설정·사이트 관리자 58)이 제각각이라 하나로 모은다
pub const FOOTER_HEIGHT: f32 = 44.0;

/// 본문과 하단 버튼 줄 사이 — **`show_fixed`가 content 사각형에서 빼 준다**.
///
/// `show`(본문이 높이를 정하는 대화)는 본문 Frame의 `BODY_MARGIN`이 이미 그 자리를 만들지만,
/// `show_fixed`는 대화가 받은 사각형을 바닥까지 채워 쓰기 때문에 셸이 띄워 주지 않으면
/// 목록 웰·표의 아래 테두리가 버튼 줄 구분선에 닿아 **두 선이 한 줄처럼 보인다**
/// (2026-08-19 화면 확인 — 라이선스 대화에서 드러났고 사용자가 모든 팝업에 같은 규칙을 요청했다).
///
/// 여기 두는 이유: 대화마다 각자 빼게 하면 새로 만드는 팝업이 그것을 빠뜨린다
pub const BODY_GAP_BOTTOM: f32 = 12.0;

/// 본문 안쪽 여백 — `show`가 본문에 입힌다. `show_fixed`를 쓰는 대화는 스스로 관리한다
pub const BODY_MARGIN: i8 = 18;

/// 구분선 굵기
const DIVIDER: f32 = 1.0;

/// 대화 뒤를 덮는 어둠
const SCRIM_ALPHA: u8 = 140;

/// 하단 버튼 하나
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ButtonSpec<'a> {
    pub label: &'a str,
    /// 굵게 그린다 — 확인·삭제·연결처럼 그 대화의 주 동작인 자리
    pub emphasis: bool,
    /// 누를 수 있는가 — 거짓이면 흐리게 그리고 눌림을 받지 않는다
    pub enabled: bool,
}

impl<'a> ButtonSpec<'a> {
    /// 보통 버튼 (취소·건너뛰기 등)
    pub fn plain(label: &'a str) -> Self {
        Self {
            label,
            emphasis: false,
            enabled: true,
        }
    }

    /// 주 동작 버튼 — 굵게 그린다
    pub fn strong(label: &'a str) -> Self {
        Self {
            label,
            emphasis: true,
            enabled: true,
        }
    }

    /// 지금은 누를 수 없게 한다 — 일괄 이름 바꾸기의 `적용`처럼 막을 사유가 있을 때
    pub fn enabled_if(self, enabled: bool) -> Self {
        Self { enabled, ..self }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogEvent {
    Button(usize),
    Dismiss,
}

pub type OnDialog = std::rc::Rc<dyn Fn(DialogEvent, &mut gpui::Window, &mut gpui::App)>;

pub struct Dialog<'a> {
    pub id: &'static str,
    pub title: gpui::SharedString,
    pub width: f32,
    pub buttons: &'a [ButtonSpec<'a>],
}

pub fn modal(
    dialog: Dialog<'_>,
    body: gpui::AnyElement,
    on: OnDialog,
    cx: &gpui::App,
) -> gpui::AnyElement {
    use gpui::{
        InteractiveElement, IntoElement, ParentElement, Styled, div, prelude::FluentBuilder, px,
    };
    use gpui_component::button::{Button, ButtonVariants};
    use gpui_component::{ActiveTheme, Disableable};
    let theme = cx.theme();
    let id = dialog.id;
    let buttons = dialog.buttons.iter().enumerate().map(|(index, spec)| {
        let on = on.clone();
        let mark = (!spec.enabled).then(|| format!("{id}-button-{index}-disabled"));
        div()
            .debug_selector(move || format!("{id}-button-{index}"))
            .child(
                Button::new(gpui::ElementId::Name(format!("{id}-button-{index}").into()))
                    .label(spec.label.to_owned())
                    .when(spec.emphasis, |button| button.primary())
                    .when(!spec.emphasis, |button| button.ghost())
                    .disabled(!spec.enabled)
                    .on_click(move |_, window, cx| on(DialogEvent::Button(index), window, cx)),
            )
            .when_some(mark, |cell, mark| {
                cell.child(div().debug_selector(move || mark))
            })
    });
    let dismiss = on.clone();
    let scrim = gpui::black().opacity(SCRIM_ALPHA as f32 / 255.0);
    div()
        .id(id)
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .occlude()
        .bg(scrim)
        .flex()
        .items_center()
        .justify_center()
        .on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| {
            dismiss(DialogEvent::Dismiss, window, cx)
        })
        .child(
            div()
                .id(gpui::ElementId::Name(format!("{id}-frame").into()))
                .debug_selector(move || id.into())
                .occlude()
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .w(px(dialog.width))
                .flex()
                .flex_col()
                .bg(theme.popover)
                .text_color(theme.popover_foreground)
                .border_1()
                .border_color(theme.border)
                .rounded(theme.radius_lg)
                .shadow_lg()
                .child(
                    div()
                        .p(px(BODY_MARGIN as f32))
                        .pb(px(BODY_GAP_BOTTOM))
                        .flex()
                        .flex_col()
                        .gap_3()
                        .when(!dialog.title.is_empty(), |frame| {
                            frame.child(
                                div()
                                    .debug_selector(move || format!("{id}-title"))
                                    .text_lg()
                                    .child(dialog.title),
                            )
                        })
                        .child(body),
                )
                .when(!dialog.buttons.is_empty(), |frame| {
                    frame.child(
                        div()
                            .h(px(FOOTER_HEIGHT))
                            .px(px(BODY_MARGIN as f32))
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap_2()
                            .border_t(px(DIVIDER))
                            .border_color(theme.border)
                            .children(buttons),
                    )
                }),
        )
        .into_any_element()
}
