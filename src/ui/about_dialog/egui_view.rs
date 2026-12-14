use super::*;
use eframe::egui;

/// 정보 대화 — 열림 상태와 아이콘 텍스처만 든다.
///
/// 텍스처를 `close()`에서 버리지 않는 이유: 다시 열 때 같은 배율이면 그대로 쓴다
#[derive(Default)]
pub struct AboutDialog {
    pub(super) open: bool,
    /// 올려 둔 텍스처와 **그것을 만든 물리 픽셀 크기**
    pub(super) icon: Option<(egui::TextureHandle, u32)>,
}

impl AboutDialog {
    pub fn new() -> AboutDialog {
        AboutDialog::default()
    }

    pub fn open(&mut self) {
        self.open = true;
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    /// 대화를 그린다. 닫혀 있으면 아무것도 그리지 않는다
    pub fn show(&mut self, ctx: &egui::Context) {
        if !self.open {
            return;
        }
        let pixels_per_point = ctx.pixels_per_point();
        let icon = self.icon_texture(ctx, physical_icon_px(pixels_per_point));

        let buttons = [dialog::ButtonSpec::strong(i18n::close())];
        let shell = dialog::show(
            ctx,
            egui::Id::new("정보 대화"),
            BODY_WIDTH,
            &buttons,
            |ui| {
                show_body(ui, icon, pixels_per_point);
            },
        );
        if shell.clicked.is_some() || shell.should_close {
            self.close();
        }
    }

    /// 지금 배율에 맞는 텍스처를 돌려준다. 들고 있는 것이 다른 크기면 다시 만든다.
    ///
    /// 자산을 읽지 못하면 `None` — 아이콘 자리만 비우고 글자 줄은 그대로 그린다(타이틀바가
    /// 아이콘 없이도 자리를 잡는 것과 같은 처리)
    pub(super) fn icon_texture(
        &mut self,
        ctx: &egui::Context,
        physical: u32,
    ) -> Option<egui::TextureId> {
        if !cache_hit(self.icon.as_ref().map(|(_, size)| *size), physical) {
            let image = decode_icon(physical)?;
            let handle = ctx.load_texture("about_icon", image, egui::TextureOptions::LINEAR);
            self.icon = Some((handle, physical));
        }
        self.icon.as_ref().map(|(handle, _)| handle.id())
    }
}

/// 본문 — 아이콘과 그 아래 네 줄(이름·버전 / 저작권 / 라이선스 / 저장소)을 가운데에 세운다
pub(super) fn show_body(ui: &mut egui::Ui, icon: Option<egui::TextureId>, pixels_per_point: f32) {
    let line = ui.painter().layout_no_wrap(
        i18n::dynamic::about_version_line(),
        egui::FontId::proportional(NAME_FONT_PX),
        theme::TEXT,
    );
    // 아이콘이 없으면 그 자리도 간격도 두지 않는다 — 빈 96px이 남으면 대화가 비어 보인다
    let icon_block = if icon.is_some() {
        ICON_PX + ICON_TEXT_GAP
    } else {
        0.0
    };
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), icon_block + line.size().y),
        egui::Sense::hover(),
    );
    if let Some(icon) = icon {
        let placed = egui::Rect::from_center_size(
            egui::pos2(rect.center().x, rect.top() + ICON_PX / 2.0),
            egui::Vec2::splat(ICON_PX),
        );
        ui.painter().image(
            icon,
            snap_to_pixels(placed, pixels_per_point),
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
    }
    let line_left = rect.center().x - line.size().x / 2.0;
    ui.painter().galley(
        egui::pos2(line_left, rect.top() + icon_block),
        line,
        theme::TEXT,
    );
    show_meta_lines(ui);
}

/// 이름·버전 아래의 저작권·라이선스·저장소 세 줄 (FR-58).
///
/// 위의 둘과 달리 위젯으로 그린다 — 저장소 줄이 누를 수 있는 링크라 클릭을 받아야 하고,
/// 그것만 위젯으로 두면 나머지 두 줄과 줄 간격이 어긋난다.
///
/// 링크 색·밑줄은 egui 기본값을 그대로 쓴다 — 링크 하나를 위해 팔레트(`ui::theme`)에
/// 새 색을 만들지 않는다
pub(super) fn show_meta_lines(ui: &mut egui::Ui) {
    ui.add_space(META_GAP);
    ui.vertical_centered(|ui| {
        for text in [i18n::about_copyright(), i18n::about_license()] {
            ui.label(
                egui::RichText::new(text)
                    .size(META_FONT_PX)
                    .color(theme::TEXT_MUTED),
            );
        }
        let url = i18n::about_repository_url();
        // 스킴은 떼고 보인다 — 좁은 팝업에서 `https://`가 차지하는 자리가 아깝다
        let label = url.strip_prefix("https://").unwrap_or(url);
        ui.hyperlink_to(egui::RichText::new(label).size(META_FONT_PX), url);
    });
}

/// 자산을 `size`×`size` RGBA로 줄인다. 읽지 못하면 `None`
pub(super) fn decode_icon(size: u32) -> Option<egui::ColorImage> {
    let original = image::load_from_memory(ICON_ASSET).ok()?;
    let resized = original.resize_exact(size, size, image::imageops::FilterType::Lanczos3);
    let rgba = resized.to_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [size as usize, size as usize],
        rgba.as_raw(),
    ))
}

/// 사각형의 좌상단을 물리 픽셀 격자에 맞춘다 (D13).
///
/// 텍스처를 표시 크기와 같은 물리 크기로 만들어도 좌상단이 반픽셀 어긋난 자리에 놓이면
/// GPU가 이웃 픽셀에 걸쳐 섞어 그려, 애써 CPU에서 곱게 줄인 것이 다시 흐려진다
pub(super) fn snap_to_pixels(rect: egui::Rect, pixels_per_point: f32) -> egui::Rect {
    // NaN을 따로 거른다 — `<= 0.0`만 두면 NaN이 그 비교에서 거짓이 되어 가드를 통과하고,
    // 좌표가 통째로 NaN인 사각형이 나온다(`physical_icon_px`와 같은 방어)
    if !pixels_per_point.is_finite() || pixels_per_point <= 0.0 {
        return rect;
    }
    let snap = |value: f32| (value * pixels_per_point).round() / pixels_per_point;
    egui::Rect::from_min_size(egui::pos2(snap(rect.left()), snap(rect.top())), rect.size())
}
