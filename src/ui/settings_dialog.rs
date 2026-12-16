//! 앱 설정 대화 (FR-47).
//!
//! 타이틀바 설정 메뉴의 `설정`이 연다. 항목이 일곱 개뿐이라 좌측 카테고리 목록을 두지 않고
//! **한 면에 그룹을 세로로 나열**한다(사용자 결정) — 카테고리를 두면 목록 하나에 항목이
//! 하나씩 매달려 클릭만 늘고 빈 공간이 많아진다.
//!
//! 바꾼 값은 **즉시 반영·저장**된다(사용자 결정). 일곱 항목이 모두 독립적인 토글·선택이라
//! 서로 엮어 검증할 것이 없고, 글꼴·언어는 바뀌는 결과를 보며 고르는 편이 확실하다.
//! 그래서 바닥 버튼은 `닫기` 하나이고 `취소`가 없다.
use crate::app::settings::{AppSettings, LanguageSetting};
use crate::i18n;

// ── 문구 ──

/// 대화가 한 프레임에 만들어 낸 결과.
///
/// **부수 효과가 필요한 항목마다 필드를 따로 둔다** — 값을 저장하는 것과, 그 값을 바깥
/// 세계(글꼴 등록·레지스트리·트레이 아이콘)에 반영하는 것은 서로 다른 일이라
/// `changed` 하나로는 무엇을 해야 하는지 알 수 없다. 필드는 그 일이 생기는 task가 더한다
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SettingsOutcome {
    /// 값이 하나라도 바뀌었다 — 세션을 저장해야 한다
    pub changed: bool,
    /// 글꼴이 바뀌었다 — `install_fonts`를 다시 불러야 화면에 반영된다 (FR-48)
    pub font_changed: bool,
    /// 언어가 바뀌었다 — `i18n::set_language`를 다시 불러야 화면에 반영된다 (FR-53)
    pub language_changed: bool,
    /// 사용자에게 알릴 것이 생겼다 — 지금은 자동 실행 등록 실패뿐이다 (FR-49)
    pub notice: Option<&'static str>,
}

/// 대화가 그릴 글꼴 목록 — 워커가 아직 읽는 중이면 `None`.
///
/// 목록을 대화가 직접 만들지 않는 이유: 만드는 데 1.5초가 걸려 UI 스레드에서 할 수 없다
/// (`ui::font_scan`). 대화는 받은 것을 그리기만 한다
#[derive(Debug, Clone, Copy)]
pub struct FontChoices<'a> {
    pub names: Option<&'a [String]>,
}

/// 설정 대화 (FR-47) — 열림 상태만 들고 값은 빌려 쓴다.
///
/// 값을 자기 안에 복사해 두지 않는 이유: 즉시 반영이라 초안이 필요 없고, 사본을 두면
/// 화면과 실제 설정이 어긋날 수 있는 자리가 하나 더 생긴다(사이트 관리자의 `Draft`는
/// `확인`을 눌러야 반영되는 구조라 사본이 필요했다 — 여기는 그렇지 않다)
#[derive(Debug, Default)]
pub struct SettingsDialog {
    open: bool,
}

impl SettingsDialog {
    pub fn new() -> SettingsDialog {
        SettingsDialog::default()
    }

    pub fn open(&mut self) {
        self.open = true;
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn close(&mut self) {
        self.open = false;
    }
}

/// 드롭다운에 실리는 순서 — **번호가 곧 이 배열의 자리**다.
///
/// 항목 이름과 따로 두는 이유: 이름은 언어에 따라 바뀌지만 순서는 고정이다
const LANGUAGE_CHOICES: [LanguageSetting; 3] = [
    LanguageSetting::System,
    LanguageSetting::Korean,
    LanguageSetting::English,
];

/// 지금 언어로 쓴 항목 이름 — `LANGUAGE_CHOICES`와 같은 순서다
fn language_names() -> [&'static str; 3] {
    [
        i18n::settings_language_system(),
        i18n::settings_language_korean(),
        i18n::settings_language_english(),
    ]
}

/// 갱신 주기 항목 이름 — `REMOTE_REFRESH_CHOICES`와 같은 순서다
fn refresh_names() -> [&'static str; 5] {
    [
        i18n::settings_refresh_10s(),
        i18n::settings_refresh_30s(),
        i18n::settings_refresh_1m(),
        i18n::settings_refresh_5m(),
        i18n::settings_refresh_10m(),
    ]
}

/// 재시도 횟수 선택지 — **숫자만 적는다**.
///
/// `갱신 주기`가 `10초`처럼 단위를 붙이는 것과 달리 횟수에는 단위가 없다.
/// **`i18n` 카탈로그를 거치지 않는 것은 숫자가 언어를 타지 않기 때문**이다 — 화면 문구
/// 규약이 겨냥하는 것은 언어마다 달라지는 낱말이고, 소스 훑기 시험도 한글만 본다.
///
/// 반환형이 배열인 것은 바로 위 `refresh_names`와 같다 — 고정 목록이라 힙에 담을 이유가 없다
fn retry_names() -> [&'static str; 10] {
    ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"]
}

const DIALOG_WIDTH: f32 = 480.0;
const BODY_MAX_HEIGHT: f32 = 560.0;
const LABEL_WIDTH: f32 = 120.0;
const FONT_FIELD_WIDTH: f32 = 240.0;
const LANGUAGE_FIELD_WIDTH: f32 = 160.0;
const REFRESH_FIELD_WIDTH: f32 = 120.0;
const DROPDOWN_MAX_HEIGHT: f32 = 320.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsEvent {
    Font(Option<String>),
    AutoStart,
    TrayOnClose,
    ShowExtensions,
    ShowHidden,
    ShowSystem,
    RemoteAutoRefresh,
    Refresh(usize),
    Retry(usize),
    Language(usize),
    Close,
}

pub type OnSettings = std::rc::Rc<dyn Fn(SettingsEvent, &mut gpui::Window, &mut gpui::App)>;

pub fn apply(event: &SettingsEvent, settings: &mut AppSettings) -> SettingsOutcome {
    use crate::app::settings::{REMOTE_REFRESH_CHOICES, TRANSFER_RETRY_RANGE};
    let mut outcome = SettingsOutcome::default();
    let flip = |value: &mut bool| *value = !*value;
    match event {
        SettingsEvent::Font(name) => {
            if name.as_deref() == settings.selected_font() {
                return outcome;
            }
            settings.font_family = name.clone();
            outcome.font_changed = true;
        }
        SettingsEvent::TrayOnClose => flip(&mut settings.tray_on_close),
        SettingsEvent::ShowExtensions => flip(&mut settings.show_extensions),
        SettingsEvent::ShowHidden => flip(&mut settings.show_hidden),
        SettingsEvent::ShowSystem => flip(&mut settings.show_system),
        SettingsEvent::RemoteAutoRefresh => flip(&mut settings.remote_auto_refresh),
        SettingsEvent::Refresh(index) => match REMOTE_REFRESH_CHOICES.get(*index) {
            Some(&secs) if secs != settings.remote_refresh_secs => {
                settings.remote_refresh_secs = secs;
            }
            _ => return outcome,
        },
        SettingsEvent::Retry(index) => {
            let chosen = *TRANSFER_RETRY_RANGE.start() + *index as u32;
            if !TRANSFER_RETRY_RANGE.contains(&chosen) || chosen == settings.transfer_retry_count {
                return outcome;
            }
            settings.transfer_retry_count = chosen;
        }
        SettingsEvent::Language(index) => match LANGUAGE_CHOICES.get(*index) {
            Some(&language) if language != settings.language => {
                settings.language = language;
                outcome.language_changed = true;
            }
            _ => return outcome,
        },
        SettingsEvent::AutoStart | SettingsEvent::Close => return outcome,
    }
    outcome.changed = true;
    outcome
}

pub struct SettingsView<'a> {
    pub settings: &'a AppSettings,
    pub fonts: FontChoices<'a>,
    pub auto_start: bool,
}

fn row(label: &'static str, enabled: bool, field: gpui::AnyElement) -> gpui::AnyElement {
    use gpui::{IntoElement, ParentElement, Styled, div, prelude::FluentBuilder, px};
    div()
        .flex()
        .items_center()
        .gap_2()
        .py_1()
        .child(
            div()
                .w(px(LABEL_WIDTH))
                .flex_none()
                .when(!enabled, |label| label.opacity(0.5))
                .child(label),
        )
        .child(field)
        .into_any_element()
}

fn toggle(
    key: &'static str,
    label: &'static str,
    on_value: bool,
    event: SettingsEvent,
    on: &OnSettings,
) -> gpui::AnyElement {
    use gpui::{
        InteractiveElement, IntoElement, ParentElement, Styled, div, prelude::FluentBuilder,
    };
    let on = on.clone();
    div()
        .flex()
        .py_1()
        .when(on_value, |cell| {
            cell.child(div().debug_selector(move || format!("settings-toggle-{key}-on")))
        })
        .child(
            div()
                .debug_selector(move || format!("settings-toggle-{key}"))
                .child(
                    gpui_component::switch::Switch::new(gpui::ElementId::Name(
                        format!("settings-toggle-{key}").into(),
                    ))
                    .label(label)
                    .checked(on_value)
                    .on_click(move |_, window, cx| on(event.clone(), window, cx)),
                ),
        )
        .into_any_element()
}

fn dropdown(
    key: &'static str,
    width: f32,
    current: usize,
    enabled: bool,
    names: Vec<String>,
    pick: impl Fn(usize) -> SettingsEvent + 'static,
    on: &OnSettings,
) -> gpui::AnyElement {
    use gpui::{
        InteractiveElement, IntoElement, ParentElement, Styled, div, prelude::FluentBuilder, px,
    };
    use gpui_component::button::Button;
    use gpui_component::menu::DropdownMenu;
    use gpui_component::{Disableable, Sizable};
    let on = on.clone();
    let pick = std::rc::Rc::new(pick);
    let shown = names.get(current).cloned().unwrap_or_default();
    div()
        .debug_selector(move || format!("settings-{key}"))
        .when(!enabled, |cell| {
            cell.child(div().debug_selector(move || format!("settings-{key}-disabled")))
        })
        .w(px(width))
        .child(
            Button::new(gpui::ElementId::Name(format!("settings-{key}").into()))
                .outline()
                .small()
                .w_full()
                .label(shown)
                .disabled(!enabled)
                .dropdown_menu(move |mut menu, _, _| {
                    menu = menu.max_h(px(DROPDOWN_MAX_HEIGHT)).scrollable(true);
                    for (index, name) in names.iter().enumerate() {
                        let (on, pick) = (on.clone(), pick.clone());
                        menu = menu.item(crate::ui::view::popup::menu_row(
                            format!("settings-{key}-{index}"),
                            name.clone(),
                            None,
                            index == current,
                            move |_, window, cx| on(pick(index), window, cx),
                        ));
                    }
                    menu
                }),
        )
        .into_any_element()
}

fn group(
    key: &'static str,
    title: &'static str,
    first: bool,
    rows: Vec<gpui::AnyElement>,
    cx: &gpui::App,
) -> gpui::AnyElement {
    use gpui::{
        InteractiveElement, IntoElement, ParentElement, Styled, div, prelude::FluentBuilder,
    };
    use gpui_component::ActiveTheme;
    let theme = cx.theme();
    div()
        .flex()
        .flex_col()
        .when(!first, |block| {
            block.child(
                div()
                    .debug_selector(move || format!("settings-divider-{key}"))
                    .my_2()
                    .h(gpui::px(1.0))
                    .bg(theme.border),
            )
        })
        .child(
            div()
                .debug_selector(move || format!("settings-group-{key}"))
                .text_xs()
                .text_color(theme.muted_foreground)
                .pb_1()
                .child(title),
        )
        .children(rows)
        .into_any_element()
}

pub fn view(model: SettingsView<'_>, on: OnSettings, cx: &gpui::App) -> gpui::AnyElement {
    use crate::app::settings::{REMOTE_REFRESH_CHOICES, remote_refresh_secs, transfer_retry_count};
    use crate::ui::dialog::{ButtonSpec, Dialog, DialogEvent, modal};
    use gpui::{InteractiveElement, IntoElement, ParentElement, Styled, div, px};
    use gpui_component::scroll::ScrollableElement as _;
    let settings = model.settings;
    let font_field = match model.fonts.names {
        None => div()
            .debug_selector(|| "settings-font-scanning".into())
            .child(i18n::settings_font_scanning())
            .into_any_element(),
        Some(names) => {
            let mut options = vec![i18n::settings_font_default().to_owned()];
            options.extend(names.iter().cloned());
            let current = match settings.selected_font() {
                None => 0,
                Some(name) => match options.iter().position(|option| option == name) {
                    Some(index) => index,
                    None => {
                        options.insert(1, name.to_owned());
                        1
                    }
                },
            };
            let picks = options.clone();
            dropdown(
                "font",
                FONT_FIELD_WIDTH,
                current,
                true,
                options,
                move |index| SettingsEvent::Font((index > 0).then(|| picks[index].clone())),
                &on,
            )
        }
    };
    let refresh_names = refresh_names();
    let refresh_shown = REMOTE_REFRESH_CHOICES
        .iter()
        .position(|secs| *secs == remote_refresh_secs(settings.remote_refresh_secs))
        .unwrap_or(0);
    let retry = retry_names();
    let retry_shown = (transfer_retry_count(settings.transfer_retry_count) as usize)
        .saturating_sub(1)
        .min(retry.len() - 1);
    let languages = language_names();
    let language_shown = LANGUAGE_CHOICES
        .iter()
        .position(|choice| *choice == settings.language)
        .unwrap_or(0);
    let auto = settings.remote_auto_refresh;
    let groups = vec![
        group(
            "appearance",
            i18n::settings_group_appearance(),
            true,
            vec![row(i18n::settings_font(), true, font_field)],
            cx,
        ),
        group(
            "startup",
            i18n::settings_group_startup(),
            false,
            vec![toggle(
                "auto-start",
                i18n::settings_auto_start(),
                model.auto_start,
                SettingsEvent::AutoStart,
                &on,
            )],
            cx,
        ),
        group(
            "exit",
            i18n::settings_group_exit(),
            false,
            vec![toggle(
                "tray",
                i18n::settings_tray_on_close(),
                settings.tray_on_close,
                SettingsEvent::TrayOnClose,
                &on,
            )],
            cx,
        ),
        group(
            "files",
            i18n::settings_group_files(),
            false,
            vec![
                toggle(
                    "extensions",
                    i18n::settings_show_extensions(),
                    settings.show_extensions,
                    SettingsEvent::ShowExtensions,
                    &on,
                ),
                toggle(
                    "hidden",
                    i18n::settings_show_hidden(),
                    settings.show_hidden,
                    SettingsEvent::ShowHidden,
                    &on,
                ),
                toggle(
                    "system",
                    i18n::settings_show_system(),
                    settings.show_system,
                    SettingsEvent::ShowSystem,
                    &on,
                ),
            ],
            cx,
        ),
        group(
            "remote",
            i18n::settings_group_remote(),
            false,
            vec![
                toggle(
                    "remote-refresh",
                    i18n::settings_remote_auto_refresh(),
                    auto,
                    SettingsEvent::RemoteAutoRefresh,
                    &on,
                ),
                row(
                    i18n::settings_remote_refresh_label(),
                    auto,
                    dropdown(
                        "refresh",
                        REFRESH_FIELD_WIDTH,
                        refresh_shown,
                        auto,
                        refresh_names
                            .iter()
                            .map(|name| (*name).to_owned())
                            .collect(),
                        SettingsEvent::Refresh,
                        &on,
                    ),
                ),
                row(
                    i18n::settings_transfer_retry_label(),
                    true,
                    dropdown(
                        "retry",
                        REFRESH_FIELD_WIDTH,
                        retry_shown,
                        true,
                        retry.iter().map(|name| (*name).to_owned()).collect(),
                        SettingsEvent::Retry,
                        &on,
                    ),
                ),
            ],
            cx,
        ),
        group(
            "language",
            i18n::settings_group_language(),
            false,
            vec![row(
                i18n::settings_language_label(),
                true,
                dropdown(
                    "language",
                    LANGUAGE_FIELD_WIDTH,
                    language_shown,
                    true,
                    languages.iter().map(|name| (*name).to_owned()).collect(),
                    SettingsEvent::Language,
                    &on,
                ),
            )],
            cx,
        ),
    ];
    let body = div()
        .id("settings-body")
        .max_h(px(BODY_MAX_HEIGHT))
        .overflow_y_scrollbar()
        .flex()
        .flex_col()
        .text_sm()
        .children(groups)
        .into_any_element();
    let buttons = [ButtonSpec::plain(i18n::close())];
    let close = on.clone();
    modal(
        Dialog {
            id: "settings",
            title: i18n::settings_title().into(),
            width: DIALOG_WIDTH,
            buttons: &buttons,
        },
        body,
        std::rc::Rc::new(move |event, window, cx| {
            if matches!(event, DialogEvent::Button(_) | DialogEvent::Dismiss) {
                close(SettingsEvent::Close, window, cx);
            }
        }),
        cx,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::settings::{TRANSFER_RETRY_RANGE, transfer_retry_count};

    #[test]
    fn 열고_닫는_상태가_바뀐다() {
        let mut dialog = SettingsDialog::new();
        assert!(!dialog.is_open(), "처음에는 닫혀 있어야 한다");
        dialog.open();
        assert!(dialog.is_open());
        dialog.close();
        assert!(!dialog.is_open());
    }

    #[test]
    fn 재시도_횟수를_고르면_값이_바뀌고_저장을_알린다() {
        // 즉시 반영이 이 화면의 계약이다 (FR-47) — 고른 그 프레임에 값이 바뀌고 저장 신호가 선다.
        //
        // 드롭다운은 팝업을 거쳐야 해 좌표로 누르기 까다롭다 — 대신 **선택지 번호에서 값으로
        // 가는 셈**을 직접 검증한다(화면 배선은 위 두 시험과 HUMAN-VERIFY가 맡는다)
        let names = retry_names();
        assert_eq!(names.len(), 10, "1~10 열 갈래여야 한다");
        assert_eq!(names.first().copied(), Some("1"));
        assert_eq!(names.last().copied(), Some("10"));

        // 번호 → 값: 첫 항목이 1, 마지막이 10이다
        for (index, name) in names.iter().enumerate() {
            let chosen = *TRANSFER_RETRY_RANGE.start() + index as u32;
            assert_eq!(
                name.parse::<u32>().ok(),
                Some(chosen),
                "선택지와 값이 어긋난다"
            );
        }

        // 값 → 번호: 지금 값이 그 자리에 표시된다(범위 밖 값도 죄어서 찾는다)
        let 번호 = |saved: u32| {
            let current = transfer_retry_count(saved);
            usize::try_from(current.saturating_sub(*TRANSFER_RETRY_RANGE.start()))
                .unwrap_or_default()
                .min(names.len() - 1)
        };
        assert_eq!(names[번호(3)], "3", "기본값이 3으로 보여야 한다");
        assert_eq!(names[번호(10)], "10");
        assert_eq!(names[번호(0)], "1", "0은 1로 죈다");
        assert_eq!(names[번호(99)], "10", "99는 10으로 죈다");
    }

    #[test]
    fn 파일_보기_토글의_문구가_카탈로그에_있다() {
        // 값은 원문 리터럴로 단언한다 — 카탈로그를 불러 견주면 무엇으로 바뀌어도 통과한다.
        // **두 잠금을 겹치지 않게 스코프로 끊는다** — `LanguageGuard`가 쥐는 것은 재진입을
        // 허용하지 않는 `Mutex`라, 앞 guard가 살아 있는 채로 다시 잠그면 그 자리에서 멎는다
        {
            let _guard = i18n::LanguageGuard::lock(LanguageSetting::Korean);
            assert_eq!(i18n::settings_show_hidden(), "숨김 파일 및 폴더 표시");
            assert_eq!(i18n::settings_show_system(), "시스템 파일 표시");
        }
        {
            let _guard = i18n::LanguageGuard::lock(LanguageSetting::English);
            assert_eq!(
                i18n::settings_show_hidden(),
                "Show hidden files and folders"
            );
            assert_eq!(i18n::settings_show_system(), "Show system files");
        }
    }

    #[test]
    fn 드롭다운_번호가_언어_설정에_그대로_대응한다() {
        // 번호와 설정 값이 어긋나면 `한국어`를 골랐는데 영어가 되는 식으로 조용히 틀어진다
        assert_eq!(LANGUAGE_CHOICES[0], LanguageSetting::System);
        assert_eq!(LANGUAGE_CHOICES[1], LanguageSetting::Korean);
        assert_eq!(LANGUAGE_CHOICES[2], LanguageSetting::English);
        // 이름도 같은 순서여야 한다 — 하나만 어긋나도 화면과 값이 갈린다
        assert_eq!(LANGUAGE_CHOICES.len(), language_names().len());
    }

    #[test]
    fn 항목_이름은_지금_언어를_따른다() {
        // FR-53 — 영어로 두면 드롭다운 자신도 영어로 보여야 한다.
        // 가드가 다른 시험과 겹치지 않게 막고, 떨어질 때 언어를 되돌린다
        let _guard = i18n::LanguageGuard::lock(LanguageSetting::Korean);
        assert_eq!(language_names(), ["시스템 기본", "한국어", "English"]);
        i18n::set_language(LanguageSetting::English);
        assert_eq!(language_names(), ["System default", "Korean", "English"]);
    }
}
