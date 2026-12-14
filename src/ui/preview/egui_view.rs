use super::*;
use eframe::egui;

/// 창이 지금 보이는 것
pub(super) enum Shown {
    Nothing,
    Remote,
    Loading,
    Image(egui::TextureHandle),
    Text(String),
    Binary,
    Failed,
}

pub struct PreviewPane {
    pub(super) open: bool,
    pub(super) worker: Option<PreviewWorker>,
    /// 지금 보이는(또는 기다리는) 파일 — 경로나 도장이 바뀌면 다시 청한다
    pub(super) current: Option<(PathBuf, FileStamp)>,
    pub(super) shown: Shown,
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
            worker: None,
            current: None,
            shown: Shown::Nothing,
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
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

    /// 이번 프레임의 대상을 받고 도착한 결과를 거둔다 — 열려 있을 때만 부른다
    pub fn update(&mut self, target: PreviewTarget, ctx: &egui::Context) {
        if !self.open {
            return;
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
                    // 새 대상 — 옛 그림을 곧바로 놓는다(한 번에 한 장)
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
                    let pixels = egui::ColorImage::from_rgba_unmultiplied(
                        [image.width, image.height],
                        &image.rgba,
                    );
                    Shown::Image(ctx.load_texture("preview_pane", pixels, Default::default()))
                }
                PreviewContent::Text(text) => Shown::Text(text),
                PreviewContent::Binary => Shown::Binary,
                PreviewContent::Failed => Shown::Failed,
            };
        }
        if matches!(self.shown, Shown::Loading) {
            // 워커는 창을 깨우지 않는다 — 기다리는 동안 스스로 다시 본다
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
    }

    /// 창 안을 그린다
    pub fn show(&self, ui: &mut egui::Ui) {
        let reason = match &self.shown {
            Shown::Nothing => Some(crate::i18n::preview_nothing()),
            Shown::Remote => Some(crate::i18n::preview_remote()),
            Shown::Loading => Some(crate::i18n::preview_loading()),
            Shown::Binary => Some(crate::i18n::preview_binary()),
            Shown::Failed => Some(crate::i18n::preview_failed()),
            Shown::Image(_) | Shown::Text(_) => None,
        };
        egui::Frame::new()
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                if let Some((path, _)) = &self.current
                    && let Some(name) = path.file_name()
                {
                    ui.label(egui::RichText::new(name.to_string_lossy()).color(theme::TEXT));
                    ui.add_space(6.0);
                }
                if let Some(reason) = reason {
                    ui.label(egui::RichText::new(reason).color(theme::TEXT_MUTED));
                    return;
                }
                match &self.shown {
                    Shown::Image(texture) => {
                        // 창 안에 비율을 지켜 맞춘다 — 원래보다 키우지는 않는다
                        let size = texture.size_vec2();
                        let room = ui.available_size();
                        let scale = (room.x / size.x).min(room.y / size.y).min(1.0);
                        ui.image((texture.id(), size * scale));
                    }
                    Shown::Text(text) => {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new(text.as_str()).color(theme::TEXT));
                            });
                    }
                    _ => {}
                }
            });
    }
}
