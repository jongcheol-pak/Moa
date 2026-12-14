use super::*;

/// eframe 이벤트 루프에 메시지 훅을 건다 — 창을 만들기 전에 불러야 한다
pub fn install(options: &mut eframe::NativeOptions) {
    options.event_loop_builder = Some(Box::new(|builder| {
        let mut state = PaintState::default();
        builder.with_msg_hook(move |raw| {
            // 안전성: winit은 `PeekMessageW`로 채운 유효한 `MSG`의 주소를 넘기고,
            // 그 값은 이 호출 동안 살아 있다
            let msg = unsafe { &*(raw as *const MSG) };
            state.on_message(msg)
        });
    }));
}

impl PaintState {
    /// 메시지 하나를 본다 — 직접 처리했으면 `true`(winit은 그 메시지를 다시 넘기지 않는다)
    pub(super) fn on_message(&mut self, msg: &MSG) -> bool {
        if !self.raw_mouse_removed {
            self.raw_mouse_removed = true;
            remove_raw_mouse_input();
        }
        let hwnd = msg.hwnd.0 as isize;
        match msg.message {
            WM_PAINT if self.window == Some(hwnd) => {
                self.last_paint = Some(Instant::now());
                false
            }
            WM_MOUSEMOVE => {
                self.window = Some(hwnd);
                if !should_force_paint(self.last_paint, Instant::now()) {
                    return false;
                }
                // 시작 시각으로 잰다 — 끝난 시각으로 재면 그리기(수직 동기 대기 포함)에 든
                // 시간만큼 주기가 늘어난다
                self.last_paint = Some(Instant::now());
                dispatch_then_paint(msg);
                true
            }
            _ => false,
        }
    }
}

/// 이 프로세스의 raw 마우스 입력(HID 사용 페이지 1·사용 2) 등록을 걷는다.
///
/// 실패하면 그대로 둔다 — `WM_INPUT`이 계속 오는 것뿐이고, 그리기 강제는 따로 돈다
pub(super) fn remove_raw_mouse_input() {
    let device = [RAWINPUTDEVICE {
        usUsagePage: 1,
        usUsage: 2,
        dwFlags: RIDEV_REMOVE,
        // `RIDEV_REMOVE`에서는 대상 창을 비워야 한다
        hwndTarget: Default::default(),
    }];
    // 안전성: 스택의 배열 하나와 그 원소 크기를 넘긴다 — 호출 동안만 읽힌다
    unsafe {
        let _ = RegisterRawInputDevices(&device, std::mem::size_of::<RAWINPUTDEVICE>() as u32);
    }
}
