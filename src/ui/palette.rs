use crate::app::palette::{self, Candidate, Target};

/// 본문 폭 — 긴 경로도 반쯤은 보이게 잡았다
const BODY_WIDTH: f32 = 560.0;

/// 후보 줄 높이와 목록의 최대 높이(넘으면 목록 안에서 굴린다)
const ROW_HEIGHT: f32 = 30.0;
const LIST_MAX_HEIGHT: f32 = 360.0;

/// 열려 있는 동안의 상태
struct Open {
    query: String,
    candidates: Vec<Candidate>,
    /// 지금 질의에 걸린 후보의 자리 — 보일 차례대로
    shown: Vec<usize>,
    /// `shown` 안에서 고른 줄
    cursor: usize,
}

impl Open {
    fn refresh(&mut self) {
        self.shown = palette::rank(&self.candidates, &self.query);
        self.cursor = 0;
    }

    fn chosen(&self) -> Option<Target> {
        self.shown
            .get(self.cursor)
            .and_then(|&index| self.candidates.get(index))
            .map(|candidate| candidate.target.clone())
    }
}

/// 팔레트 — 닫혀 있으면 아무것도 그리지 않는다
#[derive(Default)]
pub struct QuickOpen {
    open: Option<Open>,
}

impl QuickOpen {
    pub fn new() -> QuickOpen {
        QuickOpen::default()
    }

    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// 후보를 받아 연다 — 열 때 한 번 모은 것을 닫을 때까지 쓴다(모달이라 그사이 바뀌지 않는다)
    pub fn open(&mut self, candidates: Vec<Candidate>) {
        let mut open = Open {
            query: String::new(),
            candidates,
            shown: Vec::new(),
            cursor: 0,
        };
        open.refresh();
        self.open = Some(open);
    }

    pub fn close(&mut self) {
        self.open = None;
    }

    pub fn shown_targets(&self) -> Vec<Target> {
        self.open
            .as_ref()
            .map(|open| {
                open.shown
                    .iter()
                    .filter_map(|&index| open.candidates.get(index))
                    .map(|candidate| candidate.target.clone())
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn set_query(&mut self, query: String) {
        if let Some(open) = self.open.as_mut()
            && open.query != query
        {
            open.query = query;
            open.refresh();
        }
    }

    /// 고른 줄을 한 칸 옮긴다 — 끝에서 더 가지 않는다
    pub fn move_cursor(&mut self, down: bool) {
        let Some(open) = self.open.as_mut() else {
            return;
        };
        if down {
            if open.cursor + 1 < open.shown.len() {
                open.cursor += 1;
            }
        } else {
            open.cursor = open.cursor.saturating_sub(1);
        }
    }

    /// 그 줄(없으면 고른 줄)의 대상을 돌려주고 닫는다 — 걸린 줄이 없으면 열어 둔다
    pub fn choose(&mut self, row: Option<usize>) -> Option<Target> {
        let open = self.open.as_mut()?;
        if let Some(row) = row {
            open.cursor = row;
        }
        let chosen = open.chosen()?;
        self.open = None;
        Some(chosen)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteEvent {
    Move { down: bool },
    Choose(Option<usize>),
    Dismiss,
}

pub type OnPalette = std::rc::Rc<dyn Fn(PaletteEvent, &mut gpui::Window, &mut gpui::App)>;

/// 입력란과 후보 줄들 — 열려 있지 않으면 그리지 않는다
pub fn view(
    palette: &QuickOpen,
    input: &gpui::Entity<gpui_component::input::InputState>,
    on: OnPalette,
    cx: &gpui::App,
) -> Option<gpui::AnyElement> {
    use crate::ui::dialog::{Dialog, DialogEvent, modal};
    use gpui::{
        InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div,
        prelude::FluentBuilder, px,
    };
    use gpui_component::ActiveTheme;
    use gpui_component::input::{Enter, Escape, Input, MoveDown, MoveUp};
    let open = palette.open.as_ref()?;
    let theme = cx.theme();
    let rows = open.shown.iter().enumerate().filter_map(|(row, &index)| {
        let candidate = open.candidates.get(index)?;
        let on = on.clone();
        let source = match candidate.source {
            palette::Source::Recent => crate::i18n::palette_source_recent(),
            palette::Source::Favorite => crate::i18n::palette_source_favorite(),
            palette::Source::Tab => crate::i18n::palette_source_tab(),
            palette::Source::Workspace => crate::i18n::palette_source_workspace(),
        };
        Some(
            div()
                .id(gpui::ElementId::Name(format!("palette-row-{row}").into()))
                .debug_selector(move || format!("palette-row-{row}"))
                .h(px(ROW_HEIGHT))
                .flex_none()
                .px_2()
                .flex()
                .items_center()
                .gap_3()
                .rounded(theme.radius)
                .when(row == open.cursor, |line| line.bg(theme.accent))
                .when(row != open.cursor, |line| {
                    line.hover(|line| line.bg(theme.accent.opacity(0.5)))
                })
                .on_click(move |_, window, cx| on(PaletteEvent::Choose(Some(row)), window, cx))
                .child(
                    div()
                        .flex_none()
                        .max_w(px(BODY_WIDTH * 0.4))
                        .truncate()
                        .child(candidate.label.clone()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(theme.muted_foreground)
                        .child(candidate.detail.clone()),
                )
                .child(
                    div()
                        .flex_none()
                        .text_color(theme.muted_foreground)
                        .child(source),
                ),
        )
    });
    let list = if open.shown.is_empty() {
        div()
            .debug_selector(|| "palette-empty".into())
            .text_color(theme.muted_foreground)
            .child(crate::i18n::palette_empty())
            .into_any_element()
    } else {
        div()
            .id("palette-list")
            .max_h(px(LIST_MAX_HEIGHT))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .children(rows)
            .into_any_element()
    };
    let (up, down, enter, escape) = (on.clone(), on.clone(), on.clone(), on.clone());
    let body = div()
        .flex()
        .flex_col()
        .gap_2()
        .text_sm()
        .capture_action(move |_: &MoveUp, window, cx| {
            cx.stop_propagation();
            up(PaletteEvent::Move { down: false }, window, cx)
        })
        .capture_action(move |_: &MoveDown, window, cx| {
            cx.stop_propagation();
            down(PaletteEvent::Move { down: true }, window, cx)
        })
        .capture_action(move |_: &Enter, window, cx| {
            cx.stop_propagation();
            enter(PaletteEvent::Choose(None), window, cx)
        })
        .capture_action(move |_: &Escape, window, cx| {
            cx.stop_propagation();
            escape(PaletteEvent::Dismiss, window, cx)
        })
        .child(
            div()
                .debug_selector(|| "palette-input".into())
                .child(Input::new(input)),
        )
        .child(list)
        .into_any_element();
    Some(modal(
        Dialog {
            id: "palette",
            title: gpui::SharedString::default(),
            width: BODY_WIDTH + 2.0 * crate::ui::dialog::BODY_MARGIN as f32,
            buttons: &[],
        },
        body,
        std::rc::Rc::new(move |event, window, cx| {
            if event == DialogEvent::Dismiss {
                on(PaletteEvent::Dismiss, window, cx)
            }
        }),
        cx,
    ))
}
