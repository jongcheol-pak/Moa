use super::*;
use eframe::egui;

/// 커서 자리에 그림 한 장을 그린다. 그릴 것이 없으면 아무 일도 하지 않는다.
///
/// Shift 를 든 채 로컬 항목을 끌면 그림 아래에 「이동」 표시를 붙인다 — 놓으면 옮긴다는
/// 뜻이다(FR-60). 그림은 놓일 자리를 모르므로 원격 패널 위에서도 붙는다(plan D9).
///
/// **HWND·실제 그리기가 걸려 테스트 비대상이다** — 수명 판정은 위 `next_item`이 맡는다
pub fn show(
    ctx: &egui::Context,
    icons: &mut IconCache,
    textures: &mut IconTextures,
    thumbs: &ThumbnailTextures,
    item: &DragItem,
) {
    let moving = matches!(item, DragItem::Local { .. }) && ctx.input(|input| input.modifiers.shift);
    let Some(pos) = ctx.pointer_interact_pos() else {
        return;
    };
    // 창 밖은 셸 드래그가 이어받는 구간이다 — 여기서 계속 그리면 그림이 둘이 된다
    if !ctx.input(|input| input.viewport_rect().contains(pos)) {
        return;
    }
    let Some(texture) = texture_for(ctx, icons, textures, thumbs, item) else {
        // 프레임당 텍스처 생성 상한에 걸린 프레임 — 다음 몇 프레임 안에 채워진다
        return;
    };
    // 목록·도크·대화 위에 떠야 하므로 자기 레이어를 쓴다. `interactable(false)`로 상호작용을
    // 끊어, 드롭 판정(`PanelState::take_drop`)이 이 그림에 가리지 않게 한다
    // 열쇠는 ASCII로 둔다 — 한글 열쇠는 `i18n`의 소스 훑기 시험이 화면 문구로 보아
    // 예외 목록(`EXEMPT_LITERALS`)에 손으로 등재해야 한다(`app.rs`의 `titlebar`·`status_bar`와 같은 표기)
    egui::Area::new(egui::Id::new("drag_preview"))
        .order(egui::Order::Tooltip)
        .interactable(false)
        .fixed_pos(pos + egui::vec2(CURSOR_OFFSET, CURSOR_OFFSET))
        .show(ctx, |ui| {
            let (rect, _) =
                ui.allocate_exact_size(egui::Vec2::splat(PREVIEW_PX), egui::Sense::hover());
            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            ui.painter().image(
                texture,
                rect,
                uv,
                egui::Color32::from_white_alpha(PREVIEW_ALPHA),
            );
            if moving {
                egui::Frame::new()
                    .fill(theme::CONTROL_BG)
                    .corner_radius(4)
                    .inner_margin(egui::Margin::symmetric(6, 2))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(format!(
                                "{} {}",
                                egui_phosphor::regular::ARROW_RIGHT,
                                crate::i18n::drag_moving()
                            ))
                            .color(theme::TEXT),
                        );
                    });
            }
        });
}

/// 이 항목에 쓸 텍스처 — **이미 올라와 있는 것만** 쓴다.
///
/// 썸네일이 있으면 그것, 없으면 형식 아이콘이다(창 밖으로 끌어낼 때와 같은 규칙 — plan D4).
/// 원격 항목은 끌기 시작 시점에 로컬에 파일이 없어 썸네일 자체가 없으므로 언제나 아이콘이다
pub(super) fn texture_for(
    ctx: &egui::Context,
    icons: &mut IconCache,
    textures: &mut IconTextures,
    thumbs: &ThumbnailTextures,
    item: &DragItem,
) -> Option<egui::TextureId> {
    // 썸네일은 파일만 — 폴더는 폴더 아이콘이 맞다 (목록과 같은 규칙)
    if let DragItem::Local {
        path,
        is_dir: false,
    } = item
        && let Some(tex) = thumbs.get(path)
    {
        return Some(tex.id());
    }
    let himl = icons.himl_for(IconSize::for_px(PREVIEW_PX));
    let ext = extension_of(item);
    // 로컬은 전체 경로를 함께 준다 — exe·lnk·ico는 파일마다 아이콘이 다르다.
    // **도장은 없다**(끄는 항목에 크기·시각이 없다) — 목록이 이미 같은 조회를 맡겨 대개 캐시에
    // 맞고, 없으면 확장자 아이콘으로 확정된다(여기서 워커에 맡기지 않는다)
    let index = match item {
        DragItem::Local { path, is_dir } => {
            let full = path.to_string_lossy();
            icons.icon_index(&ext, *is_dir, Some((&full, None))).index
        }
        DragItem::Remote { is_dir, .. } | DragItem::Zip { is_dir, .. } => {
            icons.icon_index(&ext, *is_dir, None).index
        }
    };
    textures.get(ctx, himl, index).map(|tex| tex.id())
}
