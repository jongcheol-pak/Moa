use super::*;
use eframe::egui;

impl ShellHost {
    /// eframe 창에서 HWND를 얻고 서브클래스를 설치한다.
    /// HWND를 얻지 못하면(다른 백엔드·headless) `None` — 호출부는 셸 메뉴를 비활성한다
    pub fn new(cc: &eframe::CreationContext<'_>) -> Option<ShellHost> {
        let handle = cc.window_handle().ok()?;
        let RawWindowHandle::Win32(win32) = handle.as_raw() else {
            return None;
        };
        let hwnd = HWND(win32.hwnd.get() as *mut core::ffi::c_void);
        // 창 프로시저가 화면을 깨울 통로 — `WM_APPCOMMAND`는 winit을 거치지 않아
        // 이것이 없으면 표시만 남고 다음 프레임이 오지 않는다
        let _ = REPAINT.set(cc.egui_ctx.clone());
        // 안전성: 방금 얻은 유효한 창 핸들에 표준 서브클래스 등록.
        // 창이 파괴되면 서브클래스도 함께 사라지므로 별도 해제는 필요 없다
        unsafe {
            let _ = SetWindowSubclass(hwnd, Some(shell_menu_proc), SUBCLASS_ID, 0);
        }
        Some(ShellHost { hwnd })
    }

    /// 지금 마우스 커서가 이 창의 어디에 있는가 — **논리 pt**로 돌려준다 (FR-61).
    ///
    /// **egui의 포인터를 쓸 수 없어 Win32로 직접 잰다** — OS 드래그가 도는 동안에는
    /// `WM_MOUSEMOVE`가 오지 않아 egui의 `hover_pos`가 드래그 시작 전 값에 굳어 있고,
    /// winit이 주는 파일 드롭 이벤트에는 좌표가 실려 있지 않다.
    ///
    /// 창 밖이거나 커서를 읽지 못하면 `None`이다 — 부르는 쪽이 아무 일도 하지 않는다
    pub fn cursor_client_pos(&self, pixels_per_point: f32) -> Option<egui::Pos2> {
        let mut point = POINT { x: 0, y: 0 };
        // 안전성: 스택에 있는 POINT 하나를 채우고, 유효한 창 핸들로 좌표계를 옮긴다.
        // 둘 다 실패하면 커서 자리를 모르는 것이라 아무 일도 하지 않는다
        unsafe {
            GetCursorPos(&mut point).ok()?;
            if !ScreenToClient(self.hwnd, &mut point).as_bool() {
                return None;
            }
        }
        Some(client_px_to_pt((point.x, point.y), pixels_per_point))
    }
}

/// 클라이언트 **물리 픽셀**을 egui의 **논리 pt**로 옮긴다 (FR-61).
///
/// `to_screen`의 반대 방향이다 — 그쪽은 논리 pt에 배율을 곱해 물리 픽셀을 만들고
/// (`ui::app`의 셸 메뉴 호출부), 이쪽은 물리 픽셀을 배율로 나눈다. **이 환산이 빠지면
/// 배율 125%·150% 화면에서 놓은 패널과 실제로 받는 패널이 어긋난다.**
///
/// Win32 호출과 떼어 둔 이유는 이것만 시험할 수 있게 하기 위함이다 — 커서를 읽는 쪽은
/// 실제 창이 있어야 돈다
pub fn client_px_to_pt(px: (i32, i32), pixels_per_point: f32) -> egui::Pos2 {
    // 배율이 0이면 나눌 수 없다 — 그런 값은 오지 않지만 오면 1배로 본다
    let scale = if pixels_per_point > 0.0 {
        pixels_per_point
    } else {
        1.0
    };
    egui::pos2(px.0 as f32 / scale, px.1 as f32 / scale)
}

/// 창 프로시저가 화면을 깨울 통로 (`ShellHost::new`가 채운다).
///
/// 트레이가 `OnceLock`에 통로를 두는 것과 같은 이유다 — 창은 하나뿐이라
/// 프로세스 수명과 같은 자리에 두면 해제 시점 문제가 아예 없다
pub(super) static REPAINT: std::sync::OnceLock<egui::Context> = std::sync::OnceLock::new();

/// 창 서브클래스 프로시저 — 메뉴 모달 중의 소유자 메시지를 셸에 전달한다.
/// 메뉴가 떠 있지 않으면 `forward_menu_msg`가 `None`을 주므로 원래 프로시저로 넘긴다
unsafe extern "system" fn shell_menu_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    // 트레이 아이콘 조작이 먼저다 — 셸 메뉴와 메시지 번호가 겹치지 않으므로 순서는
    // 성능 문제일 뿐이지만, 트레이는 창이 숨은 동안에도 와야 하는 유일한 경로다
    if unsafe { crate::ui::tray::handle_callback(hwnd, msg, lparam) } {
        return LRESULT(0);
    }
    if let Some(result) = forward_menu_msg(msg, wparam, lparam) {
        return result;
    }
    // 마우스 옆 버튼이 `WM_APPCOMMAND`로 오는 경우 — **여기서 삼킨다**. 위의 `Ctrl+V`와
    // 달리 넘겨 봐야 winit이 모르는 메시지이고, 넘기면 셸이 기본 처리로 다른 창에
    // 되돌려 보낸다. 처리했음을 알리려면 TRUE를 돌려주어야 한다
    if msg == WM_APPCOMMAND
        && let Some(nav) = app_nav_from_lparam(lparam.0)
    {
        NAV_PRESSED.set(Some(nav));
        // 이 메시지는 winit을 거치지 않아 스스로 화면을 깨워야 한다
        if let Some(ctx) = REPAINT.get() {
            ctx.request_repaint();
        }
        return LRESULT(1);
    }
    // `Ctrl+V`만 여기서 본다 — **메시지를 삼키지 않고 표시만 남긴다**(아래에서 winit으로
    // 그대로 넘어간다). 다른 키는 egui가 정상으로 넘겨주므로 손대지 않는다
    if msg == WM_KEYDOWN && wparam.0 as u16 == VK_V.0 {
        // 안전성: `GetKeyState`는 이 스레드의 키보드 상태를 읽기만 한다
        let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
        if ctrl {
            PASTE_PRESSED.set(true);
        }
    }
    // 안전성: 그 외 메시지는 원래(winit) 창 프로시저로 위임한다
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}
