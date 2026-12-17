#![windows_subsystem = "windows"]

use gpui::{AppContext, WindowOptions};
use gpui_component::{Root, TitleBar};
use moa::app;
use moa::app::settings::{SessionLoad, load_session};
use moa::ui::app::{ExplorerApp, init_com, uninit_com};
use moa::ui::window::{MoaWindow, start_bounds, wake_channel};

fn disable_direct_composition() {
    // SAFETY: main 첫 줄에서만 부른다 — 다른 스레드를 띄우기 전이라 환경을 동시에 읽는 스레드가 없다
    unsafe { std::env::set_var("GPUI_DISABLE_DIRECT_COMPOSITION", "1") };
}

fn main() {
    disable_direct_composition();
    // **가장 먼저 판정한다** (FR-51) — 두 번째 프로세스라면 COM 초기화·세션 읽기가
    // 전부 헛일이고, 세션 파일을 읽는 동안 첫 프로세스가 그것을 쓰고 있을 수도 있다
    let instance = moa::app::single_instance::acquire();
    if !instance.is_first() {
        // 이미 떠 있는 앱을 앞으로 불러내고 조용히 물러난다 —
        // 창이 둘이 되면 두 프로세스가 같은 설정 파일에 서로 덮어쓴다
        moa::app::single_instance::wake_existing();
        return;
    }

    // 자동 실행으로 시작했으면 창 없이 트레이로만 올라온다 (FR-49, D9) —
    // 부팅할 때마다 창이 튀어나오는 것이 자동 실행을 끄게 만드는 가장 흔한 이유다
    let start_hidden = moa::app::autostart::started_by_autostart();

    // 임시 FTP 명령 기록 — `MOA_FTP_TRACE=1`일 때만 켜진다. 첫 연결보다 먼저 걸어야 한다
    moa::remote::wire_trace::install();
    moa::perf::install();

    let com = init_com();
    // 셸 팝업 메뉴를 다크로 만드는 프로세스 전역 정책 — 창을 만들기 전에 켜야 적용된다.
    // 제목 표시줄은 앱이 직접 그리므로(FR-22) 이 정책의 대상이 아니지만,
    // 우클릭 셸 컨텍스트 메뉴(FR-8)는 여전히 이 정책으로 다크가 된다
    app::theme::enable_dark_mode();
    let (session, salvaged) = match load_session() {
        SessionLoad::Loaded(session) => (Some(*session), None),
        SessionLoad::Corrupt(salvaged) => (None, Some(salvaged)),
        SessionLoad::Missing => (None, None),
    };
    moa::i18n::set_language(
        session
            .as_ref()
            .map(|session| session.settings.language)
            .or(salvaged.as_ref().map(|salvaged| salvaged.settings.language))
            .unwrap_or_default(),
    );
    let (repaint, wake) = wake_channel();
    let mut explorer = ExplorerApp::new(com, session, start_hidden, &repaint);
    if let Some(salvaged) = salvaged {
        explorer.adopt_salvaged(salvaged);
    }
    #[cfg(debug_assertions)]
    if moa::ui::app::fake_remote_requested(std::env::args()) {
        explorer.use_fake_remote();
    }
    let bounds = start_bounds(&explorer);
    gpui_platform::application()
        .with_assets(moa::ui::icon::Assets)
        .run(move |cx| {
            gpui_component::init(cx);
            gpui_component::Theme::change(gpui_component::ThemeMode::Dark, None, cx);
            let theme = gpui_component::Theme::global_mut(cx);
            theme.list_active = moa::ui::theme::selected_row_background(theme.list_hover);
            let font_family = explorer.font_family(cx.text_system());
            gpui_component::Theme::global_mut(cx).font_family = font_family.into();
            let options = WindowOptions {
                window_bounds: Some(bounds),
                ..TitleBar::window_options()
            };
            cx.open_window(options, move |window, cx| {
                let view = cx.new(|cx| MoaWindow::new(explorer, repaint, wake, window, cx));
                cx.new(|cx| Root::new(view, window, cx))
            })
            .detach();
        });
    // 안전성: init_com과 같은 스레드에서 1회 호출한다 (owned일 때만 실제 해제)
    unsafe { uninit_com(com) };
}
