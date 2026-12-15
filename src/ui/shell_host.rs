//! Win32 셸 컨텍스트 메뉴 연동 (FR-8)
//!
//! 기존 `fs::shell_menu`를 그대로 재사용한다. 필요한 것은 두 가지뿐이다:
//! ① GPUI 창의 **HWND** ② 그 창의 **창 프로시저에 끼어들 지점**.
//!
//! ②가 필요한 이유: 셸 메뉴의 "보내기" 같은 서브메뉴는 `IContextMenu2/3`가
//! `WM_INITMENUPOPUP` 등을 받아야 채워지는데, GPUI는 그 메시지를 우리 코드로 넘겨주지 않는다.
//! 그래서 창을 서브클래싱해 `forward_menu_msg`로 전달한다(서브클래스가 없으면 서브메뉴가 빈다).
use crate::fs::shell_menu::{forward_menu_msg, show_context_menu};
use crate::fs::shell_menu_worker::ShellMenuWorker;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_V};
use windows::Win32::UI::Shell::{
    DefSubclassProc, SHELLEXECUTEINFOW, SetWindowSubclass, ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    HTCAPTION, HTTOP, SW_HIDE, SW_SHOW, SW_SHOWNORMAL, ShowWindow, WM_APPCOMMAND, WM_KEYDOWN,
    WM_NCHITTEST,
};
use windows::core::{HSTRING, PCWSTR, w};

/// 서브클래스 식별자 — 이 바이너리가 붙인 것임을 구분하는 임의의 상수
const SUBCLASS_ID: usize = 1;

/// 셸 메뉴를 띄울 창 핸들 보유자
pub struct ShellHost {
    hwnd: HWND,
}

static WAKE: std::sync::OnceLock<crate::fs::file_op::Wake> = std::sync::OnceLock::new();

impl ShellHost {
    /// 창에서 HWND를 얻고 서브클래스를 설치한다.
    /// HWND를 얻지 못하면(다른 백엔드·headless) `None` — 호출부는 셸 메뉴를 비활성한다
    pub fn attach(
        window: &impl HasWindowHandle,
        wake: crate::fs::file_op::Wake,
    ) -> Option<ShellHost> {
        let handle = window.window_handle().ok()?;
        let RawWindowHandle::Win32(win32) = handle.as_raw() else {
            return None;
        };
        let hwnd = HWND(win32.hwnd.get() as *mut core::ffi::c_void);
        let _ = WAKE.set(wake);
        // 안전성: 방금 얻은 유효한 창 핸들에 표준 서브클래스 등록.
        // 창이 파괴되면 서브클래스도 함께 사라지므로 별도 해제는 필요 없다
        unsafe {
            let _ = SetWindowSubclass(hwnd, Some(shell_menu_proc), SUBCLASS_ID, 0);
        }
        Some(ShellHost { hwnd })
    }

    /// 창을 보이거나 숨긴다 — 트레이로 보낼 때와 자동 실행 숨김에 쓴다 (FR-49·FR-50)
    pub fn set_visible(&self, visible: bool) {
        let command = if visible { SW_SHOW } else { SW_HIDE };
        // SAFETY: 이 구조체가 쥔 창 핸들의 표시 상태만 바꾼다
        unsafe {
            let _ = ShowWindow(self.hwnd, command);
        }
    }

    /// 이 앱 창의 핸들 — 창 자체를 다루는 Win32 설정(DWM 속성 등)에 쓴다.
    /// HWND를 잡아 두는 곳이 여기뿐이라, 창 핸들이 필요한 쪽은 이 값을 빌려 간다
    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    /// **종전 Windows 표준 메뉴**를 화면 좌표에 띄운다 — `기본 메뉴`가 여는 그것이다.
    ///
    /// `items`가 비면 폴더 배경 메뉴("새로 만들기" 포함)가 나온다.
    /// 메뉴가 닫힐 때까지 이 호출은 반환하지 않는다(TrackPopupMenuEx 모달 루프)
    pub fn popup(&self, folder: &Path, items: &[PathBuf], screen_x: i32, screen_y: i32) {
        show_context_menu(self.hwnd, folder, items, screen_x, screen_y);
    }

    /// 셸 메뉴 워커를 띄운다 (FR-8) — 셸 대화가 이 창에 붙도록 핸들 값을 넘긴다.
    ///
    /// 우리가 그리는 메뉴의 셸 조회(열기·하위 메뉴 채움·실행)는 전부 그 워커가 한다 —
    /// UI 스레드에서 돌리면 우클릭마다 0.3~1.8초 창이 멈춘다(`fs::shell_menu_worker`)
    pub fn spawn_menu_worker(&self) -> Option<ShellMenuWorker> {
        ShellMenuWorker::spawn(self.hwnd.0 as isize)
    }

    /// 클라이언트 좌표(물리 픽셀)를 셸 메뉴가 요구하는 화면 좌표로 바꾼다
    pub fn to_screen(&self, client_x: i32, client_y: i32) -> (i32, i32) {
        let mut point = POINT {
            x: client_x,
            y: client_y,
        };
        // 안전성: 유효한 창 핸들 + 스택에 있는 POINT 하나를 변환한다
        unsafe {
            let _ = ClientToScreen(self.hwnd, &mut point);
        }
        (point.x, point.y)
    }
}

/// 파일을 연결 프로그램으로 연다 (FR-7).
/// 실패해도 셸이 자기 UI로 알리므로 여기서는 따로 알리지 않는다
pub fn execute(path: &Path) {
    let file = HSTRING::from(path.to_string_lossy().as_ref());
    let mut sei = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        lpVerb: w!("open"),
        lpFile: PCWSTR(file.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // 안전성: sei와 file은 호출이 끝날 때까지 살아 있는 지역 소유다
    unsafe {
        let _ = ShellExecuteExW(&mut sei);
    }
}

/// `WM_APPCOMMAND`의 명령 번호를 `lParam`에서 꺼낼 때 걸러 낼 자리
/// (`GET_APPCOMMAND_LPARAM` — 상위 워드에서 장치 비트 `FAPPCOMMAND_MASK`를 뗀다)
const APPCOMMAND_MASK: u16 = 0x0FFF;
/// `APPCOMMAND_BROWSER_BACKWARD`
const APPCOMMAND_BROWSER_BACKWARD: u16 = 1;
/// `APPCOMMAND_BROWSER_FORWARD`
const APPCOMMAND_BROWSER_FORWARD: u16 = 2;

/// 마우스 옆 버튼이 가리키는 방향 — 창이 본 것을 다음 프레임이 명령으로 바꾼다
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppNav {
    Back,
    Forward,
}

thread_local! {
    /// 마우스 옆 버튼(뒤로·앞으로)이 눌렸다 — 다음 프레임이 거둬 간다.
    static NAV_PRESSED: std::cell::Cell<Option<AppNav>> = const { std::cell::Cell::new(None) };

    /// `Ctrl+V`가 눌렸다 — 다음 프레임이 거둬 간다 (FR-12).
    ///
    /// UI 스레드 전용이라 `thread_local`로 충분하다 — 창 프로시저도 그 스레드에서 돈다
    static PASTE_PRESSED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// `Ctrl+V`가 눌렸는지 거두고 표시를 내린다 — 프레임마다 한 번 부른다
pub fn take_paste_pressed() -> bool {
    PASTE_PRESSED.replace(false)
}

/// 마우스 옆 버튼이 눌렸는지 거두고 표시를 내린다 — 프레임마다 한 번 부른다
pub fn take_app_nav() -> Option<AppNav> {
    NAV_PRESSED.replace(None)
}

/// `WM_APPCOMMAND`의 `lParam`에서 우리가 쓰는 두 명령을 가려낸다.
///
/// Win32 호출과 떼어 둔 이유는 이것만 시험할 수 있게 하기 위함이다
fn app_nav_from_lparam(lparam: isize) -> Option<AppNav> {
    match ((lparam >> 16) as u16) & APPCOMMAND_MASK {
        APPCOMMAND_BROWSER_BACKWARD => Some(AppNav::Back),
        APPCOMMAND_BROWSER_FORWARD => Some(AppNav::Forward),
        _ => None,
    }
}

fn top_edge_hit(below: u32) -> u32 {
    if below == HTCAPTION { HTTOP } else { below }
}

fn with_screen_y(lparam: isize, y: i32) -> isize {
    (((y as u16 as u32) << 16) | (lparam as u32 & 0xFFFF)) as isize
}

fn title_middle_y(hwnd: HWND) -> i32 {
    let mut origin = POINT::default();
    // SAFETY: 유효한 창 핸들 + 스택의 POINT 하나를 변환하고 DPI 를 읽기만 한다
    let dpi = unsafe {
        let _ = ClientToScreen(hwnd, &mut origin);
        GetDpiForWindow(hwnd)
    };
    origin.y + (crate::ui::titlebar::TITLEBAR_HEIGHT / 2.0 * dpi as f32 / 96.0) as i32
}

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
    if msg == WM_NCHITTEST {
        // SAFETY: 받은 판정 메시지를 원래 창 프로시저에 넘기고, 위쪽 변이면 같은 x 의 타이틀바 가운데 점으로 한 번 더 묻는다
        let hit = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
        if hit.0 as u32 != HTTOP {
            return hit;
        }
        let below = LPARAM(with_screen_y(lparam.0, title_middle_y(hwnd)));
        // SAFETY: 위와 같은 창 프로시저에 판정 점만 바꿔 넘긴다
        let below = unsafe { DefSubclassProc(hwnd, msg, wparam, below) };
        return LRESULT(top_edge_hit(below.0 as u32) as isize);
    }
    if msg == WM_APPCOMMAND
        && let Some(nav) = app_nav_from_lparam(lparam.0)
    {
        NAV_PRESSED.set(Some(nav));
        if let Some(wake) = WAKE.get() {
            wake();
        }
        return LRESULT(1);
    }
    if msg == WM_KEYDOWN && wparam.0 as u16 == VK_V.0 {
        // 안전성: `GetKeyState`는 이 스레드의 키보드 상태를 읽기만 한다
        let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
        if ctrl {
            PASTE_PRESSED.set(true);
        }
    }
    // SAFETY: 받은 메시지를 그대로 원래 창 프로시저에 넘긴다
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{HTCLIENT, HTCLOSE, HTMAXBUTTON, HTMINBUTTON};

    #[test]
    fn 브라우저_뒤로_앞으로만_가려낸다() {
        // 2026-09-03 실측 — 옆 버튼이 `WM_APPCOMMAND cmd=1`(뒤로)·`cmd=2`(앞으로)로 왔다.
        // 상위 워드에는 장치 비트(`FAPPCOMMAND_MOUSE` = 0x8000)가 함께 실려 있어
        // 그것을 떼지 않으면 어느 명령인지 알아볼 수 없다
        let 마우스가_보낸 = |cmd: u16| ((0x8000u32 | cmd as u32) << 16) as isize;
        assert_eq!(app_nav_from_lparam(마우스가_보낸(1)), Some(AppNav::Back));
        assert_eq!(app_nav_from_lparam(마우스가_보낸(2)), Some(AppNav::Forward));
        // 키보드가 보낸 것(장치 비트 0)도 같은 자리에서 읽힌다
        assert_eq!(app_nav_from_lparam(1 << 16), Some(AppNav::Back));
        // 볼륨·미디어 등 다른 명령은 우리 것이 아니다 — 삼키지 않고 넘어가야 한다
        assert_eq!(app_nav_from_lparam(마우스가_보낸(9)), None);
        assert_eq!(app_nav_from_lparam(0), None);
    }

    #[test]
    fn 위쪽_변은_창_단추와_토글에_양보한다() {
        assert_eq!(top_edge_hit(HTCLOSE), HTCLOSE);
        assert_eq!(top_edge_hit(HTMAXBUTTON), HTMAXBUTTON);
        assert_eq!(top_edge_hit(HTMINBUTTON), HTMINBUTTON);
        assert_eq!(top_edge_hit(HTCLIENT), HTCLIENT);
    }

    #[test]
    fn 제목_자리의_위쪽_변은_크기_조절로_남는다() {
        assert_eq!(top_edge_hit(HTCAPTION), HTTOP);
    }

    #[test]
    fn 판정_점은_x를_두고_y만_바꾼다() {
        let lparam = ((-4i16 as u16 as u32) << 16 | (-8i16 as u16 as u32)) as isize;
        let moved = with_screen_y(lparam, 14);
        assert_eq!(moved as u16 as i16, -8);
        assert_eq!((moved >> 16) as u16 as i16, 14);
        let moved = with_screen_y(lparam, -2);
        assert_eq!((moved >> 16) as u16 as i16, -2);
    }
}
