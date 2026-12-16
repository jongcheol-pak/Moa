use crate::fs::shell_menu::ShellMenuItem;
use crate::ui::app::shell_menu::{MenuView, SubmenuView};
use crate::ui::geom::Point;
use crate::ui::shell_context_menu::{
    ACTION_ICON_PX, ACTION_LABEL_GAP, ACTION_LABEL_PX, ACTION_ROW_HEIGHT, MenuAction, MenuIcons,
    MenuRowIcon, SEPARATOR_HEIGHT, ShellMenuPick, ShellMenuRow, count_rows, menu_height, row_pick,
    row_tops, sub_row_pick, submenu_height, width_for,
};
use crate::ui::theme::{MENU_FRAME_STROKE, MENU_ITEM_HEIGHT, MENU_ITEM_PAD_X};
use gpui::{
    AnyElement, App, Bounds, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels,
    SharedString, StatefulInteractiveElement, Styled, TextRun, Window, div, img,
    prelude::FluentBuilder, px,
};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{ActiveTheme, Icon, IconName, Sizable};
use std::rc::Rc;

const PAD: f32 = 4.0;
const ICON_PX: f32 = 16.0;

pub type OnMenu = Rc<dyn Fn(ShellMenuPick, Option<f32>, &mut Window, &mut App)>;

pub struct Placed {
    pub main: Bounds<Pixels>,
    pub sub: Option<Bounds<Pixels>>,
}

fn frame() -> f32 {
    (PAD + MENU_FRAME_STROKE) * 2.0
}

fn bounds(at: Point, size: (f32, f32)) -> Bounds<Pixels> {
    Bounds::new(
        gpui::point(px(at.x), px(at.y)),
        gpui::size(px(size.0), px(size.1)),
    )
}

fn text_width(window: &Window, text: &str, size: f32) -> f32 {
    let style = window.text_style();
    let run = TextRun {
        len: text.len(),
        font: style.font(),
        color: style.color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = window.text_system().shape_line(
        SharedString::from(text.to_owned()),
        px(size),
        &[run],
        None,
    );
    f32::from(line.width)
}

fn menu_inner_width(window: &Window) -> f32 {
    let longest = MenuAction::ALL
        .iter()
        .map(|action| text_width(window, action.tooltip(), ACTION_LABEL_PX))
        .fold(0.0_f32, f32::max);
    width_for(longest)
}

fn row_icon(icon: MenuRowIcon) -> AnyElement {
    let slot = div()
        .flex_none()
        .w(px(ICON_PX))
        .h(px(ICON_PX))
        .flex()
        .items_center();
    match icon {
        MenuRowIcon::Image(image) => slot
            .child(img(image).w(px(ICON_PX)).h(px(ICON_PX)))
            .into_any_element(),
        MenuRowIcon::Glyph(glyph) => slot
            .child(Icon::new(glyph.lucide()).size(px(ICON_PX)))
            .into_any_element(),
        MenuRowIcon::Blank => slot.into_any_element(),
    }
}

fn line(
    selector: String,
    icon: MenuRowIcon,
    label: SharedString,
    shortcut: SharedString,
    arrow: bool,
    enabled: bool,
    cx: &App,
) -> gpui::Stateful<gpui::Div> {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let hover = theme.accent;
    let mark = (!enabled).then(|| format!("{selector}-disabled"));
    div()
        .id(ElementId::Name(selector.clone().into()))
        .debug_selector(move || selector.clone())
        .h(px(MENU_ITEM_HEIGHT))
        .flex_none()
        .flex()
        .items_center()
        .gap_2()
        .px(px(MENU_ITEM_PAD_X))
        .rounded(theme.radius)
        .when(enabled, |row| row.hover(move |style| style.bg(hover)))
        .when(!enabled, |row| row.text_color(muted))
        .child(row_icon(icon))
        .child(div().flex_1().min_w_0().truncate().child(label))
        .child(
            div()
                .flex_none()
                .text_xs()
                .text_color(muted)
                .child(shortcut),
        )
        .when(arrow, |row| {
            row.child(Icon::new(IconName::ChevronRight).xsmall())
        })
        .when_some(mark, |row, mark| {
            row.child(div().debug_selector(move || mark))
        })
}

fn separator(cx: &App) -> AnyElement {
    div()
        .flex_none()
        .h(px(SEPARATOR_HEIGHT))
        .flex()
        .items_center()
        .child(div().w_full().h(px(1.0)).bg(cx.theme().border))
        .into_any_element()
}

fn shell_row(
    index: usize,
    row: &ShellMenuRow,
    icons: &MenuIcons,
    top: f32,
    on: &OnMenu,
    cx: &App,
) -> AnyElement {
    let (selector, icon, label, shortcut, arrow, enabled): (
        String,
        _,
        SharedString,
        SharedString,
        _,
        _,
    ) = match row {
        ShellMenuRow::Separator => return separator(cx),
        ShellMenuRow::Loading => (
            "shell-menu-loading".into(),
            MenuRowIcon::Blank,
            crate::i18n::shell_menu_loading().into(),
            SharedString::default(),
            false,
            false,
        ),
        ShellMenuRow::Shell {
            item,
            origin,
            glyph,
        } => (
            format!("shell-menu-row-{index}"),
            icons.row(*origin, *glyph),
            item.label.clone().into(),
            item.shortcut.clone().into(),
            item.submenu.is_some(),
            item.enabled,
        ),
        ShellMenuRow::App { item, enabled } => (
            format!("shell-menu-app-{item:?}"),
            MenuRowIcon::Glyph(item.glyph()),
            item.label().into(),
            item.shortcut().into(),
            false,
            *enabled,
        ),
        ShellMenuRow::Virtual { kind, enabled } => (
            format!("shell-menu-virtual-{kind:?}"),
            MenuRowIcon::Glyph(kind.glyph()),
            kind.label().into(),
            SharedString::default(),
            true,
            *enabled,
        ),
    };
    let hover_row = row.clone();
    let click_row = row.clone();
    let (on_hover, on_click) = (on.clone(), on.clone());
    line(selector, icon, label, shortcut, arrow, enabled, cx)
        .on_hover(move |hovered, window, cx| {
            if *hovered && let Some(pick) = row_pick(&hover_row, true, false) {
                on_hover(pick, Some(top), window, cx);
            }
        })
        .on_click(move |event, window, cx| {
            if event.standard_click()
                && let Some(pick) = row_pick(&click_row, true, true)
            {
                on_click(pick, Some(top), window, cx);
            }
        })
        .into_any_element()
}

fn action_row(
    state: crate::ui::shell_context_menu::MenuState,
    on: &OnMenu,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let cells = MenuAction::ALL.iter().enumerate().map(|(index, action)| {
        let action = *action;
        let enabled = state.enabled(action);
        let fill = if action == MenuAction::Delete {
            theme.danger
        } else {
            theme.accent
        };
        let on = on.clone();
        let mark = (!enabled).then(|| format!("shell-menu-action-{index}-disabled"));
        div()
            .id(ElementId::Name(format!("shell-menu-action-{index}").into()))
            .debug_selector(move || format!("shell-menu-action-{index}"))
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(ACTION_LABEL_GAP))
            .rounded(theme.radius)
            .when(enabled, |cell| cell.hover(move |style| style.bg(fill)))
            .when(!enabled, |cell| cell.text_color(theme.muted_foreground))
            .child(Icon::new(action.glyph().lucide()).size(px(ACTION_ICON_PX)))
            .child(
                div()
                    .debug_selector(move || format!("shell-menu-action-label-{index}"))
                    .flex_none()
                    .whitespace_nowrap()
                    .text_size(px(ACTION_LABEL_PX))
                    .child(action.tooltip()),
            )
            .when_some(mark, |cell, mark| {
                cell.child(div().debug_selector(move || mark))
            })
            .on_click(move |event, window, cx| {
                if enabled && event.standard_click() {
                    on(ShellMenuPick::Action(action), None, window, cx);
                }
            })
    });
    div()
        .flex_none()
        .h(px(ACTION_ROW_HEIGHT))
        .flex()
        .children(cells)
        .into_any_element()
}

fn submenu_rows(sub: &SubmenuView<'_>, on: &OnMenu, cx: &App) -> Vec<AnyElement> {
    let picker = |pick: ShellMenuPick| {
        let on = on.clone();
        move |event: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
            if event.standard_click() {
                on(pick.clone(), None, window, cx);
            }
        }
    };
    match sub {
        SubmenuView::Upload(labels) => labels
            .iter()
            .enumerate()
            .map(|(index, label)| {
                line(
                    format!("shell-submenu-upload-{index}"),
                    MenuRowIcon::Glyph(crate::ui::icon::Icon::HardDrives),
                    label.to_string().into(),
                    SharedString::default(),
                    false,
                    true,
                    cx,
                )
                .on_click(picker(ShellMenuPick::UploadTo(index)))
                .into_any_element()
            })
            .collect(),
        SubmenuView::Items {
            zip_row,
            items,
            icons,
        } => {
            let zip = zip_row.then(|| {
                line(
                    "shell-submenu-zip".into(),
                    MenuRowIcon::Glyph(crate::ui::icon::Icon::FileZip),
                    crate::i18n::menu_compress_zip().into(),
                    SharedString::default(),
                    false,
                    true,
                    cx,
                )
                .on_click(picker(ShellMenuPick::CompressZip))
                .into_any_element()
            });
            zip.into_iter()
                .chain(
                    items
                        .iter()
                        .enumerate()
                        .map(|(index, item)| submenu_item(index, item, icons, on, cx)),
                )
                .collect()
        }
    }
}

fn submenu_item(
    index: usize,
    item: &ShellMenuItem,
    icons: &MenuIcons,
    on: &OnMenu,
    cx: &App,
) -> AnyElement {
    if item.separator {
        return separator(cx);
    }
    let picked = sub_row_pick(item, true);
    let on = on.clone();
    line(
        format!("shell-submenu-row-{index}"),
        icons.row(index, None),
        item.label.clone().into(),
        item.shortcut.clone().into(),
        false,
        item.enabled,
        cx,
    )
    .on_click(move |event, window, cx| {
        if event.standard_click()
            && let Some(pick) = picked.clone()
        {
            on(pick, None, window, cx);
        }
    })
    .into_any_element()
}

fn popup(selector: &'static str, at: Point, width: f32, cx: &App) -> gpui::Stateful<gpui::Div> {
    let theme = cx.theme();
    div()
        .id(selector)
        .debug_selector(move || selector.into())
        .absolute()
        .left(px(at.x))
        .top(px(at.y))
        .w(px(width))
        .occlude()
        .p(px(PAD))
        .flex()
        .flex_col()
        .bg(theme.popover)
        .text_color(theme.popover_foreground)
        .text_sm()
        .border_1()
        .border_color(theme.border)
        .rounded(theme.radius)
        .shadow_lg()
}

pub(crate) fn shell_menu(
    view: &MenuView<'_>,
    screen: (f32, f32),
    on: OnMenu,
    window: &mut Window,
    cx: &App,
) -> (AnyElement, Placed) {
    let width = menu_inner_width(window) + frame();
    let (items, separators) = count_rows(view.rows);
    let height = menu_height(items, separators, 0.0) + frame();
    let at = crate::ui::menu::clamp_menu_pos(screen, view.pos, (width, height));
    let fixed = ACTION_ROW_HEIGHT + SEPARATOR_HEIGHT * 2.0 + MENU_ITEM_HEIGHT + frame();
    let list_max = (screen.1 - at.y - fixed).max(MENU_ITEM_HEIGHT);
    let list_top = at.y + PAD + MENU_FRAME_STROKE + ACTION_ROW_HEIGHT + SEPARATOR_HEIGHT;
    let tops = row_tops(view.rows);
    let rows: Vec<AnyElement> = view
        .rows
        .iter()
        .zip(tops)
        .enumerate()
        .map(|(index, (row, top))| shell_row(index, row, view.icons, list_top + top, &on, cx))
        .collect();
    let show_more = {
        let on = on.clone();
        let top = list_top + list_max.min(menu_height(items, separators, 0.0));
        line(
            "shell-menu-default".into(),
            MenuRowIcon::Glyph(crate::ui::icon::Icon::ArrowSquareOut),
            crate::i18n::menu_default().into(),
            SharedString::default(),
            false,
            true,
            cx,
        )
        .on_hover({
            let on = on.clone();
            move |hovered, window, cx| {
                if *hovered {
                    on(ShellMenuPick::CollapseSubmenu, Some(top), window, cx);
                }
            }
        })
        .on_click(move |event, window, cx| {
            if event.standard_click() {
                on(ShellMenuPick::ShowMore, None, window, cx);
            }
        })
    };
    let main = popup("shell-menu", at, width, cx)
        .child(action_row(view.state, &on, cx))
        .child(separator(cx))
        .child(
            div()
                .id("shell-menu-list")
                .flex_none()
                .max_h(px(list_max))
                .overflow_y_scrollbar()
                .flex()
                .flex_col()
                .children(rows),
        )
        .child(separator(cx))
        .child(show_more);
    let mut placed = Placed {
        main: bounds(at, (width, height)),
        sub: None,
    };
    let sub = view.submenu.as_ref().map(|sub| {
        let rows = submenu_rows(sub, &on, cx);
        let sub_height = match sub {
            SubmenuView::Upload(labels) => MENU_ITEM_HEIGHT * labels.len() as f32,
            SubmenuView::Items { zip_row, items, .. } => submenu_height(*zip_row, items),
        } + frame();
        let sub_at = crate::ui::menu::submenu_pos(
            screen,
            (at.x, at.x + width),
            view.submenu_top,
            (width, sub_height),
        );
        placed.sub = Some(bounds(sub_at, (width, sub_height)));
        popup("shell-submenu", sub_at, width, cx)
            .children(rows)
            .into_any_element()
    });
    let layer = div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .child(main)
        .children(sub)
        .into_any_element();
    (layer, placed)
}
