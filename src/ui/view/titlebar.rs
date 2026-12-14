use gpui::{
    App, ClickEvent, ImageFormat, InteractiveElement, IntoElement, ParentElement, SharedString,
    Styled, Window, div, img, px,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::{IconName, TitleBar};
use std::sync::{Arc, OnceLock};

pub const SIDEBAR_TOGGLE: &str = "sidebar-toggle";
const APP_ICON_PX: f32 = 20.0;
const APP_ICON_PNG: &[u8] = include_bytes!("../../../assets/app_icon_256.png");

fn app_icon() -> Arc<gpui::Image> {
    static ICON: OnceLock<Arc<gpui::Image>> = OnceLock::new();
    ICON.get_or_init(|| {
        Arc::new(gpui::Image::from_bytes(
            ImageFormat::Png,
            APP_ICON_PNG.to_vec(),
        ))
    })
    .clone()
}

/// 제목 표시줄 (FR-22) — 앱 아이콘 · 사이드바 토글 · 활성 워크스페이스 이름 · 창 버튼
pub fn titlebar(
    title: SharedString,
    sidebar_collapsed: bool,
    on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let hint = if sidebar_collapsed {
        crate::i18n::titlebar_show_workspaces()
    } else {
        crate::i18n::titlebar_hide_workspaces()
    };
    TitleBar::new()
        .child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(img(app_icon()).size(px(APP_ICON_PX)))
                .child(
                    div()
                        .occlude()
                        .debug_selector(|| SIDEBAR_TOGGLE.into())
                        .child(
                            Button::new(SIDEBAR_TOGGLE)
                                .ghost()
                                .icon(IconName::PanelLeft)
                                .tooltip(hint)
                                .on_click(on_toggle),
                        ),
                ),
        )
        .child(div().flex_1().flex().justify_center().child(title))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Context, Modifiers, Render, TestAppContext};

    struct Probe {
        collapsed: bool,
    }

    impl Render for Probe {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Probe>) -> impl IntoElement {
            div().size_full().child(titlebar(
                "워크스페이스 1".into(),
                self.collapsed,
                cx.listener(|this, _, _, cx| {
                    this.collapsed = !this.collapsed;
                    cx.notify();
                }),
            ))
        }
    }

    #[gpui::test]
    fn 사이드바_토글을_누르면_접힘_상태가_뒤집힌다(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        let (probe, cx) = cx.add_window_view(|_, _| Probe { collapsed: false });
        cx.run_until_parked();
        let bounds = cx
            .debug_bounds(SIDEBAR_TOGGLE)
            .expect("사이드바 토글이 그려지지 않았다");
        cx.simulate_click(bounds.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(probe.read_with(cx, |probe, _| probe.collapsed));
        cx.simulate_click(bounds.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(!probe.read_with(cx, |probe, _| probe.collapsed));
    }
}
