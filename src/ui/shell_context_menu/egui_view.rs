use super::*;
use eframe::egui;

impl VirtualSubmenu {
    /// 그 줄에 그릴 아이콘 (phosphor — 프로젝트 아이콘 규약)
    pub(super) fn glyph(self) -> &'static str {
        match self {
            VirtualSubmenu::Extensions => egui_phosphor::regular::PUZZLE_PIECE,
            VirtualSubmenu::Compress => egui_phosphor::regular::FILE_ZIP,
            VirtualSubmenu::Extract => egui_phosphor::regular::FILE_ARCHIVE,
            VirtualSubmenu::Upload => egui_phosphor::regular::UPLOAD_SIMPLE,
        }
    }
}

impl AppMenuItem {
    /// 그 줄에 그릴 아이콘 (phosphor — 프로젝트 아이콘 규약)
    pub(super) fn glyph(self) -> &'static str {
        match self {
            AppMenuItem::OpenInNewTab => egui_phosphor::regular::ARROW_SQUARE_OUT,
            AppMenuItem::AddFavorite => egui_phosphor::regular::STAR,
            AppMenuItem::Paste => egui_phosphor::regular::CLIPBOARD,
            AppMenuItem::BulkRename => egui_phosphor::regular::PENCIL_LINE,
        }
    }
}

impl MenuAction {
    /// 그 자리에 그릴 아이콘 (phosphor — 프로젝트 아이콘 규약)
    pub(super) fn glyph(self) -> &'static str {
        match self {
            MenuAction::Cut => egui_phosphor::regular::SCISSORS,
            MenuAction::Copy => egui_phosphor::regular::COPY,
            MenuAction::Rename => egui_phosphor::regular::PENCIL,
            MenuAction::Delete => egui_phosphor::regular::TRASH,
        }
    }
}

/// 메뉴 한 판을 그린다 — 고른 것을 값으로 돌려준다 (FR-8).
///
/// `rows`는 셸 줄·앱 줄·구분선·`앱 확장` 머리가 섞인 [`ShellMenuRow`] 목록이고, `icons`는
/// **셸이 준 원래 목록**과 1:1로 정렬된 아이콘 캐시다.
///
/// **둘의 차례는 같지 않다** — `ui::app::shell_menu::arrange`가 표준 차례로 재정렬하고 앱
/// 줄을 끼우기 때문이다. 아이콘은 반드시 각 [`ShellMenuRow::Shell`]의 `origin`으로 찾는다
/// (`icons.row(줄 번호)`로 찾으면 모든 줄에 엉뚱한 그림이 붙는다)
pub fn show(
    ui: &mut egui::Ui,
    state: MenuState,
    rows: &[ShellMenuRow],
    icons: &MenuIcons,
    max_height: f32,
) -> Option<(ShellMenuPick, f32)> {
    // 팝업을 여는 자리에서 공통 항목 스타일을 세운다 (AGENTS 「팝업 메뉴 한 줄」).
    // 하위 메뉴는 부모 스타일을 잇지 않는 별도 `Area`라 거기서도 따로 부른다
    theme::menu_style(ui);
    ui.set_width(menu_width(ui.ctx()));

    // 고른 값과 **그 줄의 위쪽 y** — 하위 팝업을 그 높이에 띄우는 데 쓴다 (2026-08-26).
    // 아이콘 줄과 `기본 메뉴` 줄에는 하위 메뉴가 없어 그 값이 쓰이지 않지만, 반환 모양을
    // 하나로 두는 편이 호출부에서 갈래를 나누지 않아 짧다
    let mut picked: Option<(ShellMenuPick, f32)> = None;
    if let Some(action) = action_row(ui, state) {
        picked = Some((ShellMenuPick::Action(action), ui.min_rect().top()));
    }
    ui.separator();

    // **항목이 화면 높이를 넘으면 그 부분만 세로로 굴린다** — 아이콘 줄과 마지막 줄은
    // 제자리에 남는다. 확장이 많이 깔린 PC에서는 목록이 화면보다 길어진다
    // 아이콘 줄·구분선 둘·마지막 줄이 쓰는 만큼을 빼고 남는 자리가 목록 몫이다.
    // 아무리 좁아도 한 줄은 보인다 — 0이 되면 무엇이 있는지조차 알 수 없다
    let 고정_높이 = ACTION_ROW_HEIGHT + SEPARATOR_HEIGHT * 2.0 + theme::MENU_ITEM_HEIGHT;
    let 목록_높이 = (max_height - 고정_높이).max(theme::MENU_ITEM_HEIGHT);
    egui::ScrollArea::vertical()
        .max_height(목록_높이)
        .show(ui, |ui| {
            // 스크롤 영역은 자식 `Ui`라 부모 스타일을 잇지만, **이어받는지에 기대지 않고**
            // 다시 세운다 — 값은 같고 부작용이 없어 비용이 없다(AGENTS가 재호출을 못 박는
            // 것은 별도 `Area`인 하위 메뉴이며, 여기는 그보다 넓게 잡은 것이다)
            theme::menu_style(ui);
            ui.set_width(menu_width(ui.ctx()));
            for row in rows {
                if let Some(pick) = draw_row(ui, row, icons) {
                    picked = Some(pick);
                }
            }
        });

    ui.separator();
    // 이 줄에도 하위 메뉴가 없으므로 마우스가 얹히면 펼쳐 둔 것을 접는다 — 목록의 다른
    // 줄로 간 것과 같다. **판정은 `draw_row`와 같은 `pick_for`를 쓴다** — 여기만 따로
    // 쓰면 누름·얹힘 순서가 두 곳에서 갈릴 수 있고 그 갈림을 잡을 시험이 없다.
    //
    // 이 줄과 목록 줄에 마우스가 동시에 있을 수 없어 순서가 결과를 바꾸지 않지만,
    // 먼저 그려진 목록 쪽을 우선해 둔다
    let hit = widgets::menu_row_rich(
        ui,
        MenuRowIcon::Glyph(egui_phosphor::regular::ARROW_SQUARE_OUT),
        crate::i18n::menu_default(),
        "",
        false,
        true,
    );
    picked = picked.or(pick_for(hit, None, ShellMenuPick::ShowMore).map(|pick| (pick, hit.top)));
    picked
}

/// 줄 하나를 그린다 — 종류마다 아이콘·화살표·고른 값이 다르다 (FR-8 재개정).
///
/// **하위 메뉴가 있는 줄은 마우스가 얹히기만 해도 펼친다**(2026-08-26 사용자 요청) — 판정은
/// [`pick_for`]가 한다.
///
/// **고른 값과 함께 그 줄의 위쪽 y를 돌려준다** — 하위 팝업을 그 높이에 띄우기 위해서다
/// (2026-08-26). 그리는 자리만이 그 값을 알고, `Response.rect`가 이미 갖고 있다
pub(super) fn draw_row(
    ui: &mut egui::Ui,
    row: &ShellMenuRow,
    icons: &MenuIcons,
) -> Option<(ShellMenuPick, f32)> {
    match row {
        ShellMenuRow::Separator => {
            ui.separator();
            None
        }
        // 아이콘은 **셸이 준 원래 자리**로 찾는다 — 재정렬 뒤의 자리로 찾으면 어긋난다
        ShellMenuRow::Shell {
            item,
            origin,
            glyph,
        } => {
            let hit = widgets::menu_row_rich(
                ui,
                icons.row(*origin, *glyph),
                &item.label,
                &item.shortcut,
                item.submenu.is_some(),
                item.enabled,
            );
            // **흐린 줄은 얹혀도 펼치지 않는다** — 누를 수 없는 것이 마우스만 스쳐도 열리면
            // 앞뒤가 맞지 않고, 그 하위 팝업의 줄들은 각자 활성이라 실행까지 이어진다.
            // 누름은 `MenuRowHit`이 이미 걸러 두지만 얹힘은 비활성 줄에서도 참이다
            let expand = if item.enabled {
                item.submenu.map(ShellMenuPick::Expand)
            } else {
                None
            };
            pick_for(hit, expand, ShellMenuPick::Command(item.id)).map(|pick| (pick, hit.top))
        }
        ShellMenuRow::App { item, enabled } => {
            let hit = widgets::menu_row_rich(
                ui,
                MenuRowIcon::Glyph(item.glyph()),
                item.label(),
                item.shortcut(),
                false,
                *enabled,
            );
            pick_for(hit, None, ShellMenuPick::App(*item)).map(|pick| (pick, hit.top))
        }
        ShellMenuRow::Virtual { kind, enabled } => {
            let hit = widgets::menu_row_rich(
                ui,
                MenuRowIcon::Glyph(kind.glyph()),
                kind.label(),
                "",
                true,
                *enabled,
            );
            // 비활성이면 펼치지 않는다 — 셸 줄이 이미 그렇게 한다(위 `Shell` 갈래)
            let expand = enabled.then_some(ShellMenuPick::ExpandVirtual(*kind));
            pick_for(
                hit,
                expand,
                // 하위 메뉴 머리는 눌러도 「펼치기」다 — 실행할 명령이 따로 없다
                ShellMenuPick::ExpandVirtual(*kind),
            )
            .map(|pick| (pick, hit.top))
        }
        ShellMenuRow::Loading => {
            // **얹혀도 아무것도 내지 않는다** — 누를 것도 펼칠 것도 없는 자리 표시다
            widgets::menu_row_rich(
                ui,
                MenuRowIcon::Blank,
                crate::i18n::shell_menu_loading(),
                "",
                false,
                false,
            );
            None
        }
    }
}

/// 셸이 준 아이콘을 egui 텍스처로 올려 두는 자리 (FR-8).
///
/// **메뉴가 닫히면 함께 버린다** — 그 메뉴 한 판에서만 쓰는 그림이라 앱 수명 내내 들고 있을
/// 이유가 없다(목록 아이콘을 캐시하는 `ui::icon_tex`와 그 점이 다르다. 그쪽은 같은 확장자가
/// 수천 줄이라 캐시가 곧 성능이다).
///
/// 차례는 `items`와 같다 — 줄 번호로 찾는다
pub struct MenuIcons {
    pub(super) textures: Vec<Option<egui::TextureHandle>>,
}

impl MenuIcons {
    /// 줄들의 아이콘을 텍스처로 올린다.
    ///
    /// 셸이 아이콘을 주지 않았거나 올리지 못한 자리는 `None`이고, 그 줄은 아이콘 없이
    /// 그려진다(열은 그대로 자리를 지킨다)
    pub fn build(ctx: &egui::Context, items: &[ShellMenuItem]) -> MenuIcons {
        let textures = items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let (width, height, bgra) = item.icon.clone()?;
                if width <= 0 || height <= 0 {
                    return None;
                }
                let image = bgra_to_color_image(width as usize, height as usize, bgra);
                // 이름에 줄 번호를 넣어 같은 판의 아이콘끼리 덮어쓰지 않게 한다
                Some(ctx.load_texture(
                    format!("shell_menu_icon_{index}"),
                    image,
                    egui::TextureOptions::LINEAR,
                ))
            })
            .collect();
        MenuIcons { textures }
    }

    /// 그 줄에 그릴 아이콘 — **셸이 준 그림이 우선이고 `glyph`는 그것이 없을 때의 대체다**.
    ///
    /// 셸 비트맵을 앱 글리프로 덮지 않는 이유는 그쪽이 **그 항목의 진짜 아이콘**이기 때문이다
    /// (2026-08-26 D1). 판정을 그리는 자리가 아니라 여기 두는 것은 `draw_row`가 고른 값만
    /// 돌려주어 **어느 아이콘을 그렸는지 시험에서 관측할 수 없기** 때문이다
    pub(super) fn row(
        &self,
        index: usize,
        glyph: Option<crate::ui::icon::Icon>,
    ) -> MenuRowIcon<'_> {
        match self.textures.get(index).and_then(|slot| slot.as_ref()) {
            Some(texture) => MenuRowIcon::Texture(texture),
            None => match glyph {
                Some(glyph) => MenuRowIcon::Glyph(crate::ui::egui_view::glyph(glyph)),
                // 아이콘이 없어도 **열은 남긴다** — 이 메뉴에는 아이콘 있는 줄이 섞여 있다
                None => MenuRowIcon::Blank,
            },
        }
    }

    /// 그림이 하나도 없는 빈 캐시 — 시험에서 하위 메뉴 상태를 세울 때 쓴다.
    ///
    /// **`build`는 `egui::Context`를 요구한다** — 아이콘과 무관한 판정(어느 하위 메뉴가
    /// 펼쳐졌는가)을 시험하는 데 그것까지 세우는 것은 과하다
    #[cfg(test)]
    pub fn for_test() -> MenuIcons {
        MenuIcons {
            textures: Vec::new(),
        }
    }

    /// 고른 자리들만 뽑아 새 캐시를 만든다 — `앱 확장` 하위 메뉴가 쓴다 (FR-8 재개정).
    ///
    /// 그 하위 메뉴의 줄들은 부모 목록에서 골라낸 것이라 **자리가 0부터 다시 매겨진다**.
    /// 부모 캐시를 그대로 넘기면 그 새 자리로 찾게 되어 아이콘이 어긋난다.
    ///
    /// 텍스처 핸들은 참조 계수라 복제가 그림을 다시 올리지 않는다
    pub fn subset(&self, origins: &[usize]) -> MenuIcons {
        MenuIcons {
            textures: origins
                .iter()
                .map(|&origin| self.textures.get(origin).cloned().flatten())
                .collect(),
        }
    }
}

/// 메뉴를 팝업으로 띄운다 — 고른 것과 그 팝업이 차지한 자리를 함께 돌려준다 (FR-8).
///
/// **프레임을 여는 것도 이 모듈이 한다** — 그래야 프레임 모양(모서리·채움·테두리)과 그 안의
/// 줄 모양이 한 곳에서 정해진다. 부르는 쪽(`ui::app`)은 자리와 상태만 준다
pub fn show_popup(
    ctx: &egui::Context,
    id: egui::Id,
    at: egui::Pos2,
    state: MenuState,
    rows: &[ShellMenuRow],
    icons: &MenuIcons,
    max_height: f32,
) -> (Option<(ShellMenuPick, f32)>, egui::Rect) {
    let mut picked = None;
    let response = egui::Area::new(id)
        .order(egui::Order::Foreground)
        .fixed_pos(at)
        .show(ctx, |ui| {
            // 모서리는 적지 않는다 — `Frame::menu`가 테마의 공통 값을 읽는다
            // (`theme::MENU_CORNER_RADIUS`)
            egui::Frame::menu(ui.style())
                .fill(theme::SURFACE_BG)
                .stroke(egui::Stroke::new(
                    theme::MENU_FRAME_STROKE,
                    theme::PANE_BORDER,
                ))
                .show(ui, |ui| {
                    picked = show(ui, state, rows, icons, max_height);
                });
        })
        .response;
    (picked, response.rect)
}

/// 하위 메뉴를 팝업으로 띄운다 — 부모 오른쪽에 붙는다 (FR-8)
pub fn show_submenu_popup(
    ctx: &egui::Context,
    id: egui::Id,
    at: egui::Pos2,
    zip_row: bool,
    items: &[ShellMenuItem],
    icons: &MenuIcons,
) -> (Option<ShellMenuPick>, egui::Rect) {
    let mut picked = None;
    let response = egui::Area::new(id)
        .order(egui::Order::Foreground)
        .fixed_pos(at)
        .show(ctx, |ui| {
            egui::Frame::menu(ui.style())
                .fill(theme::SURFACE_BG)
                .stroke(egui::Stroke::new(
                    theme::MENU_FRAME_STROKE,
                    theme::PANE_BORDER,
                ))
                .show(ui, |ui| {
                    picked = show_submenu(ui, zip_row, items, icons);
                });
        })
        .response;
    (picked, response.rect)
}

/// 이 메뉴가 쓸 폭 — **아이콘 줄의 이름을 실제로 재서 정한다** (FR-8).
///
/// 칸이 균등하게 나뉘므로 한 칸이 `폭 / 칸 수`이고, 그 안에 가장 긴 이름이 줄지 않고
/// 들어가야 한다. **상수로 어림하지 않는 이유**: 이름은 언어에 따라 길이가 달라지고
/// (`이름 바꾸기` ↔ `Rename`) 글꼴·배율에 따라서도 달라진다. 어림값을 두 번 고쳤는데
/// 두 번 다 잘렸다(2026-08-22 사용자 보고 — 260px, 340px).
///
/// 최소 폭 아래로는 내려가지 않는다 — 이름이 짧은 언어에서 메뉴가 옹색해지지 않게 한다
pub fn menu_width(ctx: &egui::Context) -> f32 {
    let font = egui::FontId::proportional(ACTION_LABEL_PX);
    let 가장_긴 = MenuAction::ALL
        .iter()
        .map(|action| {
            ctx.fonts_mut(|fonts| {
                fonts
                    .layout_no_wrap(action.tooltip().to_owned(), font.clone(), theme::TEXT)
                    .size()
                    .x
            })
        })
        .fold(0.0_f32, f32::max);
    width_for(가장_긴)
}

/// 위쪽 아이콘 줄 — 칸을 균등하게 나눈다
pub(super) fn action_row(ui: &mut egui::Ui, state: MenuState) -> Option<MenuAction> {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), ACTION_ROW_HEIGHT),
        egui::Sense::hover(),
    );
    let width = rect.width() / MenuAction::ALL.len() as f32;
    let mut picked = None;
    for (index, action) in MenuAction::ALL.iter().enumerate() {
        let 칸 = egui::Rect::from_min_size(
            egui::pos2(rect.left() + width * index as f32, rect.top()),
            egui::vec2(width, rect.height()),
        );
        let enabled = state.enabled(*action);
        let response = ui.interact(
            칸,
            // 위젯 열쇠는 **화면 언어를 따르지 않는다** — 언어를 바꾸면 상태가 끊긴다
            // (AGENTS 「화면 문구」의 그 예외)
            ui.id().with(("shell_menu_action", index)),
            if enabled {
                egui::Sense::click()
            } else {
                egui::Sense::hover()
            },
        );
        if enabled && response.hovered() {
            // 삭제만 파괴색으로 얹는다 — 되돌리기 어려운 것이 눈에 띄어야 한다
            let 채움 = if *action == MenuAction::Delete {
                theme::MENU_HOT_DANGER
            } else {
                theme::MENU_HOT
            };
            ui.painter()
                .rect_filled(칸.shrink(2.0), theme::MENU_ITEM_CORNER_RADIUS, 채움);
        }
        let 색 = if enabled {
            theme::TEXT
        } else {
            theme::TEXT_DIM
        };
        // 아이콘은 위, 이름은 그 아래 — 둘을 한 덩어리로 칸 가운데에 세운다
        let 덩어리_높이 = ACTION_ICON_PX + ACTION_LABEL_GAP + ACTION_LABEL_PX;
        let 위 = 칸.center().y - 덩어리_높이 / 2.0;
        ui.painter().text(
            egui::pos2(칸.center().x, 위 + ACTION_ICON_PX / 2.0),
            egui::Align2::CENTER_CENTER,
            action.glyph(),
            egui::FontId::proportional(ACTION_ICON_PX),
            색,
        );
        // 칸보다 긴 이름은 끝을 줄인다 — 넘치면 옆 칸 이름과 붙어 읽을 수 없다.
        // `painter.layout`은 폭을 **줄바꿈 폭**으로 보므로 한 줄로 못 박고 자른다
        let mut job = egui::text::LayoutJob::simple(
            action.tooltip().to_owned(),
            egui::FontId::proportional(ACTION_LABEL_PX),
            색,
            칸.width() - ACTION_LABEL_PAD_X * 2.0,
        );
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        job.halign = egui::Align::Center;
        let galley = ui.painter().layout_job(job);
        ui.painter().galley(
            egui::pos2(칸.center().x, 위 + ACTION_ICON_PX + ACTION_LABEL_GAP),
            galley,
            색,
        );
        // 이름이 줄에 보이지만 툴팁도 남긴다 — 칸이 좁아 이름이 잘리는 언어가 있다
        let response = response.on_hover_text(action.tooltip());
        if enabled && response.clicked() {
            picked = Some(*action);
        }
    }
    picked
}

/// 이 메뉴가 차지할 크기 — 화면 밖으로 나가지 않게 미리 재는 데 쓴다.
///
/// **프레임 여백까지 더한 값이다** — 화면 밖 보정은 실제로 차지하는 자리를 알아야 한다.
/// 그 여백은 `ui::menu::menu_frame_pad`가 잰다(원격 메뉴·트리 메뉴와 같은 값).
///
/// **줄 사이 간격을 스타일에서 읽는 이유**: egui는 위젯을 하나 놓을 때마다 `item_spacing.y`를
/// 더하는데, 그 값을 상수로 적어 두면 스타일이 바뀔 때 조용히 어긋난다. 실제로 그것을 빼고
/// 세었더니 줄마다 3px씩 모자랐다.
///
/// `Ui`가 아닌 `Context`를 받는다 — 메뉴를 **열기 전에** 자리를 정해야 하는 `ui::app`이
/// 유일한 호출처이고, 그 자리엔 아직 `Ui`가 없다
pub fn menu_size_at(ctx: &egui::Context, rows: &[ShellMenuRow]) -> egui::Vec2 {
    let (항목, 구분선) = count_rows(rows);
    let style = ctx.style_of(ctx.theme());
    let inner = egui::vec2(
        menu_width(ctx),
        menu_height(항목, 구분선, style.spacing.item_spacing.y),
    );
    inner + crate::ui::menu::menu_frame_pad(&style)
}

/// 하위 메뉴가 차지할 크기 — 아이콘 줄도 마지막 줄도 없는 **줄 목록뿐**이다 (FR-8 재개정).
///
/// [`menu_size_at`]과 갈라 둔 이유는 **재는 대상이 다르기** 때문이다 — 그쪽은 부모 메뉴의
/// [`ShellMenuRow`] 목록을 받고 아이콘 줄·구분선·마지막 줄을 더하는데, 하위 메뉴에는 그
/// 셋이 없고 받는 것도 셸 항목 목록이다
pub fn submenu_size_at(ctx: &egui::Context, zip_row: bool, items: &[ShellMenuItem]) -> egui::Vec2 {
    let 구분선 = items.iter().filter(|item| item.separator).count();
    // **`Zip 파일` 줄을 함께 센다** — 그리는 쪽(`show_submenu`)이 세우는 줄이라 `items`에
    // 없다. 빠뜨리면 높이가 한 줄 모자라 화면 가장자리 보정이 어긋난다
    let 항목 = items.len() - 구분선 + usize::from(zip_row);
    let style = ctx.style_of(ctx.theme());
    let gap = style.spacing.item_spacing.y;
    let inner = egui::vec2(
        menu_width(ctx),
        theme::MENU_ITEM_HEIGHT * 항목 as f32
            + SEPARATOR_HEIGHT * 구분선 as f32
            + gap * (items.len() + usize::from(zip_row)).saturating_sub(1) as f32,
    );
    inner + crate::ui::menu::menu_frame_pad(&style)
}

/// 하위 메뉴 한 판을 그린다 — 아이콘 줄도 `기본 메뉴`도 없는 **줄 목록뿐**이다.
///
/// 그 둘은 부모 메뉴의 것이라 하위에 다시 두면 같은 것이 두 번 보인다.
///
/// `zip_row`가 참이면 맨 앞에 **Windows 기본 압축** 줄을 세운다 — `다음으로 압축` 하위에서만
/// 참이다. 그 항목은 셸 메뉴로 오지 않아 `items`에 담을 수 없고(D13-3), 여기서 세우는 것이
/// 하위 메뉴 그리기를 두 벌로 나누지 않는 가장 짧은 길이다
pub fn show_submenu(
    ui: &mut egui::Ui,
    zip_row: bool,
    items: &[ShellMenuItem],
    icons: &MenuIcons,
) -> Option<ShellMenuPick> {
    // 하위 메뉴는 부모 스타일을 잇지 않는 **별도 `Area`**라 여기서 다시 세운다
    // (AGENTS 「팝업 메뉴 한 줄」)
    theme::menu_style(ui);
    ui.set_width(menu_width(ui.ctx()));
    let mut picked = None;
    if zip_row
        && widgets::menu_row_rich(
            ui,
            MenuRowIcon::Glyph(egui_phosphor::regular::FILE_ZIP),
            crate::i18n::menu_compress_zip(),
            "",
            false,
            true,
        )
        .clicked
    {
        picked = Some(ShellMenuPick::CompressZip);
    }
    for (index, item) in items.iter().enumerate() {
        if item.separator {
            ui.separator();
            continue;
        }
        // **얹힘은 보지 않는다** — 이 판은 이미 펼쳐진 하위 메뉴라 여기서 접기를 내면
        // 자기 자신을 닫는다. 두 단계까지만 펴므로 여기서 더 펼칠 것도 없다
        if widgets::menu_row_rich(
            ui,
            // 하위 메뉴 줄에는 앱 글리프를 주지 않는다 — 이 판은 `앱 확장`과 셸 하위
            // 메뉴라 D2의 대상 밖이다
            icons.row(index, None),
            &item.label,
            &item.shortcut,
            // **두 단계까지만 편다** — 셸 메뉴가 그보다 깊은 경우는 드물고, 더 펼치면
            // 어느 것이 열려 있는지 화면에서 읽기 어렵다
            false,
            item.enabled,
        )
        .clicked
        {
            picked = Some(ShellMenuPick::Command(item.id));
        }
    }
    picked
}

/// 업로드 하위 메뉴를 그린다 — 연결된 원격 탭들 (2026-08-28).
///
/// **셸 항목을 그리는 `show_submenu`와 나눠 둔다** — 앞의 셋(`앱 확장`·압축·해제)은 재료가
/// `ShellMenuItem`이지만 이것은 앱이 모은 글자 목록이다. 억지로 한 함수에 넣으려면 `id`가
/// 셸 명령 번호인 척해야 하고, 그러면 고른 것이 `InvokeCommand`로 새어 나갈 길이 생긴다.
///
/// 줄 자체(`ShellMenuRow::Virtual`)는 넷이 함께 쓴다 — 갈리는 것은 **열린 내용**뿐이다
pub fn show_upload_submenu(ui: &mut egui::Ui, labels: &[String]) -> Option<ShellMenuPick> {
    // 하위 메뉴는 부모 스타일을 잇지 않는 **별도 `Area`**라 여기서 다시 세운다
    // (AGENTS 「팝업 메뉴 한 줄」)
    theme::menu_style(ui);
    ui.set_width(menu_width(ui.ctx()));
    let mut picked = None;
    for (index, label) in labels.iter().enumerate() {
        if widgets::menu_row_rich(
            ui,
            // 원격 탭에는 셸 아이콘이 없다 — 어느 줄이든 같은 서버 글리프를 쓴다
            MenuRowIcon::Glyph(egui_phosphor::regular::HARD_DRIVES),
            label,
            "",
            false,
            true,
        )
        .clicked
        {
            picked = Some(ShellMenuPick::UploadTo(index));
        }
    }
    picked
}

/// 업로드 하위 메뉴가 차지할 자리 — 화면 밖으로 나가지 않게 위치를 잡는 데 쓴다
pub fn upload_submenu_size(ctx: &egui::Context, count: usize) -> egui::Vec2 {
    let style = ctx.style_of(ctx.theme());
    let gap = style.spacing.item_spacing.y;
    let inner = egui::vec2(
        menu_width(ctx),
        theme::MENU_ITEM_HEIGHT * count as f32 + gap * count.saturating_sub(1) as f32,
    );
    inner + crate::ui::menu::menu_frame_pad(&style)
}

/// 업로드 하위 메뉴를 팝업으로 띄운다 — `show_submenu_popup`의 짝
pub fn show_upload_submenu_popup(
    ctx: &egui::Context,
    id: egui::Id,
    at: egui::Pos2,
    labels: &[String],
) -> (Option<ShellMenuPick>, egui::Rect) {
    let mut picked = None;
    let response = egui::Area::new(id)
        .order(egui::Order::Foreground)
        .fixed_pos(at)
        .show(ctx, |ui| {
            egui::Frame::menu(ui.style())
                .fill(theme::SURFACE_BG)
                .stroke(egui::Stroke::new(
                    theme::MENU_FRAME_STROKE,
                    theme::PANE_BORDER,
                ))
                .show(ui, |ui| {
                    picked = show_upload_submenu(ui, labels);
                });
        })
        .response;
    (picked, response.rect)
}
