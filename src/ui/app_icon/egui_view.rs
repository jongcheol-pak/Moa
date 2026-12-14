use super::*;
use eframe::egui;

/// 창 아이콘(작업 표시줄·Alt+Tab)으로 쓸 이미지. 실패하면 `None` — OS 기본 아이콘이 쓰인다
pub fn icon_data() -> Option<egui::IconData> {
    let image = decode(ICO_BYTES, 64)?;
    Some(egui::IconData {
        rgba: image.rgba,
        width: image.width,
        height: image.height,
    })
}

/// 타이틀바에 그릴 텍스처. 한 번만 만들어 앱이 들고 있는다
pub fn load_texture(ctx: &egui::Context, size: u32) -> Option<egui::TextureHandle> {
    let image = decode(ICO_BYTES, size)?;
    let color = egui::ColorImage::from_rgba_unmultiplied(
        [image.width as usize, image.height as usize],
        &image.rgba,
    );
    Some(ctx.load_texture("app_icon", color, egui::TextureOptions::LINEAR))
}
