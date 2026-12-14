use super::*;
use eframe::egui;

/// 대화를 두 프레임 그린다 — 떠 있는 영역은 첫 프레임에 자리만 잡는다
pub(super) fn 그린다(dialog: &mut BulkRenameDialog) {
    let ctx = egui::Context::default();
    for _ in 0..2 {
        let _ = ctx.run_ui(Default::default(), |ctx| {
            dialog.show(ctx);
        });
    }
}

#[test]
pub(super) fn 이름_목록이_오기_전에는_적용이_흐리다() {
    let mut dialog = BulkRenameDialog::new();
    let (tx, rx) = channel();
    dialog.open_with(vec![파일(r"C:\w\a.txt"), 파일(r"C:\w\b.txt")], rx);
    if let Some(open) = dialog.open.as_mut() {
        open.find = "a".to_owned();
        open.with = "z".to_owned();
    }
    그린다(&mut dialog);
    assert!(
        !dialog.apply_enabled(),
        "이름 목록이 오기 전에는 겹침을 가를 수 없다"
    );
    tx.send(이름표(r"C:\w", &["a.txt", "b.txt"]))
        .expect("보내기");
    그린다(&mut dialog);
    assert!(dialog.apply_enabled(), "목록이 오고 겹침이 없으면 열린다");
}

#[test]
pub(super) fn 충돌이_있으면_적용이_흐리다() {
    let mut dialog = BulkRenameDialog::new();
    let (tx, rx) = channel();
    dialog.open_with(vec![파일(r"C:\w\a.txt"), 파일(r"C:\w\b.txt")], rx);
    if let Some(open) = dialog.open.as_mut() {
        open.find = "a".to_owned();
        open.with = "b".to_owned();
    }
    tx.send(이름표(r"C:\w", &["a.txt", "b.txt"]))
        .expect("보내기");
    그린다(&mut dialog);
    assert!(dialog.is_open());
    assert!(!dialog.apply_enabled(), "a→b 는 b 가 남아 있어 겹친다");
}

#[test]
pub(super) fn 닫혀_있으면_아무것도_그리지_않는다() {
    let ctx = egui::Context::default();
    let mut dialog = BulkRenameDialog::new();
    let output = ctx.run_ui(Default::default(), |ctx| {
        dialog.show(ctx);
    });
    let shapes = output
        .shapes
        .iter()
        .filter(|shape| !matches!(shape.shape, egui::epaint::Shape::Noop))
        .count();
    assert_eq!(shapes, 0);
}
