use crate::remote::log::LogLine;
use crate::ui::log_panel::{
    self as lp, COLUMN_GAP, FONT_PX, KIND_WIDTH, LINE_GAP, LINE_HEIGHT, LogTone, PAD_X, TIME_WIDTH,
};
use crate::ui::view::popup::menu_item;
use gpui::{
    AnyElement, App, ElementId, Hsla, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};
use gpui_base::{SelectableText, TextSelection};
use gpui_component::ActiveTheme;
use gpui_component::menu::ContextMenuExt;

pub const MONO_FONT: &str = "Consolas";
const COMMAND_COLOR: u32 = 0x6FA8FF;
const BODY_COLOR: u32 = 0xB4B4B4;
const ERROR_FILL_ALPHA: f32 = 0.12;

pub fn body_width(total: f32) -> f32 {
    total - PAD_X * 2.0 - TIME_WIDTH - KIND_WIDTH - COLUMN_GAP * 2.0
}

fn tone_color(tone: LogTone, cx: &App) -> Hsla {
    let theme = cx.theme();
    match tone {
        LogTone::Plain => theme.foreground,
        LogTone::Command => gpui::rgb(COMMAND_COLOR).into(),
        LogTone::Muted => theme.muted_foreground,
        LogTone::Error => theme.danger,
        LogTone::Body => gpui::rgb(BODY_COLOR).into(),
    }
}

fn cell(id: String, text: String, order: u64, color: Hsla) -> gpui::Div {
    div()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_color(color)
        .child(SelectableText::new(ElementId::Name(id.into()), text).document_order(order))
}

pub fn log_line(index: usize, line: LogLine, elided: bool, cx: &App) -> AnyElement {
    let tones = lp::line_tones(line.kind);
    let order = index as u64 * 3;
    let key = format!("log-line-{index}");
    let body = cell(
        format!("log-body-{index}"),
        line.text.clone(),
        order + 2,
        tone_color(tones.body, cx),
    )
    .flex_1()
    .min_w_0();
    let body = if elided {
        let full = line.text.clone();
        div()
            .id(ElementId::Name(format!("log-tip-{index}").into()))
            .debug_selector(move || format!("log-tip-{index}"))
            .flex_1()
            .min_w_0()
            .tooltip(move |window, cx| {
                gpui_component::tooltip::Tooltip::new(full.clone()).build(window, cx)
            })
            .child(body)
            .into_any_element()
    } else {
        body.into_any_element()
    };
    div()
        .debug_selector(move || key.clone())
        .h(px(LINE_HEIGHT + LINE_GAP))
        .px(px(PAD_X))
        .flex()
        .items_center()
        .gap(px(COLUMN_GAP))
        .when(tones.error_fill, |row| {
            row.bg(cx.theme().danger.opacity(ERROR_FILL_ALPHA))
        })
        .child(
            cell(
                format!("log-time-{index}"),
                line.time,
                order,
                tone_color(tones.time, cx),
            )
            .debug_selector(move || format!("log-time-{index}"))
            .w(px(TIME_WIDTH))
            .flex_none(),
        )
        .child(
            cell(
                format!("log-kind-{index}"),
                line.kind.label().to_owned(),
                order + 1,
                tone_color(tones.kind, cx),
            )
            .debug_selector(move || format!("log-kind-{index}"))
            .w(px(KIND_WIDTH))
            .flex_none(),
        )
        .child(
            div()
                .debug_selector(move || format!("log-body-{index}"))
                .flex_1()
                .min_w_0()
                .flex()
                .child(body),
        )
        .into_any_element()
}

pub fn log_frame(list: AnyElement, cx: &App) -> AnyElement {
    div()
        .id("log-body")
        .debug_selector(|| "log-body".into())
        .flex_1()
        .min_h_0()
        .pt(px(lp::PAD_Y))
        .flex()
        .flex_col()
        .font_family(MONO_FONT)
        .text_size(px(FONT_PX))
        .text_color(cx.theme().foreground)
        .child(list)
        .context_menu(|menu, window: &mut Window, cx| {
            let text = TextSelection::selected_text(window, cx);
            menu.item(menu_item(
                "log-menu-copy".into(),
                crate::i18n::menu_copy(),
                "",
                !text.is_empty(),
                move |_, _, cx| {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(text.clone()))
                },
            ))
        })
        .into_any_element()
}
