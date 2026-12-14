use super::*;
use eframe::egui;

/// 창 프로시저가 앱과 이어지는 통로.
///
/// **`OnceLock`에 두는 이유**: `SetWindowSubclass`의 참조 데이터에 `Box::into_raw`를 실으면
/// 그것을 언제 되돌려 받을지가 문제가 된다 — `RemoveWindowSubclass`보다 먼저 해제하면
/// 이후 도착하는 메시지가 해제된 메모리를 읽는다(`ShellHost`는 "창이 파괴되면 서브클래스도
/// 사라진다"는 전제로 `Drop`을 두지 않았다). 앱 인스턴스가 하나뿐이라 프로세스 수명과
/// 같은 자리에 두면 그 문제가 아예 없고 `unsafe` 표면도 늘지 않는다
pub(super) struct TrayContext {
    tx: Sender<TrayEvent>,
    ctx: egui::Context,
}

pub(super) static TRAY: OnceLock<TrayContext> = OnceLock::new();

/// 창 프로시저가 쓸 통로를 등록한다 (앱 시작 때 한 번).
///
/// 두 번째 호출은 조용히 무시된다 — 창은 하나뿐이라 두 번 부를 일이 없다
pub fn install_channel(tx: Sender<TrayEvent>, ctx: egui::Context) {
    let _ = TRAY.set(TrayContext { tx, ctx });
}

/// 트레이 콜백 메시지를 처리한다. 우리 메시지가 아니면 `false`.
///
/// # 안전성
/// 창 프로시저 안에서만 부른다 — `hwnd`가 우리 창이어야 한다
pub(crate) unsafe fn handle_callback(hwnd: HWND, msg: u32, lparam: LPARAM) -> bool {
    // 탐색기가 되살아났다 — 사라진 아이콘을 다시 올려야 한다
    if msg != 0 && msg == taskbar_created_message() {
        notify(TrayEvent::Recreated);
        return false; // 다른 곳도 이 통지를 봐야 하므로 삼키지 않는다
    }
    // 두 번째 프로세스가 "네가 이미 떠 있으니 나와라"고 알렸다 (FR-51).
    // 하는 일이 트레이 더블클릭과 같으므로 같은 루틴을 그대로 쓴다
    if msg != 0 && msg == crate::app::single_instance::wake_message() {
        // 안전성: 우리 창 프로시저가 받은 메시지라 `hwnd`는 우리 창이다
        unsafe { restore_window(hwnd) };
        notify(TrayEvent::Shown);
        return true;
    }
    if msg != TRAY_CALLBACK {
        return false;
    }
    // 알림 영역은 마우스 메시지를 `lparam`의 아래 16비트에 실어 보낸다
    match (lparam.0 as u32) & 0xFFFF {
        WM_LBUTTONDBLCLK => {
            // 안전성: 유효한 창 핸들에 대한 표시 요청
            unsafe { restore_window(hwnd) };
            notify(TrayEvent::Shown);
            true
        }
        WM_RBUTTONUP => {
            // 안전성: 같은 창의 커서 위치에 메뉴를 띄운다
            match unsafe { popup_menu(hwnd) } {
                Some(CMD_SHOW) => {
                    unsafe { restore_window(hwnd) };
                    notify(TrayEvent::Shown);
                }
                Some(CMD_QUIT) => {
                    // 끝내기 전에 창을 되살린다 — 그래야 프레임이 돌아 세션이 저장된다
                    unsafe { restore_window(hwnd) };
                    notify(TrayEvent::Quit);
                }
                _ => {}
            }
            true
        }
        _ => false,
    }
}

/// 앱에 사후 통지를 보내고 화면을 깨운다
pub(super) fn notify(event: TrayEvent) {
    let Some(tray) = TRAY.get() else {
        return;
    };
    // 수신부가 사라졌으면(앱이 끝나는 중) 전송 실패는 무해하다
    let _ = tray.tx.send(event);
    tray.ctx.request_repaint();
}
