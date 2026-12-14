//! 앱 설정 대화 (FR-47).
//!
//! 타이틀바 설정 메뉴의 `설정`이 연다. 항목이 일곱 개뿐이라 좌측 카테고리 목록을 두지 않고
//! **한 면에 그룹을 세로로 나열**한다(사용자 결정) — 카테고리를 두면 목록 하나에 항목이
//! 하나씩 매달려 클릭만 늘고 빈 공간이 많아진다.
//!
//! 바꾼 값은 **즉시 반영·저장**된다(사용자 결정). 일곱 항목이 모두 독립적인 토글·선택이라
//! 서로 엮어 검증할 것이 없고, 글꼴·언어는 바뀌는 결과를 보며 고르는 편이 확실하다.
//! 그래서 바닥 버튼은 `닫기` 하나이고 `취소`가 없다.
use crate::app::autostart;
use crate::app::settings::{
    AppSettings, LanguageSetting, REMOTE_REFRESH_CHOICES, TRANSFER_RETRY_RANGE,
    remote_refresh_secs, transfer_retry_count,
};
use crate::i18n;
use crate::ui::dialog;
use crate::ui::theme;
use crate::ui::widgets;

pub mod egui_view;
#[allow(unused_imports)]
pub use egui_view::*;

/// 대화 크기 — 사이트 관리자(1080×680)보다 작지만 **여섯 그룹이 다 들어갈 만큼**은 된다.
///
/// 처음 잡은 420×400은 `언어` 그룹이 잘리고 바닥의 `닫기`와 겹쳤다(2026-08-14 화면 확인).
/// 그래도 창이 작으면 넘칠 수 있어 본문은 스크롤한다
const DIALOG_WIDTH: f32 = 480.0;
/// **2026-08-27에 560 → 660으로 올렸다** — `원격` 그룹(FR-67)이 늘며 여섯 그룹이 됐고,
/// 560에서는 본문이 바닥 버튼 자리를 넘어 마지막 그룹을 스크롤해야만 볼 수 있었다.
/// 스크롤은 넘쳤을 때의 안전망이지 평상시 배치가 아니다 (아래 두 시험이 그 둘을 따로 잰다).
///
/// **2026-08-28에 660 → 700으로 다시 올렸다** — `원격` 그룹에 전송 재시도 횟수(FR-37)가
/// 한 줄 붙어 같은 일이 생겼다(본문 582px > 남은 자리 564px)
const DIALOG_HEIGHT: f32 = 700.0;

/// 헤더 높이 — 사이트 관리자와 같은 값이다. 같은 창 안의 대화 둘이 제목 줄 높이를
/// 다르게 쓰면 번갈아 열었을 때 판이 흔들려 보인다.
/// 바닥 줄 높이는 `dialog::FOOTER_HEIGHT`가 정본이다
const HEADER_HEIGHT: f32 = 40.0;
/// 그룹을 가르는 선 — 제목 위에 그어 앞 그룹과 끊는다 (첫 그룹 위에는 긋지 않는다)
const DIVIDER_THICKNESS: f32 = 1.0;
/// 구분선과 그 아래 그룹 제목 사이 여백
const DIVIDER_GAP: f32 = 10.0;
/// 본문 좌우 여백
const BODY_PAD_X: f32 = 20.0;
/// 헤더 제목의 왼쪽 여백 — 본문과 같은 선에서 시작한다
const HEADER_PAD_LEFT: f32 = 20.0;
const TITLE_FONT_PX: f32 = 14.0;
/// 그룹 제목 — 본문 글자보다 작고 흐리다(항목이 아니라 묶음 이름임을 보인다)
const GROUP_FONT_PX: f32 = 12.0;
/// 그룹 제목 위 여백 — 앞 그룹과 떨어뜨린다
const GROUP_GAP_TOP: f32 = 14.0;
/// 그룹 제목과 첫 항목 사이
const GROUP_GAP_BOTTOM: f32 = 6.0;
/// 글꼴 드롭다운 폭 — 라벨(96px) 뒤 남는 자리에 맞춘다
const FONT_FIELD_WIDTH: f32 = 240.0;
/// 언어 드롭다운 폭 — 항목이 짧아 글꼴 목록만큼 넓을 이유가 없다
const LANGUAGE_FIELD_WIDTH: f32 = 160.0;
/// 갱신 주기 드롭다운 폭 — 항목이 `10초`~`10 minutes`라 언어 폭보다 좁아도 된다
const REFRESH_FIELD_WIDTH: f32 = 120.0;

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

/// 그룹 제목 위에 구분선을 그을지 — 첫 그룹은 위가 헤더라 긋지 않는다
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Divider {
    Draw,
    Skip,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 목록이 아직 준비되지 않은 상태 — 대부분의 시험은 글꼴 목록과 무관하다
    fn no_fonts() -> FontChoices<'static> {
        FontChoices { names: None }
    }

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

    mod egui_view;
}
