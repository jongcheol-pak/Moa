//! 정보 대화 (FR-58).
//!
//! 타이틀바 설정 메뉴의 `정보`가 연다. 가운데에 앱 아이콘, 그 아래로 이름·버전 한 줄과
//! 저작권·라이선스·저장소 세 줄이 선다. 담는 것이 이것뿐이라 높이를 본문이 정한다 —
//! 그래서 `dialog::show_fixed`가 아니라 `dialog::show`를 쓴다.
//!
//! **아이콘은 표시할 물리 픽셀 크기로 CPU에서 줄여 올린다.** 256px 자산을 그대로 텍스처로
//! 올리고 96px 자리에 그리면 축소를 GPU가 하는데, 선형 필터는 인접 네 텍셀만 보므로 크게
//! 줄일 때 가장자리가 자글거린다(2026-08-19 사용자 지적). 화면 배율이 바뀌면 필요한 물리
//! 크기도 달라지므로 만든 크기를 함께 들고 다르면 다시 만든다.

/// 아이콘 원본 — 생성기(`examples/gen_app_icon.rs`)가 만든 256×256 PNG
const ICON_ASSET: &[u8] = include_bytes!("../../assets/app_icon_256.png");

/// 아이콘을 그릴 크기(논리 px) — 2026-08-19 사용자 결정
const ICON_PX: f32 = 96.0;
/// 아이콘과 이름·버전 줄 사이 (D12)
const ICON_TEXT_GAP: f32 = 16.0;
/// 이름·버전 줄의 글자 크기 (D12) — 설정·라이선스 대화의 제목과 같은 값이라
/// 이 앱에 새 치수를 만들지 않는다
const NAME_FONT_PX: f32 = 16.0;
/// 이름·버전 줄과 그 아래 세 줄 사이
const META_GAP: f32 = 8.0;
/// 저작권·라이선스·저장소 줄의 글자 크기 — 이름·버전보다 작게 두어 그쪽이 먼저 읽힌다
const META_FONT_PX: f32 = 12.0;
/// 본문 폭 (D5) — 96px 아이콘 좌우로 여백이 남는다. 프레임 폭은 여기에 셸의 여백이 더해진다
const BODY_WIDTH: f32 = 248.0;

#[derive(Default)]
pub struct AboutDialog {
    open: bool,
    icon: Option<(std::sync::Arc<gpui::RenderImage>, u32)>,
}

impl AboutDialog {
    pub fn open(&mut self) {
        self.open = true;
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    pub fn icon(&mut self, scale: f32) -> Option<std::sync::Arc<gpui::RenderImage>> {
        let physical = physical_icon_px(scale);
        if !cache_hit(self.icon.as_ref().map(|(_, size)| *size), physical) {
            let image = icon_image(physical)?;
            self.icon = Some((image, physical));
        }
        self.icon.as_ref().map(|(image, _)| image.clone())
    }
}

fn resized_rgba(size: u32) -> Option<image::RgbaImage> {
    let original = image::load_from_memory(ICON_ASSET).ok()?;
    Some(
        original
            .resize_exact(size, size, image::imageops::FilterType::Lanczos3)
            .to_rgba8(),
    )
}

fn icon_image(size: u32) -> Option<std::sync::Arc<gpui::RenderImage>> {
    let rgba = resized_rgba(size)?;
    let bgra: Vec<u8> = rgba
        .as_raw()
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|[r, g, b, a]| [*b, *g, *r, *a])
        .collect();
    let buffer = image::RgbaImage::from_raw(size, size, bgra)?;
    Some(std::sync::Arc::new(gpui::RenderImage::new(vec![
        image::Frame::new(buffer),
    ])))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AboutEvent {
    OpenRepository,
    Close,
}

pub type OnAbout = std::rc::Rc<dyn Fn(AboutEvent, &mut gpui::Window, &mut gpui::App)>;

pub fn view(
    icon: Option<std::sync::Arc<gpui::RenderImage>>,
    on: OnAbout,
    cx: &gpui::App,
) -> gpui::AnyElement {
    use crate::i18n;
    use crate::ui::dialog::{ButtonSpec, Dialog, modal};
    use gpui::{
        InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div,
        img, prelude::FluentBuilder, px,
    };
    use gpui_component::ActiveTheme;
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let link = theme.link;
    let url = i18n::about_repository_url();
    let shown = url.strip_prefix("https://").unwrap_or(url);
    let open = on.clone();
    let line = |selector: &'static str, text: &'static str| {
        div()
            .debug_selector(move || selector.into())
            .text_size(px(META_FONT_PX))
            .text_color(muted)
            .child(text)
    };
    let body = div()
        .w(px(BODY_WIDTH))
        .flex()
        .flex_col()
        .items_center()
        .when_some(icon, |body, icon| {
            body.child(
                img(gpui::ImageSource::Render(icon))
                    .debug_selector(|| "about-icon".into())
                    .size(px(ICON_PX))
                    .mb(px(ICON_TEXT_GAP)),
            )
        })
        .child(
            div()
                .debug_selector(|| "about-version".into())
                .text_size(px(NAME_FONT_PX))
                .child(i18n::dynamic::about_version_line()),
        )
        .child(div().h(px(META_GAP)))
        .child(line("about-copyright", i18n::about_copyright()))
        .child(line("about-license", i18n::about_license()))
        .child(
            div()
                .id("about-repository")
                .debug_selector(|| "about-repository".into())
                .text_size(px(META_FONT_PX))
                .text_color(link)
                .cursor_pointer()
                .child(shown)
                .on_click(move |_, window, cx| open(AboutEvent::OpenRepository, window, cx)),
        )
        .into_any_element();
    let buttons = [ButtonSpec::strong(i18n::close())];
    let close = on.clone();
    modal(
        Dialog {
            id: "about",
            title: gpui::SharedString::default(),
            width: BODY_WIDTH + 2.0 * crate::ui::dialog::BODY_MARGIN as f32,
            buttons: &buttons,
        },
        body,
        std::rc::Rc::new(move |_, window, cx| close(AboutEvent::Close, window, cx)),
        cx,
    )
}

/// 들고 있는 텍스처를 그대로 쓸 수 있는가 — 만든 물리 크기가 요청과 같을 때만이다
fn cache_hit(cached: Option<u32>, requested: u32) -> bool {
    cached == Some(requested)
}

/// 아이콘을 올릴 텍스처의 물리 픽셀 크기 — 표시 크기 × 화면 배율.
///
/// 1을 하한으로 두는 것은 비정상 배율(0 이하·NaN)에서 빈 텍스처를 만들지 않기 위해서다
fn physical_icon_px(pixels_per_point: f32) -> u32 {
    let physical = ICON_PX * pixels_per_point;
    if physical >= 1.0 {
        // 원본(256)보다 큰 값도 그대로 쓴다 — 배율 267% 이상에서는 확대가 되지만
        // 자글거림은 축소에서 생기므로 화질이 완만하게 무뎌질 뿐이다
        physical.round() as u32
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::settings::LanguageSetting;
    use crate::i18n;
    use crate::i18n::LanguageGuard;

    #[test]
    fn 이름과_버전을_한_줄로_잇는다() {
        let _guard = LanguageGuard::lock(LanguageSetting::Korean);
        let line = i18n::dynamic::about_version_line();
        // 한국어 화면이므로 이름도 한국어다 — 언어를 잠갔으니 기대값은 원문 리터럴로 적는다
        assert!(line.starts_with("모아 "), "이름이 앞에 선다: {line}");
        assert!(
            line.ends_with(env!("CARGO_PKG_VERSION")),
            "버전이 뒤에 붙는다: {line}"
        );
    }

    /// 세 줄이 카탈로그를 거치는가 — **소스 훑기 시험은 이것을 잡지 못한다**.
    ///
    /// `i18n`의 `화면_문구가_카탈로그를_거치지_않은_곳이_없다`는 한글이 든 리터럴만 보는데
    /// 이 셋은 전부 ASCII라, 이 파일에 그대로 박아도 그 시험은 통과한다. 그래서 값 자체를
    /// 두 언어에서 단언한다(둘이 같은 값인 것도 함께 지킨다)
    #[test]
    fn 저작권_라이선스_저장소_줄이_카탈로그에_있다() {
        for language in [LanguageSetting::Korean, LanguageSetting::English] {
            let _guard = LanguageGuard::lock(language);
            assert_eq!(i18n::about_copyright(), "Copyright (c) 2026 jongcheol-pak");
            assert_eq!(i18n::about_license(), "MIT License");
            assert_eq!(
                i18n::about_repository_url(),
                "https://github.com/jongcheol-pak/Moa"
            );
        }
    }

    #[test]
    fn 앱_이름은_언어를_따라_갈린다() {
        let korean = {
            let _guard = LanguageGuard::lock(LanguageSetting::Korean);
            i18n::app_name()
        };
        let english = {
            let _guard = LanguageGuard::lock(LanguageSetting::English);
            i18n::app_name()
        };
        assert_eq!(korean, "모아");
        assert_eq!(english, "MOA");
    }

    #[test]
    fn 자산은_256px_정사각이다() {
        let image = image::load_from_memory(ICON_ASSET).expect("자산을 읽지 못했다");
        assert_eq!((image.width(), image.height()), (256, 256));
    }

    #[test]
    fn 같은_크기는_다시_만들지_않는다() {
        assert!(cache_hit(Some(96), 96));
        assert!(!cache_hit(Some(96), 192), "배율이 바뀌면 다시 만든다");
        assert!(!cache_hit(None, 96), "아직 만든 적이 없으면 만든다");
    }

    #[test]
    fn 물리_크기는_배율을_따른다() {
        assert_eq!(physical_icon_px(1.0), 96);
        assert_eq!(physical_icon_px(1.5), 144);
        assert_eq!(physical_icon_px(2.0), 192);
    }

    #[test]
    fn 비정상_배율에도_크기가_1_이상이다() {
        assert_eq!(physical_icon_px(0.0), 1);
        assert_eq!(physical_icon_px(-1.0), 1);
        assert_eq!(physical_icon_px(f32::NAN), 1);
    }

    #[test]
    fn 닫힌_대화는_열림_상태가_아니다() {
        assert!(!AboutDialog::default().is_open());
    }

    #[test]
    fn 열고_닫으면_상태가_따라온다() {
        let mut dialog = AboutDialog::default();
        dialog.open();
        assert!(dialog.is_open());
        dialog.close();
        assert!(!dialog.is_open());
    }

    #[test]
    fn 요청한_크기로_줄여_준다() {
        for size in [96, 144, 192] {
            let image = resized_rgba(size).expect("아이콘을 줄이지 못했다");
            assert_eq!((image.width(), image.height()), (size, size));
        }
    }

    #[test]
    fn 배율이_바뀌면_아이콘을_다시_만든다() {
        let mut dialog = AboutDialog::default();
        let first = dialog.icon(1.0).expect("아이콘");
        let same = dialog.icon(1.0).expect("아이콘");
        assert!(
            std::sync::Arc::ptr_eq(&first, &same),
            "같은 배율인데 다시 만들었다"
        );
        let bigger = dialog.icon(2.0).expect("아이콘");
        assert!(
            !std::sync::Arc::ptr_eq(&first, &bigger),
            "배율이 바뀌었는데 그대로다"
        );
    }
}
