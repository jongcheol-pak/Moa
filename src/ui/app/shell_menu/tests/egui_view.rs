use super::*;
use eframe::egui;

#[test]
pub(super) fn 표준_메뉴는_우리_메뉴가_사라진_화면이_나온_뒤에_뜬다() {
    // **그리기가 끝난 것과 화면에 표시된 것은 다르다** — eframe은 `update()`가 반환한
    // 뒤에 그린 것을 올린다. 소비 지점이 그 안이라, 세운 프레임에 바로 띄우면 화면에는
    // 아직 우리 메뉴가 그려진 그 프레임이 올라가 있어 두 메뉴가 겹쳐 보인다.
    //
    // 한 프레임만 미뤄도 같다 — 그때 표시된 것이 그 프레임이기 때문이다
    let mut 대기 = Some(PendingShowMore {
        folder: std::path::PathBuf::from(r"D:\작업"),
        items: Vec::new(),
        pos: egui::Pos2::ZERO,
        skip_frames: SHOW_MORE_SKIP_FRAMES,
    });

    // 프레임 N — 세운 그 프레임. 아직 띄우지 않는다
    assert!(take_ready(&mut 대기).is_none(), "세운 프레임");
    assert!(대기.is_some(), "값은 남아 있어야 한다");
    // 프레임 N+1 — 우리 메뉴 없이 그리는 프레임. 아직이다
    assert!(take_ready(&mut 대기).is_none(), "메뉴 없이 그리는 프레임");
    assert!(대기.is_some());
    // 프레임 N+2 — 이제 띄운다. 화면에 올라가 있는 것은 N+1(메뉴 없는 화면)이다
    let 꺼낸것 = take_ready(&mut 대기).expect("셋째 프레임에 띄운다");
    assert_eq!(꺼낸것.folder, std::path::PathBuf::from(r"D:\작업"));
    assert!(대기.is_none(), "꺼냈으면 비어야 한다 — 두 번 뜨지 않는다");

    // 빈 채로 더 불러도 아무 일이 없다
    assert!(take_ready(&mut 대기).is_none());
}

#[test]
pub(super) fn 열기_응답은_번호가_같을_때만_받는다() {
    let opened = |ticket| Response::Opened {
        ticket,
        items: vec![줄(1, "열기")],
        verbs: vec![Some("open".into())],
    };
    assert_eq!(
        accept_opened(2, ShellState::Loading, opened(1)),
        Arrival::Ignore
    );
    assert_eq!(
        accept_opened(1, ShellState::Loading, opened(1)),
        Arrival::Fill {
            items: vec![줄(1, "열기")],
            verbs: vec![Some("open".into())],
        }
    );
    assert_eq!(
        accept_opened(1, ShellState::Loading, Response::OpenFailed { ticket: 1 }),
        Arrival::Fail
    );
    // 시한 뒤(`Failed`)에 늦게 온 같은 번호의 항목은 받는다(D10), 채운 뒤에는 버린다
    assert!(matches!(
        accept_opened(1, ShellState::Failed, opened(1)),
        Arrival::Fill { .. }
    ));
    assert_eq!(
        accept_opened(1, ShellState::Ready, opened(1)),
        Arrival::Ignore
    );
}

#[test]
pub(super) fn 펼치기_응답은_지금_펼친_손잡이일_때만_받는다() {
    let 손잡이 = crate::fs::shell_menu::SubmenuHandle::for_test(7, 3);
    let 다른것 = crate::fs::shell_menu::SubmenuHandle::for_test(8, 4);
    let 펼침 = OpenSubmenu::Shell(
        손잡이,
        vec![shell_context_menu::loading_submenu_item()],
        shell_context_menu::MenuIcons::for_test(),
    );
    let expanded = |ticket, handle| Response::Expanded {
        ticket,
        handle,
        items: vec![줄(5, "텍스트 문서")],
    };
    assert_eq!(
        accept_expanded(1, Some(&펼침), expanded(1, 손잡이)),
        Some(vec![줄(5, "텍스트 문서")])
    );
    assert_eq!(accept_expanded(1, Some(&펼침), expanded(2, 손잡이)), None);
    assert_eq!(accept_expanded(1, Some(&펼침), expanded(1, 다른것)), None);
    assert_eq!(accept_expanded(1, None, expanded(1, 손잡이)), None);
}
