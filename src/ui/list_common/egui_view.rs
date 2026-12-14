use super::*;
use eframe::egui;

/// 흐리게 그릴 항목이면 흐린 색으로 바꾼다 — 글자색과 아이콘 tint가 함께 쓰는 한 벌의 규칙.
///
/// **무엇이 그 대상인지는 여기서 정하지 않는다** — 호출부가 `ListRow::is_dimmed()`로
/// 판정해 넘긴다(숨김이거나 시스템). 색 변환과 판정을 한 함수에 두면 목록·트리처럼
/// 판정 기준이 다른 자리가 이 함수를 함께 쓸 수 없다
pub fn dim_if_hidden(color: egui::Color32, hidden: bool) -> egui::Color32 {
    if hidden {
        color.gamma_multiply(HIDDEN_ALPHA)
    } else {
        color
    }
}

/// 잘라내기로 담긴 항목이면 흐린 색으로 바꾼다 — 탐색기와 같은 표시다.
///
/// **글자는 `theme::TEXT_DIM`으로 낮추고 거기에 불투명도까지 곱한다** — 색만 낮추면 숨김
/// 항목과 구분이 되지 않고, 불투명도만 낮추면 잘라낸 것인지 흐린 화면인지 알기 어렵다
pub fn cut_text_color(cut: bool) -> Option<egui::Color32> {
    cut.then(|| crate::ui::theme::TEXT_DIM.gamma_multiply(CUT_ALPHA))
}

/// 잘라내기로 담긴 항목의 아이콘에 곱할 tint — 담기지 않았으면 `None`
pub fn cut_icon_tint(cut: bool) -> Option<egui::Color32> {
    cut.then(|| egui::Color32::WHITE.gamma_multiply(CUT_ALPHA))
}

/// 이름 칸 자리에 입력칸을 얹고, 이번 프레임에 편집이 끝났으면 그 방식을 돌려준다 (FR-64).
///
/// **두 렌더 모듈이 같은 함수를 쓴다** — 자세히 보기와 격자 보기는 칸의 자리만 다르고
/// 편집이 시작되고 끝나는 규칙은 같다. 각자 적으면 한쪽만 고쳐져 보기 모드에 따라
/// `Esc`가 다르게 듣는 일이 생긴다.
///
/// `Enter`만 확정이고 `Esc`·다른 곳 누르기는 취소다 — 실수로 바뀐 이름이 조용히 확정되는
/// 것보다 되돌리는 쪽이 안전하다
pub fn rename_editor(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    edit: &mut RenameEdit,
) -> Option<RenameEnd> {
    // 행 번호를 id에 섞는다 — 편집이 다른 행으로 옮겨 가면 egui가 옛 상태(커서·선택)를
    // 물려주지 않아야 한다
    let id = ui.id().with(("rename", edit.index));
    let resp = ui.put(
        rect,
        egui::TextEdit::singleline(&mut edit.text)
            .id(id)
            // 이름이 칸보다 길면 잘라 보인다 — 넘치는 만큼 칸이 늘어나면 옆 열을 덮는다
            .clip_text(true)
            .desired_width(rect.width()),
    );
    if edit.first_frame {
        edit.first_frame = false;
        resp.request_focus();
        // 확장자 앞까지 잡아 둔다 — 상태는 위젯이 자기 id로 들고 있어 여기서 덮어쓴다
        if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), id) {
            let range = name_edit_range(&edit.text, edit.is_dir);
            state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::two(
                    egui::text::CCursor::new(range.start),
                    egui::text::CCursor::new(range.end),
                )));
            egui::TextEdit::store_state(ui.ctx(), id, state);
        }
    }
    if resp.lost_focus() {
        // `Esc`는 egui가 포커스를 거두므로 여기로 온다 — `Enter`로 끝난 것만 확정이다
        let by_enter = ui.input(|input| input.key_pressed(egui::Key::Enter));
        return Some(if by_enter {
            RenameEnd::Commit(edit.text.clone())
        } else {
            RenameEnd::Cancel
        });
    }
    None
}

/// 텍스트를 **한 줄로만** 배치하고, 폭을 넘으면 끝을 `…`로 줄인 갤리를 만든다.
///
/// `Painter::layout`을 쓰면 안 된다 — 그 함수의 폭 인자는 자르는 폭이 아니라 **줄바꿈 폭**이라
/// 긴 이름이 여러 줄이 된다. 행 높이가 고정인 자세히 보기에서는 2줄이 되는 순간 아래 행과
/// 겹쳐 글자가 포개져 보인다(사용자 보고 4번)
///
/// **갤리는 색을 구워 넣는다** — `Painter::galley`에 넘기는 색은 갤리 안이 `PLACEHOLDER`일
/// 때만 쓰인다. 그래서 기본색으로 만든 갤리를 그리면서 다른 색을 넘겨도 **아무 일도 일어나지
/// 않는다**(로그·큐 표에서 실제로 그랬다 — T20 리뷰). 그래서 색을 인자로 받는다
pub fn elided_galley_colored(
    painter: &egui::Painter,
    text: String,
    font: egui::FontId,
    max_width: f32,
    color: egui::Color32,
) -> Arc<egui::Galley> {
    elided_galley_rows(painter, text, font, max_width, 1, color)
}

/// 줄 수를 지정하는 변형 — 격자 보기의 이름은 두 줄까지 쓴다 (plan 시각 속성 표).
///
/// `max_rows`를 넘으면 마지막 줄 끝에 `…`가 붙는다. 파일 이름은 공백 없는 긴 토큰이 흔해
/// 단어 단위로만 끊으면 폭을 넘은 채 잘리므로 아무 곳에서나 끊게 한다
pub fn elided_galley_rows(
    painter: &egui::Painter,
    text: String,
    font: egui::FontId,
    max_width: f32,
    max_rows: usize,
    color: egui::Color32,
) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(text, font, color, max_width);
    job.wrap = egui::text::TextWrapping {
        max_width,
        max_rows,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    painter.layout_job(job)
}
