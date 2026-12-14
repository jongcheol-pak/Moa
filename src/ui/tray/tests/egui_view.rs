use super::*;

#[test]
pub(super) fn 우리_메시지가_아니면_처리하지_않는다() {
    // 안전성: 창 핸들을 쓰지 않는 경로만 탄다(메시지 번호가 달라 즉시 반환)
    let handled = unsafe { handle_callback(HWND::default(), WM_APP, LPARAM(0)) };
    assert!(!handled, "남의 메시지를 가로챘다");
}
