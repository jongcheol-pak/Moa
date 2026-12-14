use super::*;
use eframe::egui;

#[test]
pub(super) fn 닫힌_대화는_열림_상태가_아니다() {
    let dialog = AboutDialog::new();
    assert!(!dialog.is_open());
}

#[test]
pub(super) fn 열고_닫으면_상태가_따라온다() {
    let mut dialog = AboutDialog::new();
    dialog.open();
    assert!(dialog.is_open());
    dialog.close();
    assert!(!dialog.is_open());
}

/// 닫힌 대화가 아무것도 그리지 않는지 — `show`의 첫 줄이 그 가드다.
///
/// `egui::Context`를 만들어 한 프레임 돌려 셰이프가 하나도 나오지 않는 것으로 잰다
/// (라이선스·설정 대화가 쓰는 것과 같은 기법)
#[test]
pub(super) fn 닫혀_있으면_아무것도_그리지_않는다() {
    let ctx = egui::Context::default();
    let mut dialog = AboutDialog::new();
    let output = ctx.run_ui(Default::default(), |ctx| dialog.show(ctx));
    assert!(!dialog.is_open());
    let shapes: usize = output
        .shapes
        .iter()
        .filter(|shape| !matches!(shape.shape, egui::epaint::Shape::Noop))
        .count();
    assert_eq!(shapes, 0, "닫힌 대화가 무언가를 그렸다");
}

/// 열린 대화는 실제로 그린다 — 위 시험이 "그리지 않는다"만 재면 `show` 전체가
/// 죽어 있어도 통과한다. 아이콘 텍스처를 올리는 경로도 여기서 함께 돈다.
///
/// **두 프레임을 돌린다** — egui의 떠 있는 영역은 첫 프레임에 크기를 재고 그 다음
/// 프레임에 자리를 잡아 그린다(첫 프레임만 재면 셰이프가 0으로 나온다)
#[test]
pub(super) fn 열려_있으면_그린다() {
    let ctx = egui::Context::default();
    let mut dialog = AboutDialog::new();
    dialog.open();
    let _first = ctx.run_ui(Default::default(), |ctx| dialog.show(ctx));
    let output = ctx.run_ui(Default::default(), |ctx| dialog.show(ctx));
    assert!(dialog.is_open(), "그리는 것만으로 닫히지 않는다");
    let shapes: usize = output
        .shapes
        .iter()
        .filter(|shape| !matches!(shape.shape, egui::epaint::Shape::Noop))
        .count();
    assert!(shapes > 0, "열린 대화가 아무것도 그리지 않았다");
    // 아이콘 텍스처가 실제로 올라갔는가 — 이 경로가 죽으면 이름만 뜬다
    assert!(dialog.icon.is_some(), "아이콘 텍스처가 만들어지지 않았다");
}

/// 열린 대화에 네 줄이 모두 그려지는가.
///
/// 셰이프 **개수**가 아니라 그려진 **글자**를 본다 — 개수만 세면 무엇이 빠졌는지 모른다
#[test]
pub(super) fn 열면_이름_저작권_라이선스_저장소가_모두_그려진다() {
    let _guard = LanguageGuard::lock(LanguageSetting::Korean);
    let ctx = egui::Context::default();
    let mut dialog = AboutDialog::new();
    dialog.open();
    // 떠 있는 영역은 첫 프레임에 크기를 재고 다음 프레임에 그린다
    let _first = ctx.run_ui(Default::default(), |ctx| dialog.show(ctx));
    let output = ctx.run_ui(Default::default(), |ctx| dialog.show(ctx));

    let mut drawn = String::new();
    for shape in &output.shapes {
        collect_text(&shape.shape, &mut drawn);
    }
    let url = i18n::about_repository_url();
    let link_label = url
        .strip_prefix("https://")
        .expect("주소는 https로 시작한다");
    for expected in [
        i18n::dynamic::about_version_line().as_str(),
        i18n::about_copyright(),
        i18n::about_license(),
        link_label,
    ] {
        assert!(drawn.contains(expected), "{expected:?}가 그려지지 않았다");
    }
}

/// 그려진 셰이프에서 글자만 모은다 — 중첩된 `Shape::Vec`도 훑는다
pub(super) fn collect_text(shape: &egui::epaint::Shape, out: &mut String) {
    match shape {
        egui::epaint::Shape::Text(text) => out.push_str(text.galley.text()),
        egui::epaint::Shape::Vec(shapes) => {
            for shape in shapes {
                collect_text(shape, out);
            }
        }
        _ => {}
    }
}

#[test]
pub(super) fn 요청한_크기로_줄여_준다() {
    for size in [96, 192] {
        let image = decode_icon(size).expect("자산을 줄이지 못했다");
        assert_eq!(image.size, [size as usize, size as usize]);
        // RGBA 네 채널이 모두 담겼는가 — 크기만 맞고 내용이 비면 화면이 투명해진다
        assert_eq!(image.pixels.len(), (size * size) as usize);
    }
}

#[test]
pub(super) fn 격자에_맞추면_좌상단이_정수_물리_픽셀에_선다() {
    let rect = egui::Rect::from_min_size(egui::pos2(10.3, 20.6), egui::Vec2::splat(96.0));
    let snapped = snap_to_pixels(rect, 2.0);
    assert_eq!(snapped.left() * 2.0, (snapped.left() * 2.0).round());
    assert_eq!(snapped.top() * 2.0, (snapped.top() * 2.0).round());
    // 크기는 건드리지 않는다 — 텍스처와 같은 크기를 유지해야 확대·축소가 없다
    assert_eq!(snapped.size(), rect.size());
}

#[test]
pub(super) fn 비정상_배율이면_그대로_둔다() {
    let rect = egui::Rect::from_min_size(egui::pos2(10.3, 20.6), egui::Vec2::splat(96.0));
    assert_eq!(snap_to_pixels(rect, 0.0), rect);
    assert_eq!(snap_to_pixels(rect, -1.0), rect);
    // NaN은 어떤 비교에서도 거짓이라 가드를 잘못 쓰면 좌표가 통째로 NaN이 된다
    assert_eq!(snap_to_pixels(rect, f32::NAN), rect);
}
