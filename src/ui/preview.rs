//! 미리보기 창 (`Space`, FR-76) — 탐색기 영역 오른쪽에 하나, 활성 패널의 포커스 행을 따라간다.
//!
//! 내용은 `fs::preview` 워커가 만들고 여기는 대상이 바뀌면 청하고, 온 것을 그린다.
//! **창이 닫혀 있으면 아무것도 쥐지 않는다** — 워커는 처음 열 때 띄우고, 닫으면 워커·텍스처·
//! 글을 모두 놓는다(메모리 NFR-2 를 더 키우지 않는다). 열린 동안 쥐는 것은 결과 한 장이다.
use std::path::PathBuf;
use std::sync::Arc;

use crate::fs::enumerate::FileStamp;
use crate::fs::preview::{PreviewContent, PreviewWorker};

/// 창 폭 — 기본과 끌어 바꿀 수 있는 범위
pub const DEFAULT_WIDTH: f32 = 320.0;
pub const MIN_WIDTH: f32 = 200.0;
pub const MAX_WIDTH: f32 = 800.0;

/// 무엇을 미리볼 것인가 — 활성 패널이 정한다(`PanelState::preview_target`)
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreviewTarget {
    /// 고른 파일이 없다(폴더·`..` 줄·빈 선택 포함)
    Nothing,
    /// 원격 탭 — 원격 파일은 미리보지 않는다
    Remote,
    File {
        path: PathBuf,
        stamp: FileStamp,
    },
}

enum Shown {
    Nothing,
    Remote,
    Loading,
    Image(Arc<gpui::RenderImage>),
    Text(String),
    Binary,
    Failed,
}

pub struct PreviewPane {
    open: bool,
    width: f32,
    worker: Option<PreviewWorker>,
    current: Option<(PathBuf, FileStamp)>,
    shown: Shown,
}

impl Default for PreviewPane {
    fn default() -> PreviewPane {
        PreviewPane::new()
    }
}

impl PreviewPane {
    pub fn new() -> PreviewPane {
        PreviewPane {
            open: false,
            width: DEFAULT_WIDTH,
            worker: None,
            current: None,
            shown: Shown::Nothing,
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn width(&self) -> f32 {
        self.width
    }

    pub fn set_width(&mut self, width: f32) {
        self.width = width.clamp(MIN_WIDTH, MAX_WIDTH);
    }

    /// 켜고 끈다 — 끌 때 쥔 것을 모두 놓는다
    pub fn toggle(&mut self) {
        self.open = !self.open;
        if !self.open {
            self.worker = None;
            self.current = None;
            self.shown = Shown::Nothing;
        }
    }

    /// 대상을 받고 도착한 결과를 거둔다 — 아직 기다리는 중이면 참(다시 들여다봐야 한다)
    pub fn update(&mut self, target: PreviewTarget) -> bool {
        if !self.open {
            return false;
        }
        match target {
            PreviewTarget::Nothing => {
                self.current = None;
                self.shown = Shown::Nothing;
            }
            PreviewTarget::Remote => {
                self.current = None;
                self.shown = Shown::Remote;
            }
            PreviewTarget::File { path, stamp } => {
                let same = self
                    .current
                    .as_ref()
                    .is_some_and(|(at, at_stamp)| *at == path && *at_stamp == stamp);
                if !same {
                    self.shown = Shown::Loading;
                    self.worker
                        .get_or_insert_with(PreviewWorker::start)
                        .request(path.clone());
                    self.current = Some((path, stamp));
                }
            }
        }
        if let Some(content) = self.worker.as_mut().and_then(PreviewWorker::poll) {
            self.shown = match content {
                PreviewContent::Image(image) => {
                    crate::ui::icon_tex::thumbnail_image(&image).map_or(Shown::Failed, Shown::Image)
                }
                PreviewContent::Text(text) => Shown::Text(text),
                PreviewContent::Binary => Shown::Binary,
                PreviewContent::Failed => Shown::Failed,
            };
        }
        matches!(self.shown, Shown::Loading)
    }
}

pub type OnResize = std::rc::Rc<dyn Fn(f32, &mut gpui::Window, &mut gpui::App)>;

/// 창 안을 그린다 — 왼쪽 가장자리를 눌러 끌면 폭을 바꾼다(누른 x 를 넘긴다)
pub fn view(pane: &PreviewPane, on_resize: OnResize, cx: &gpui::App) -> Option<gpui::AnyElement> {
    use gpui::{
        InteractiveElement, IntoElement, ObjectFit, ParentElement, StatefulInteractiveElement,
        Styled, StyledImage, div, img, px,
    };
    use gpui_component::ActiveTheme;
    if !pane.open {
        return None;
    }
    let theme = cx.theme();
    let reason = match &pane.shown {
        Shown::Nothing => Some(("nothing", crate::i18n::preview_nothing())),
        Shown::Remote => Some(("remote", crate::i18n::preview_remote())),
        Shown::Loading => Some(("loading", crate::i18n::preview_loading())),
        Shown::Binary => Some(("binary", crate::i18n::preview_binary())),
        Shown::Failed => Some(("failed", crate::i18n::preview_failed())),
        Shown::Image(_) | Shown::Text(_) => None,
    };
    let name = pane
        .current
        .as_ref()
        .and_then(|(path, _)| path.file_name())
        .map(|name| name.to_string_lossy().into_owned());
    let content = match (&pane.shown, reason) {
        (_, Some((kind, text))) => div()
            .debug_selector(move || format!("preview-{kind}"))
            .text_color(theme.muted_foreground)
            .child(text)
            .into_any_element(),
        (Shown::Image(image), None) => div()
            .debug_selector(|| "preview-image".into())
            .flex_1()
            .min_h_0()
            .child(
                img(image.clone())
                    .size_full()
                    .object_fit(ObjectFit::ScaleDown),
            )
            .into_any_element(),
        (Shown::Text(text), None) => div()
            .id("preview-text")
            .debug_selector(|| "preview-text".into())
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(text.clone())
            .into_any_element(),
        _ => div().into_any_element(),
    };
    Some(
        div()
            .debug_selector(|| "preview-pane".into())
            .flex_none()
            .w(px(pane.width))
            .h_full()
            .relative()
            .border_l_1()
            .border_color(theme.border)
            .child(
                div()
                    .size_full()
                    .p(px(10.0))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .text_sm()
                    .overflow_hidden()
                    .children(name)
                    .child(content),
            )
            .child(
                div()
                    .id("preview-resize")
                    .debug_selector(|| "preview-resize".into())
                    .absolute()
                    .top_0()
                    .left(px(-3.0))
                    .w(px(6.0))
                    .h_full()
                    .cursor_col_resize()
                    .on_mouse_down(gpui::MouseButton::Left, move |event, window, cx| {
                        cx.stop_propagation();
                        on_resize(f32::from(event.position.x), window, cx)
                    }),
            )
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, size: u64) -> PreviewTarget {
        PreviewTarget::File {
            path: std::env::temp_dir().join(name),
            stamp: FileStamp { size, modified: 0 },
        }
    }

    #[test]
    fn 닫혀_있으면_아무것도_쥐지_않는다() {
        let mut pane = PreviewPane::new();
        pane.update(file("없는파일.txt", 1));
        assert!(!pane.is_open());
        assert!(pane.worker.is_none(), "닫힌 창이 워커를 띄웠다");
        assert!(pane.current.is_none());
    }

    #[test]
    fn 닫으면_결과와_텍스처를_놓는다() {
        let mut pane = PreviewPane::new();
        pane.toggle();
        pane.update(file("없는파일.txt", 1));
        assert!(pane.worker.is_some(), "열어 고른 파일이 있는데 워커가 없다");
        pane.shown = Shown::Text("내용".to_owned());
        pane.toggle();
        assert!(pane.worker.is_none(), "닫았는데 워커가 남았다");
        assert!(pane.current.is_none());
        assert!(
            matches!(pane.shown, Shown::Nothing),
            "닫았는데 내용을 쥐고 있다"
        );
    }

    #[test]
    fn 같은_대상은_다시_요청하지_않는다() {
        let mut pane = PreviewPane::new();
        pane.toggle();
        pane.update(file("같은파일.txt", 1));
        pane.shown = Shown::Text("내용".to_owned());
        pane.update(file("같은파일.txt", 1));
        assert!(matches!(pane.shown, Shown::Text(_)));
    }

    #[test]
    fn 도장이_바뀌면_다시_요청한다() {
        let mut pane = PreviewPane::new();
        pane.toggle();
        pane.update(file("바뀐파일.txt", 1));
        pane.shown = Shown::Text("옛 내용".to_owned());
        pane.update(file("바뀐파일.txt", 2));
        assert!(
            matches!(pane.shown, Shown::Loading),
            "내용이 바뀌었는데 옛 것을 보인다"
        );
    }
}
