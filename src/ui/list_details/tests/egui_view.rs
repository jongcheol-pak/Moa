use super::*;
use eframe::egui;

/// 머리글 위에서 누르고 끌어 놓는 네 프레임을 돌린다 — `columns`가 어떻게 바뀌는지 본다
pub(super) fn 머리글을_끈다(
    columns: &mut Columns,
    visible: &[ColumnKind],
    widths: &[f32],
    시작_x: f32,
    끝_x: f32,
) {
    fn 누름(pos: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }
    let offsets = x_offsets(widths);
    let y = HEADER_HEIGHT / 2.0;
    let ctx = egui::Context::default();
    let frames = [
        vec![egui::Event::PointerMoved(egui::pos2(시작_x, y))],
        vec![누름(egui::pos2(시작_x, y), true)],
        vec![egui::Event::PointerMoved(egui::pos2(끝_x, y))],
        vec![누름(egui::pos2(끝_x, y), false)],
    ];
    for events in frames {
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        let _ = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let mut outcome = DetailsOutcome::default();
                show_header(
                    ui,
                    HeaderInput {
                        columns,
                        visible,
                        widths,
                        offsets: &offsets,
                        left: 0.0,
                        top: 0.0,
                        sort_key: SortKey::Name,
                        ascending: true,
                        is_remote: false,
                        column_flags: ColumnFlags::default(),
                    },
                    &mut outcome,
                );
            });
        });
    }
}

#[test]
pub(super) fn 머리글_가운데를_끌면_차례가_바뀐다() {
    // Acceptance ⓐ (D4) — `수정일` 가운데를 잡아 `크기` 위로 끈다
    let mut columns = Columns::new();
    let visible = local_visible();
    let widths = [100.0, 60.0, 80.0, 90.0];
    let 폭_전 = columns.widths_of(&visible);
    // 열 넷의 가운데: 50 / 130 / 200 / 285
    머리글을_끈다(&mut columns, &visible, &widths, 285.0, 130.0);
    assert_eq!(
        columns.visible(false, ColumnFlags::default()),
        vec![
            ColumnKind::Name,
            ColumnKind::Modified,
            ColumnKind::Size,
            ColumnKind::Type
        ],
        "가운데를 끌었는데 차례가 그대로다"
    );
    assert_eq!(
        columns.widths_of(&local_visible()),
        폭_전,
        "차례를 바꾸는 드래그가 폭까지 건드렸다"
    );
}

#[test]
pub(super) fn 머리글_경계를_끌면_폭만_바뀐다() {
    // Acceptance ⓑ (D4) — 같은 머리글이라도 경계 근처는 종전대로 폭 조절이다.
    // 이 갈림이 깨지면 폭을 조절하려다 열이 옮겨진다
    let mut columns = Columns::new();
    let visible = local_visible();
    let widths = [100.0, 60.0, 80.0, 90.0];
    let 차례_전 = columns.order_saved();
    let 이름_폭 = columns.widths_of(&[ColumnKind::Name])[0];
    // 첫 열의 오른쪽 경계는 x=100이다
    머리글을_끈다(&mut columns, &visible, &widths, 100.0, 150.0);
    assert_eq!(
        columns.order_saved(),
        차례_전,
        "경계를 끌었는데 차례가 바뀌었다"
    );
    assert!(
        columns.widths_of(&[ColumnKind::Name])[0] > 이름_폭,
        "경계를 끌었는데 폭이 그대로다"
    );
}

/// 머리글만 한 프레임 그리고 세로선을 모은다 (x, 색)
pub(super) fn draw_header_lines(
    visible: &[ColumnKind],
    widths: &[f32],
) -> Vec<(f32, egui::Color32)> {
    let mut columns = Columns::new();
    let mut outcome = DetailsOutcome::default();
    let offsets = x_offsets(widths);
    let ctx = egui::Context::default();
    let output = ctx.run_ui(Default::default(), |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            show_header(
                ui,
                HeaderInput {
                    columns: &mut columns,
                    visible,
                    widths,
                    offsets: &offsets,
                    left: 0.0,
                    top: 0.0,
                    sort_key: SortKey::Name,
                    ascending: true,
                    is_remote: false,
                    column_flags: ColumnFlags::default(),
                },
                &mut outcome,
            );
        });
    });
    let mut lines = Vec::new();
    for clipped in &output.shapes {
        if let egui::Shape::LineSegment { points, stroke } = &clipped.shape
            && (points[0].x - points[1].x).abs() < 0.01
        {
            lines.push((points[0].x, stroke.color));
        }
    }
    lines
}

#[test]
pub(super) fn 머리글_열_경계마다_구분선이_선다() {
    // 2026-08-18 사용자 보고 — 선이 없어 어디를 끌어야 할지 알 수 없었다
    let visible = local_visible();
    let widths = vec![100.0, 50.0, 80.0, 70.0];
    let lines = draw_header_lines(&visible, &widths);
    let 구분선: Vec<f32> = lines
        .iter()
        .filter(|(_, color)| *color == theme::BORDER_SUBTLE)
        .map(|(x, _)| *x)
        .collect();
    // 보이는 열이 넷이면 선은 셋이다 — **마지막 열의 오른쪽 끝에는 긋지 않는다**
    assert_eq!(구분선, vec![100.0, 150.0, 230.0], "{lines:?}");

    // 끌고 있지 않으면 강조선(가이드)은 없다
    assert!(
        !lines.iter().any(|(_, color)| *color == theme::ACCENT),
        "끌지 않았는데 가이드가 그려졌다: {lines:?}"
    );
}

/// 로컬 자세히 보기를 한 프레임 그리고 (화면 글자, 크기를 요청한 경로)를 돌려준다
pub(super) fn draw_local(
    rows: &[crate::fs::enumerate::FileEntry],
    known: &std::collections::HashMap<PathBuf, u64>,
) -> (Vec<String>, Vec<PathBuf>) {
    let (texts, wanted, _) = draw_local_marked(rows, known, &[]);
    (texts, wanted)
}

/// `draw_local`에 비교 표시를 얹어 그리고, 칠한 사각형의 채움색도 함께 돌려준다 (FR-79)
pub(super) fn draw_local_marked(
    rows: &[crate::fs::enumerate::FileEntry],
    known: &std::collections::HashMap<PathBuf, u64>,
    compare: &[Option<crate::app::compare::Mark>],
) -> (Vec<String>, Vec<PathBuf>, Vec<egui::Color32>) {
    let ctx = egui::Context::default();
    let mut icons = IconCache::new();
    let mut textures = IconTextures::inline();
    let mut columns = Columns::new();
    let mut icon_indices = vec![None; rows.len()];
    let type_names = vec![String::new(); rows.len()];
    let selection = BTreeSet::new();
    let cut_marks = HashSet::new();
    let mut sizes = DirSizes {
        known,
        wanted: Vec::new(),
    };
    let output = ctx.run_ui(Default::default(), |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            show(
                ui,
                DetailsInput {
                    dir: Path::new(r"C:\Docs"),
                    entries: rows,
                    type_names: &type_names,
                    icon_indices: &mut icon_indices,
                    selection: &selection,
                    rename: None,
                    cut_marks: &cut_marks,
                    sort_key: SortKey::Name,
                    ascending: true,
                    columns: &mut columns,
                    is_remote: false,
                    column_flags: ColumnFlags::default(),
                    local_paths: true,
                    show_extensions: true,
                    scroll_to: None,
                    compare,
                },
                &mut icons,
                &mut textures,
                &mut sizes,
            );
        });
    });
    let mut texts = Vec::new();
    let mut fills = Vec::new();
    for clipped in &output.shapes {
        match &clipped.shape {
            egui::Shape::Text(text) => texts.push(text.galley.text().to_owned()),
            egui::Shape::Rect(rect) => fills.push(rect.fill),
            _ => {}
        }
    }
    (texts, sizes.wanted, fills)
}

#[test]
pub(super) fn 비교_강조는_자세히_보기_행에_칠해진다() {
    // FR-79 — 한쪽에만·다름이 각자의 색으로 깔린다
    use crate::app::compare::Mark;
    let rows = [
        local_row("a.txt", false, 1),
        local_row("b.txt", false, 1),
        local_row("c.txt", false, 1),
    ];
    let (_, _, plain) = draw_local_marked(&rows, &Default::default(), &[]);
    assert!(
        !plain.contains(&theme::COMPARE_ONLY),
        "비교 중이 아닌데 칠했다"
    );
    let marks = [Some(Mark::OnlyHere), None, Some(Mark::Differs)];
    let (_, _, fills) = draw_local_marked(&rows, &Default::default(), &marks);
    assert!(fills.contains(&theme::COMPARE_ONLY), "{fills:?}");
    assert!(fills.contains(&theme::COMPARE_DIFF), "{fills:?}");
}

#[test]
pub(super) fn 알려진_폴더_크기가_크기_칸에_선다() {
    // FR-71 — 워커가 잰 값이 폴더 행의 크기 칸에 보인다
    let rows = [local_row("사진", true, 0), local_row("a.txt", false, 10)];
    let known = std::collections::HashMap::from([(PathBuf::from(r"C:\Docs\사진"), 2048)]);
    let (texts, wanted) = draw_local(&rows, &known);
    assert!(
        texts.iter().any(|text| text == "2.00 KB"),
        "폴더 크기가 없다: {texts:?}"
    );
    assert!(wanted.is_empty(), "이미 아는 폴더를 다시 요청했다");
}

#[test]
pub(super) fn 크기를_모르는_보이는_폴더만_요청에_든다() {
    // 파일·`..` 줄은 요청하지 않는다
    let rows = [
        local_row("..", true, 0),
        local_row("사진", true, 0),
        local_row("a.txt", false, 10),
    ];
    let (_, wanted) = draw_local(&rows, &std::collections::HashMap::new());
    assert_eq!(wanted, vec![PathBuf::from(r"C:\Docs\사진")]);
}
