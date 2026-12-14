use super::*;
use eframe::egui;

/// 전송 방향 글리프 (인벤토리 #44) — 아이콘 글꼴에서 가져온다 (프로젝트 규약)
pub const UPLOAD_GLYPH: &str = egui_phosphor::regular::ARROW_UP;
pub const DOWNLOAD_GLYPH: &str = egui_phosphor::regular::ARROW_DOWN;

/// 전송 방향을 나타내는 글리프와 색 — **전송 큐와 탭 스트립이 함께 쓴다**.
///
/// 큐 화면에만 두지 않는 이유: 탭 스트립도 "이 탭이 받는 곳인가 올리는 곳인가"를 같은 뜻으로
/// 보여야 하는데(FR-54), 각자 글리프를 정하면 같은 개념이 화면마다 다른 모양이 된다
pub fn direction_mark(direction: TransferDirection) -> (&'static str, egui::Color32) {
    match direction {
        TransferDirection::Upload => (UPLOAD_GLYPH, theme::ACCENT),
        TransferDirection::Download => (DOWNLOAD_GLYPH, theme::OK_TEXT),
    }
}

/// 아이콘 버튼에 마우스가 올라갔을 때 까는 배경 — **정사각형에 둥근 모서리**다 (사용자 결정).
///
/// 버튼이 차지한 자리는 스트립 높이에 맞춰 세로로 길쭉한 경우가 많은데(탭 닫기·타이틀바 버튼),
/// 그대로 칠하면 버튼마다 배경 모양이 달라 보인다. 자리의 **짧은 변**을 한 변으로 삼아
/// 가운데에 정사각형을 그리면 어느 자리에서든 같은 표식이 된다.
///
/// **가로로 긴 요소에는 쓰지 않는다** — 짧은 변이 높이라 폭의 일부만 칠해져 글자가
/// 배경 밖으로 삐져나온다(2026-08-22 사용자 보고 — 업데이트 배지가 그랬다).
/// 그런 자리는 자기 rect를 직접 칠하되 모서리는 `HOVER_CORNER_RADIUS`를 쓴다
pub fn hover_backdrop(painter: &egui::Painter, rect: egui::Rect, fill: egui::Color32) {
    let side = rect.width().min(rect.height());
    let square = egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(side));
    painter.rect_filled(square, HOVER_CORNER_RADIUS, fill);
}

/// 프레임 없는 아이콘 버튼 — 기본 글자색·글꼴 크기로 그린다
pub fn icon_button(
    ui: &mut egui::Ui,
    icon: &str,
    size: egui::Vec2,
    hover_fill: egui::Color32,
) -> egui::Response {
    icon_button_styled(ui, icon, size, hover_fill, theme::TEXT, DEFAULT_ICON_PX)
}

/// 글자색·글꼴 크기를 지정하는 변형.
///
/// 비활성 버튼은 `tint`를 흐린 색으로, `hover_fill`을 투명으로 넘겨 표현한다 —
/// egui의 `add_enabled`를 쓰지 않는 이유는 그것이 버튼 프레임까지 함께 그리기 때문이다.
///
/// **이 함수는 자기 rect를 새로 할당하고 클릭을 감지하는 독립 버튼용이다.**
/// 다른 위젯 *안쪽*에 그리는 요소(탭 안의 아이콘 등)에는 쓰지 않는다 —
/// 쓰면 그 요소가 바깥 위젯 밖에 배치되거나, 그 자리에서 바깥 위젯의 클릭이 삼켜진다
pub fn icon_button_styled(
    ui: &mut egui::Ui,
    icon: &str,
    size: egui::Vec2,
    hover_fill: egui::Color32,
    tint: egui::Color32,
    font_px: f32,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    if response.hovered() {
        hover_backdrop(ui.painter(), rect, hover_fill);
    }
    // 아이콘 문자열이 비면 영역과 hover 배경만 내준다 — 아이콘을 글리프가 아니라
    // 직접 그리는 버튼(탭 스트립의 분할 버튼)이 이 경로를 쓴다
    if !icon.is_empty() {
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            icon,
            egui::FontId::proportional(font_px),
            tint,
        );
    }
    response
}

/// 디자인 값으로 그리는 보조 버튼 — 채움 `#252525` · 테두리 `#3A3A3A` · hover `#2E2E2E`.
///
/// egui 기본 버튼 색(`#2A2A2A`·기본 테두리·hover `#383838`)과 다르므로 스타일을 **국소로**
/// 덮는다. 전역 팔레트를 바꾸면 기존 화면의 버튼까지 함께 바뀐다.
/// 글자색은 자리마다 달라(연결 중 취소 `#C8C8C8` · 실패 화면·대화 `#D8D8D8`) 인자로 받는다.
///
/// 폭은 원본이 좌우 여백(`padding 0 Npx`)으로 정하므로 글자에 맞춘다 —
/// 3열 격자처럼 폭이 정해진 자리는 `min_size.x`로 넓힌다
pub fn design_button(
    ui: &mut egui::Ui,
    label: &str,
    text_color: egui::Color32,
    pad_x: f32,
    min_size: egui::Vec2,
) -> egui::Response {
    ui.scope(|ui| {
        ui.spacing_mut().button_padding = egui::vec2(pad_x, 0.0);
        let widgets = &mut ui.style_mut().visuals.widgets;
        for (state, fill) in [
            (&mut widgets.inactive, theme::HEADER_BG),
            (&mut widgets.hovered, theme::ROW_HOT),
            // 눌린 동안은 hover보다 한 단계 밝다 — 같은 색이면 눌렀다는 것이 손에 잡히지
            // 않는다. 값은 팔레트가 이미 "눌림·선택"으로 정해 둔 것을 쓴다 (2026-08-16 검토)
            (&mut widgets.active, theme::CONTROL_ACTIVE),
        ] {
            state.weak_bg_fill = fill;
            state.bg_fill = fill;
            state.bg_stroke = egui::Stroke::new(BUTTON_STROKE, theme::BORDER_CONTROL);
            state.corner_radius = egui::CornerRadius::ZERO;
            // 눌렸을 때 커지지 않는다 — 디자인은 상태에 따라 크기가 변하지 않는다
            state.expansion = 0.0;
        }
        ui.add(egui::Button::new(egui::RichText::new(label).color(text_color)).min_size(min_size))
    })
    .inner
}

/// `design_button`이 차지할 폭 — 가운데 정렬처럼 **그리기 전에** 폭을 알아야 하는 자리가 쓴다.
///
/// 여백에서 테두리 두께를 빼는 것은 egui가 그렇게 그리기 때문이다(`BUTTON_STROKE` 참조) —
/// 빼지 않으면 버튼 행이 계산된 중앙에서 1px 밀린다
pub fn design_button_width(ui: &egui::Ui, label: &str, pad_x: f32) -> f32 {
    let font = egui::TextStyle::Button.resolve(ui.style());
    ui.painter()
        .layout_no_wrap(label.to_owned(), font, theme::TEXT)
        .size()
        .x
        + (pad_x - BUTTON_STROKE) * 2.0
}
/// 드롭다운 오른쪽 캐럿 — 아이콘 글꼴에서 (프로젝트 규약)
pub(super) const FORM_CARET: &str = egui_phosphor::regular::CARET_DOWN;
/// 비활성 필드 배경 — 원본이 채움을 한 단계 죽여 조작할 수 없음을 보인다 (`:863`·`:874`)
pub(super) const FORM_DISABLED_BG: egui::Color32 = egui::Color32::from_rgb(0x1A, 0x1A, 0x1A);

/// 라벨 한 칸 — 96px 고정 폭, 세로 가운데 정렬. 비활성이면 흐려진다
pub fn form_label(ui: &mut egui::Ui, text: &str, enabled: bool) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(FORM_LABEL_WIDTH, FORM_FIELD_HEIGHT),
        egui::Sense::hover(),
    );
    inline_label(ui, rect, text, enabled);
}

/// 폭을 글자에 맞추는 라벨 — `포트(P):`처럼 행 가운데 끼어드는 것이 쓴다
pub fn form_inline_label(ui: &mut egui::Ui, text: &str, enabled: bool) {
    let width = ui
        .painter()
        .layout_no_wrap(
            text.to_owned(),
            egui::FontId::proportional(FORM_FONT_PX),
            theme::HEADER_TEXT,
        )
        .size()
        .x;
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(width, FORM_FIELD_HEIGHT), egui::Sense::hover());
    inline_label(ui, rect, text, enabled);
}

pub(super) fn inline_label(ui: &egui::Ui, rect: egui::Rect, text: &str, enabled: bool) {
    ui.painter().text(
        egui::pos2(rect.left(), rect.center().y),
        egui::Align2::LEFT_CENTER,
        text,
        egui::FontId::proportional(FORM_FONT_PX),
        if enabled {
            theme::HEADER_TEXT
        } else {
            theme::TEXT_DIM
        },
    );
}

/// 입력 필드 — `#151515` 웰 위의 한 줄 편집기.
///
/// **비활성일 때는 편집기를 두지 않고 값만 흐리게 그린다** — `add_enabled`로 흐리게만 하면
/// 클릭·캐럿이 살아 있어 "눌리는데 안 되는 것"처럼 보인다.
///
/// `id_salt`는 같은 화면의 필드끼리 위젯 id가 겹치지 않게 한다.
/// `masked`면 글자를 `●`로 가린다(값 자체는 그대로 편집된다)
pub fn text_field(
    ui: &mut egui::Ui,
    id_salt: &str,
    value: &mut String,
    size: egui::Vec2,
    enabled: bool,
    masked: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    paint_well(ui, rect, enabled);
    let inner = inner_rect(rect);
    if !enabled {
        ui.painter().text(
            egui::pos2(inner.left(), inner.center().y),
            egui::Align2::LEFT_CENTER,
            display_text(value, masked),
            egui::FontId::proportional(FORM_FONT_PX),
            theme::TEXT_DIM,
        );
        return response;
    }
    let mut mask = |ui: &egui::Ui, text: &dyn egui::TextBuffer, wrap: f32| -> Arc<egui::Galley> {
        ui.painter().layout(
            display_text(text.as_str(), true),
            egui::FontId::proportional(FORM_FONT_PX),
            theme::TEXT,
            wrap,
        )
    };
    let mut edit = egui::TextEdit::singleline(value)
        .id_salt(id_salt)
        .frame(egui::Frame::NONE)
        .font(egui::FontId::proportional(FORM_FONT_PX))
        .text_color(theme::TEXT)
        .desired_width(inner.width())
        .clip_text(true);
    if masked {
        edit = edit.layouter(&mut mask);
    }
    // 웰은 위에서 이미 그리고 자리도 잡았다 — 편집기는 그 안쪽에만 얹는다
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    child.add(edit)
}

/// 드롭다운 필드 — 고른 항목의 번호를 돌려준다(고르지 않았으면 `None`).
///
/// 열거형이 아니라 번호를 주고받는 이유: 필드마다 값 타입이 달라 제네릭으로 묶으면
/// 호출부가 오히려 길어진다. 호출부가 자기 목록 순서로 되돌린다
pub fn dropdown_field(
    ui: &mut egui::Ui,
    id_salt: &str,
    current: &str,
    width: f32,
    enabled: bool,
    options: &[&str],
) -> Option<usize> {
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(width, FORM_FIELD_HEIGHT), egui::Sense::hover());
    // 팝업이 자기 버튼을 기억하는 열쇠가 이 id다 — 자리(rect)에서 자동으로 뽑으면 같은 폼의
    // 필드끼리 겹칠 수 있어 호출부가 준 이름으로 잡는다
    let response = ui.interact(rect, ui.id().with(id_salt), sense);
    let response = response.on_hover_cursor(if enabled {
        egui::CursorIcon::PointingHand
    } else {
        egui::CursorIcon::Default
    });
    paint_well(ui, rect, enabled);
    let inner = inner_rect(rect);
    let text_color = if enabled {
        theme::TEXT
    } else {
        theme::TEXT_DIM
    };
    let caret_color = if enabled {
        theme::TEXT_MUTED
    } else {
        theme::TEXT_DIM
    };
    ui.painter().text(
        egui::pos2(inner.right(), inner.center().y),
        egui::Align2::RIGHT_CENTER,
        FORM_CARET,
        egui::FontId::proportional(FORM_CARET_PX),
        caret_color,
    );
    // 값은 캐럿 자리를 뺀 나머지에만 그린다 — 긴 값이 캐럿을 덮지 않는다
    let caret_width = ui
        .painter()
        .layout_no_wrap(
            FORM_CARET.to_owned(),
            egui::FontId::proportional(FORM_CARET_PX),
            caret_color,
        )
        .size()
        .x;
    let value = ui.painter().layout(
        current.to_owned(),
        egui::FontId::proportional(FORM_FONT_PX),
        text_color,
        (inner.width() - caret_width - FORM_CARET_GAP).max(0.0),
    );
    ui.painter().galley(
        egui::pos2(inner.left(), inner.center().y - value.size().y / 2.0),
        value,
        text_color,
    );

    if !enabled {
        return None;
    }
    let mut chosen = None;
    egui::Popup::menu(&response)
        .frame(
            // 모서리는 적지 않는다 — `Frame::menu`가 테마의 공통 값을 읽는다
            // (`theme::MENU_CORNER_RADIUS`)
            egui::Frame::menu(ui.style())
                .fill(theme::SURFACE_BG)
                .stroke(egui::Stroke::new(1.0, theme::PANE_BORDER)),
        )
        .show(|ui| {
            ui.set_width(width);
            // 항목이 많으면(글꼴은 수십 개다) 목록이 화면 위아래를 넘어 끝을 볼 수 없다.
            // 여기서 높이를 끊고 스크롤을 붙인다 — 항목이 적은 드롭다운은 이 상한에
            // 닿지 않으므로 종전과 같이 보인다
            egui::ScrollArea::vertical()
                .max_height(MENU_MAX_HEIGHT)
                .show(ui, |ui| {
                    ui.set_width(width);
                    for (index, option) in options.iter().enumerate() {
                        if menu_row(ui, option, true) {
                            chosen = Some(index);
                            ui.close();
                        }
                    }
                });
        });
    chosen
}
pub(super) const CHECK_GLYPH: &str = egui_phosphor::regular::CHECK;
/// 고르지 않은 라디오·체크의 테두리 (`:854`·`:861` `#5A5A5A`)
pub(super) const MARK_EDGE_OFF: egui::Color32 = egui::Color32::from_rgb(0x5A, 0x5A, 0x5A);

/// 라디오 한 줄 — 원 + 라벨. 눌렸으면 `true` (인벤토리 #77~79·#84·#85).
///
/// egui의 `radio_value`를 쓰지 않는 이유: 그것은 원 크기·점 지름·색이 스타일에 묶여 있어
/// 디자인 값(14px 원·6px 점·선택 `#4A9EFF`)으로 맞추려면 결국 직접 그리게 된다
pub fn radio_row(ui: &mut egui::Ui, label: &str, selected: bool, hint: Option<&str>) -> bool {
    let text = ui.painter().layout_no_wrap(
        label.to_owned(),
        egui::FontId::proportional(FORM_FONT_PX),
        theme::TEXT,
    );
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(RADIO_SIZE + MARK_GAP + text.size().x, FORM_FIELD_HEIGHT),
        egui::Sense::click(),
    );
    let painter = ui.painter();
    let center = egui::pos2(rect.left() + RADIO_SIZE / 2.0, rect.center().y);
    painter.circle_stroke(
        center,
        RADIO_SIZE / 2.0,
        egui::Stroke::new(
            1.0,
            if selected {
                theme::ACCENT
            } else {
                MARK_EDGE_OFF
            },
        ),
    );
    if selected {
        painter.circle_filled(center, RADIO_DOT / 2.0, theme::ACCENT);
    }
    painter.galley(
        egui::pos2(
            rect.left() + RADIO_SIZE + MARK_GAP,
            rect.center().y - text.size().y / 2.0,
        ),
        text,
        theme::TEXT,
    );
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    // 낱말만으로 뜻이 닿지 않는 선택지(능동형·수동형)는 한 줄 설명을 단다
    match hint {
        Some(hint) => response.on_hover_text(hint).clicked(),
        None => response.clicked(),
    }
}

/// 체크박스 한 줄 — 사각 + 라벨. 눌렸으면 `true` (인벤토리 #80)
pub fn check_row(ui: &mut egui::Ui, label: &str, checked: bool) -> bool {
    let text = ui.painter().layout_no_wrap(
        label.to_owned(),
        egui::FontId::proportional(FORM_FONT_PX),
        theme::TEXT,
    );
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(CHECK_SIZE + MARK_GAP + text.size().x, FORM_FIELD_HEIGHT),
        egui::Sense::click(),
    );
    let painter = ui.painter();
    let box_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left(), rect.center().y - CHECK_SIZE / 2.0),
        egui::vec2(CHECK_SIZE, CHECK_SIZE),
    );
    painter.rect(
        box_rect,
        0.0,
        if checked {
            theme::ACCENT
        } else {
            theme::WELL_BG
        },
        egui::Stroke::new(
            1.0,
            if checked {
                theme::ACCENT
            } else {
                MARK_EDGE_OFF
            },
        ),
        egui::StrokeKind::Inside,
    );
    if checked {
        painter.text(
            box_rect.center(),
            egui::Align2::CENTER_CENTER,
            CHECK_GLYPH,
            egui::FontId::proportional(CHECK_GLYPH_PX),
            egui::Color32::WHITE,
        );
    }
    painter.galley(
        egui::pos2(
            rect.left() + CHECK_SIZE + MARK_GAP,
            rect.center().y - text.size().y / 2.0,
        ),
        text,
        theme::TEXT,
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

/// 라벨 + 오른쪽 끝 on/off 스위치 한 줄 (FR-47). 눌렸으면 `true`.
///
/// 체크박스(`check_row`)가 아니라 스위치인 것은 요청 문구가 "on/off 토글 버튼"이기
/// 때문이다. 높이·글꼴·글자색은 `check_row`와 같은 값을 써서 같은 폼 안에서 줄이 어긋나지 않는다.
///
/// **비활성 상태를 두지 않는다** — 설정 화면의 토글은 전부 항상 누를 수 있다(plan Edge Case).
/// 조건부로 잠기는 항목이 생기면 그때 `enabled` 인자를 더한다
pub fn toggle_row(ui: &mut egui::Ui, label: &str, on: bool) -> bool {
    let row_width = ui.available_width().max(TOGGLE_TRACK_W);
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(row_width, FORM_FIELD_HEIGHT),
        egui::Sense::click(),
    );

    // 라벨이 길면 스위치를 밀어내지 않고 말줄임한다 — 스위치는 오른쪽 끝 고정이다
    let label_width = (rect.width() - TOGGLE_TRACK_W - FORM_GAP).max(0.0);
    let mut job = egui::text::LayoutJob::simple(
        label.to_owned(),
        egui::FontId::proportional(FORM_FONT_PX),
        theme::TEXT,
        label_width,
    );
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let text = ui.painter().layout_job(job);

    let track = egui::Rect::from_min_size(
        egui::pos2(
            rect.right() - TOGGLE_TRACK_W,
            rect.center().y - TOGGLE_TRACK_H / 2.0,
        ),
        egui::vec2(TOGGLE_TRACK_W, TOGGLE_TRACK_H),
    );
    let painter = ui.painter();
    painter.galley(
        egui::pos2(rect.left(), rect.center().y - text.size().y / 2.0),
        text,
        theme::TEXT,
    );
    // 꺼짐 채움에 팔레트의 `BORDER_CONTROL`을 그대로 쓴다 — 스위치는 체크박스와 달리
    // 테두리만으로는 "눌러서 켜는 것"임이 드러나지 않아 면으로 보여야 하고, 그 면은
    // 배경보다 밝으면서 켜짐(`ACCENT`)과 구분되면 된다. 같은 값을 지역 상수로 다시 만들면
    // 팔레트 정본이 갈려 나중에 한쪽만 바뀐다(`theme.rs`가 경계하는 상황)
    painter.rect_filled(
        track,
        TOGGLE_TRACK_H / 2.0,
        if on {
            theme::ACCENT
        } else {
            theme::BORDER_CONTROL
        },
    );
    painter.circle_filled(
        egui::pos2(toggle_knob_x(track.left(), on), track.center().y),
        TOGGLE_KNOB_R,
        egui::Color32::WHITE,
    );

    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

/// 값을 ▲▼로 올리고 내리는 필드 (인벤토리 #81).
///
/// 값은 **범위 안으로 클램프**해 돌려준다 — 화살표를 계속 눌러도 밖으로 나가지 않는다.
/// 비활성이면 화살표가 반응하지 않고 채움·글자가 흐려진다
pub fn spinner_field(
    ui: &mut egui::Ui,
    value: u8,
    range: std::ops::RangeInclusive<u8>,
    enabled: bool,
) -> u8 {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(SPINNER_WIDTH, SPINNER_HEIGHT),
        egui::Sense::hover(),
    );
    paint_well(ui, rect, enabled);
    let arrows = egui::Rect::from_min_max(
        egui::pos2(rect.right() - SPINNER_ARROW_WIDTH, rect.top() + 1.0),
        egui::pos2(rect.right() - 1.0, rect.bottom() - 1.0),
    );
    let text_color = if enabled {
        theme::TEXT
    } else {
        theme::TEXT_DIM
    };
    // 값은 화살표 칸을 뺀 자리에 오른쪽 정렬한다 (`:459`)
    ui.painter().text(
        egui::pos2(arrows.left() - FORM_FIELD_PAD_X, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        value.to_string(),
        egui::FontId::proportional(FORM_FONT_PX),
        text_color,
    );
    ui.painter().line_segment(
        [
            egui::pos2(arrows.left() - 0.5, rect.top()),
            egui::pos2(arrows.left() - 0.5, rect.bottom()),
        ],
        egui::Stroke::new(1.0, theme::BORDER_CONTROL),
    );

    let mut next = value.clamp(*range.start(), *range.end());
    let half = arrows.height() / 2.0;
    for (index, glyph) in [
        egui_phosphor::regular::CARET_UP,
        egui_phosphor::regular::CARET_DOWN,
    ]
    .into_iter()
    .enumerate()
    {
        let cell = egui::Rect::from_min_size(
            egui::pos2(arrows.left(), arrows.top() + index as f32 * half),
            egui::vec2(arrows.width(), half),
        );
        let response = ui.interact(
            cell,
            ui.id().with(("spinner", index)),
            if enabled {
                egui::Sense::click()
            } else {
                egui::Sense::hover()
            },
        );
        if enabled && response.hovered() {
            ui.painter().rect_filled(cell, 0.0, theme::ROW_HOT);
        }
        ui.painter().text(
            cell.center(),
            egui::Align2::CENTER_CENTER,
            glyph,
            egui::FontId::proportional(SPINNER_ARROW_PX),
            if enabled {
                theme::TEXT_MUTED
            } else {
                theme::TEXT_DIM
            },
        );
        if response.clicked() {
            next = if index == 0 {
                next.saturating_add(1)
            } else {
                next.saturating_sub(1)
            };
        }
    }
    // 두 화살표 사이 구분선 (`:462`)
    ui.painter().line_segment(
        [
            egui::pos2(arrows.left(), arrows.center().y),
            egui::pos2(arrows.right(), arrows.center().y),
        ],
        egui::Stroke::new(1.0, theme::BORDER_CONTROL),
    );
    next.clamp(*range.start(), *range.end())
}

// ── 진행 막대 (원본 `FileExplorer-FTP.dc.html:290`·`:323`) ──

/// 진행 막대의 빈 트랙 색 — 큐 셀과 상태 표시줄이 같은 값을 쓴다
pub(super) const PROGRESS_TRACK: egui::Color32 = egui::Color32::from_rgb(0x2A, 0x2A, 0x2A);

/// 진행 막대 — 트랙 위에 비율만큼 채운다.
///
/// 큐 셀(110×6)과 상태 표시줄(240×6)이 같은 부품을 쓴다 — 폭·높이·색을 인자로 받는 이유다.
/// `ratio`가 `None`이면 **트랙만 그린다**(크기를 몰라 진행률을 셀 수 없는 전송 — `—`로 보이는 것과 같은 뜻)
pub fn progress_bar(
    ui: &mut egui::Ui,
    size: egui::Vec2,
    ratio: Option<f32>,
    fill: egui::Color32,
) -> egui::Rect {
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().rect_filled(rect, 0.0, PROGRESS_TRACK);
    if let Some(ratio) = ratio {
        let width = rect.width() * ratio.clamp(0.0, 1.0);
        if width > 0.0 {
            ui.painter().rect_filled(
                egui::Rect::from_min_size(rect.min, egui::vec2(width, rect.height())),
                0.0,
                fill,
            );
        }
    }
    rect
}

/// 팝업 목록의 한 줄 — 눌렸으면 `true`.
///
/// **직접 그리는 메뉴는 모두 이 함수나 아래 [`menu_row_rich`]를 거친다** — 원격 목록 우클릭
/// 메뉴·트리 즐겨찾기 메뉴·드롭다운 목록이 같은 줄을 각자 그리던 것을 하나로 모았다(셋의
/// 사본이 행 높이·여백·모서리를 조금씩 다르게 적고 있었다). 값은 `theme`의 메뉴 항목 토큰이
/// 정한다.
///
/// 비활성이면 hover를 그리지 않고 글자가 흐려지며 누름을 돌려주지 않는다 — 눌러도 되지 않는
/// 것이 눌리면 사용자는 눌러 보고 아무 일이 없어 고장으로 읽는다.
///
/// 글꼴은 egui가 버튼 라벨에 쓰는 것과 같은 것을 고른다(`TextStyle::Body`) — 버튼으로 그리는
/// 메뉴와 직접 그리는 메뉴의 글자 크기가 갈리지 않게 한다
pub(crate) fn menu_row(ui: &mut egui::Ui, label: &str, enabled: bool) -> bool {
    // 아이콘도 단축키도 없는 줄이다 — 그리는 규칙은 하나뿐이라 확장판에 그대로 맡긴다.
    // **누름만 돌려준다** — 이 줄을 쓰는 메뉴(원격·트리·드롭다운)에는 하위 메뉴가 없어
    // 마우스가 얹혔는지는 부르는 쪽이 쓸 데가 없다
    menu_row_rich(ui, MenuRowIcon::None, label, "", false, enabled).clicked
}

/// 메뉴 줄 왼쪽에 놓일 그림 — 두 갈래다.
///
/// 셸이 준 항목은 **비트맵**(텍스처로 올려 둔 것)이고, 우리가 넣는 줄(`기본 메뉴`·`앱 확장`)은
/// **phosphor 글리프**다. 하나로 묶지 않으면 그리는 함수가 둘로 갈리고, 그러면 아이콘 열
/// 정렬이 두 곳에서 따로 정해져 어긋난다
#[derive(Clone, Copy)]
pub(crate) enum MenuRowIcon<'a> {
    /// **아이콘 열 자체가 없다** — 아이콘을 쓰지 않는 메뉴(원격 목록·트리 즐겨찾기·드롭다운)가
    /// 이것을 쓴다. 열을 만들면 그 메뉴들의 라벨이 통째로 오른쪽으로 밀린다
    None,
    /// 아이콘은 없지만 **열은 자리를 지킨다** — 같은 메뉴 안에 아이콘 있는 줄이 섞여 있을 때다.
    /// 비우지 않으면 줄마다 라벨이 다른 x에서 시작해 목록이 들쭉날쭉해진다
    Blank,
    /// 셸이 준 비트맵
    Texture(&'a egui::TextureHandle),
    /// 아이콘 글꼴의 글리프 (프로젝트 아이콘 규약 — phosphor에서만 가져온다)
    Glyph(&'a str),
}

impl MenuRowIcon<'_> {
    /// 이 줄에서 아이콘 열이 차지하는 너비 — 열이 없으면 0이다
    pub(super) fn column_width(self) -> f32 {
        match self {
            MenuRowIcon::None => 0.0,
            _ => MENU_ICON_COLUMN_PX,
        }
    }
}

/// Win11 모양 메뉴 한 줄 — 아이콘 열·라벨·우측 단축키·하위 메뉴 화살표를 함께 그린다 (FR-8).
///
/// [`menu_row`]의 확장판이며 **그쪽이 이것에 위임한다** — 그리는 규칙(행 높이·여백·hover 색·
/// 모서리)이 한 곳에만 있어야 두 메뉴가 갈리지 않는다. 짧은 이름을 남겨 둔 것은 아이콘도
/// 단축키도 없는 호출부(`remote_menu`·드롭다운)가 매번 쓰지 않는 인자를 채우지 않게 하기
/// 위해서다.
///
/// `icon`은 이미 텍스처로 올라온 그림이다 — 만드는 것은 부르는 쪽의 몫이고 여기서는 그린다.
/// 아이콘이 없어도 **열은 자리를 지킨다**: 그러지 않으면 아이콘 있는 줄과 없는 줄의 라벨이
/// 서로 다른 x에서 시작해 목록이 들쭉날쭉해진다
pub(crate) fn menu_row_rich(
    ui: &mut egui::Ui,
    icon: MenuRowIcon<'_>,
    label: &str,
    shortcut: &str,
    has_submenu: bool,
    enabled: bool,
) -> MenuRowHit {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), theme::MENU_ITEM_HEIGHT),
        if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    if enabled && response.hovered() {
        ui.painter()
            .rect_filled(rect, theme::MENU_ITEM_CORNER_RADIUS, theme::MENU_HOT);
    }
    let painter = ui.painter();
    let font = egui::TextStyle::Body.resolve(ui.style());
    let 글자색 = if enabled {
        theme::TEXT
    } else {
        theme::TEXT_DIM
    };

    // 아이콘 열의 너비는 갈래가 정한다 — 아이콘을 쓰지 않는 메뉴는 0이라 라벨이 밀리지 않고,
    // 섞여 있는 메뉴는 빈 줄도 자리를 지켜 라벨 x가 맞는다
    let column_left = rect.left() + theme::MENU_ITEM_PAD_X;
    let column_width = icon.column_width();
    let icon_center = egui::pos2(column_left + column_width / 2.0, rect.center().y);
    let 아이콘_알파 = MENU_ICON_ALPHA[enabled as usize];
    match icon {
        MenuRowIcon::None | MenuRowIcon::Blank => {}
        MenuRowIcon::Texture(texture) => {
            painter.image(
                texture.id(),
                egui::Rect::from_center_size(icon_center, egui::vec2(MENU_ICON_PX, MENU_ICON_PX)),
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                // 비활성이면 아이콘도 함께 흐려진다 — 글자만 흐리면 그 줄이 반쯤 살아 보인다
                egui::Color32::WHITE.gamma_multiply(아이콘_알파),
            );
        }
        MenuRowIcon::Glyph(glyph) => {
            painter.text(
                icon_center,
                egui::Align2::CENTER_CENTER,
                glyph,
                egui::FontId::proportional(MENU_ICON_PX),
                글자색,
            );
        }
    }

    // 오른쪽 끝에서부터 화살표 → 단축키 순으로 자리를 잡는다. 라벨이 쓸 폭은 그 나머지다
    let mut right = rect.right() - theme::MENU_ITEM_PAD_X;
    if has_submenu {
        painter.text(
            egui::pos2(right, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            egui_phosphor::regular::CARET_RIGHT,
            font.clone(),
            글자색,
        );
        right -= MENU_SUBMENU_ARROW_PX;
    }
    if !shortcut.is_empty() {
        painter.text(
            egui::pos2(right, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            shortcut,
            font.clone(),
            // 단축키는 이름보다 흐리다 — 먼저 읽혀야 하는 것은 이름이다
            theme::TEXT_MUTED,
        );
        // 단축키가 쓴 폭 + 라벨과의 사이 여백만큼 라벨 자리를 줄인다
        right -= painter
            .layout_no_wrap(shortcut.to_owned(), font.clone(), theme::TEXT_MUTED)
            .size()
            .x
            + MENU_SHORTCUT_GAP_PX;
    }

    // **라벨은 남은 폭에서 한 줄로 잘린다** — 셸 확장이 주는 긴 이름이 단축키·화살표를 덮거나
    // 메뉴 밖으로 흘러넘치지 않게 한다.
    //
    // `max_rows = 1`을 **반드시 적어야 한다** — 폭만 주면(`Painter::layout`) 말줄임이 아니라
    // 다음 줄로 넘어가고, 행 높이는 28px로 고정이라 두 줄이 위아래 항목을 침범한다.
    // `toggle_row`가 라벨을 자를 때 쓰는 것과 같은 관용구다
    let text_left = column_left + column_width;
    let mut job =
        egui::text::LayoutJob::simple(label.to_owned(), font, 글자색, (right - text_left).max(0.0));
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = painter.layout_job(job);
    painter.galley(
        egui::pos2(text_left, rect.center().y - galley.size().y / 2.0),
        galley,
        글자색,
    );
    MenuRowHit {
        clicked: enabled && response.clicked(),
        hovered: response.hovered(),
        top: rect.top(),
    }
}

/// 필드 웰 — 채움 + 1px 테두리. 테두리는 **안쪽**으로 그려 높이가 28px를 넘지 않게 한다
pub(super) fn paint_well(ui: &egui::Ui, rect: egui::Rect, enabled: bool) {
    ui.painter().rect(
        rect,
        0.0,
        if enabled {
            theme::WELL_BG
        } else {
            FORM_DISABLED_BG
        },
        egui::Stroke::new(1.0, theme::BORDER_CONTROL),
        egui::StrokeKind::Inside,
    );
}

/// 웰 안쪽 — 좌우 8px 여백을 뺀 자리
pub(super) fn inner_rect(rect: egui::Rect) -> egui::Rect {
    egui::Rect::from_min_max(
        egui::pos2(rect.left() + FORM_FIELD_PAD_X, rect.top()),
        egui::pos2(rect.right() - FORM_FIELD_PAD_X, rect.bottom()),
    )
}
