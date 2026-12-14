//! 서버 로그 화면 (FR-40) — 원본 `FileExplorer-FTP.dc.html:308-313`.
//!
//! 도크 셸(`ui::dock`)을 큐 화면과 나눠 쓰고, 여기서는 본문만 그린다.
//! 한 줄은 **시각(62px) · 종류(44px) · 본문**이며 고정폭 글꼴 12px/17px이다 — 서버가 준
//! 응답 코드와 경로가 자리를 맞춰 읽히도록.
//!
//! **버퍼를 고치지 않는다** — 읽어서 그리고, `⧉`(복사)는 값으로 돌려준다.
//! 비밀번호 가리기는 이미 버퍼에 들어가기 전에 끝나 있다(D14·T5) — 여기서 다시 하지 않는다.
//!
//! **선택은 egui의 라벨 선택을 그대로 쓴다** — 우리 선택 모델을 따로 만들지 않는다.
//! 다만 egui는 오른쪽 버튼 누름에도 선택 범위를 접어 버려(`text_cursor_state`의
//! `pointer_interaction`이 버튼을 가리지 않는다), 우클릭 메뉴를 띄우면 그 순간 고른 글자가
//! 사라진다. 그래서 그 프레임에만 **라벨이 포인터를 못 보게 가린다**(`suppress_pointer`·
//! `doctor`). 복사도 우리가 문자열을 만들지 않고 egui에게 시킨다(`Event::Copy`) —
//! 선택 범위가 그쪽 안에만 있어 밖에서 읽을 길이 없다.
use crate::remote::log::{LogBuffer, LogKind};
use crate::ui::theme;

pub mod egui_view;
#[allow(unused_imports)]
pub use egui_view::*;

// ── 시각 토큰 (원본 `:308-313`) ──
/// 본문 안쪽 여백
const PAD_X: f32 = 10.0;
const PAD_Y: f32 = 6.0;
/// 줄 사이 간격
const LINE_GAP: f32 = 2.0;
/// 글꼴 — 고정폭 12px, 줄 높이 17px
const FONT_PX: f32 = 12.0;
const LINE_HEIGHT: f32 = 17.0;
/// 시각 열·종류 열 폭
const TIME_WIDTH: f32 = 62.0;
const KIND_WIDTH: f32 = 44.0;
/// 열 사이 간격 (`:310` `gap:10px`)
const COLUMN_GAP: f32 = 10.0;

/// 고정폭 글꼴 이름 — 없는 시스템에서는 egui 기본 글꼴로 떨어진다 (plan Edge Case).
///
/// egui는 이름으로 글꼴을 고르지 않고 **미리 등록된 가족**(`FontFamily::Monospace`)에서
/// 고르므로, 원본이 적은 `Consolas`·`D2Coding`은 그 가족에 무엇이 실려 있든 같은 자리를
/// 가리킨다. 이름을 상수로 남겨 두는 것은 디자인 근거를 잃지 않기 위함이다
#[cfg(test)]
const FONT_STACK: [&str; 2] = ["Consolas", "D2Coding"];

/// 프레임 사이에 이어져야 하는 두 가지 — 앱이 들고 프레임마다 넘긴다.
///
/// 화면에 담지 않는 이유: 둘 다 **한두 프레임짜리 임시값**이라 세션에 담을 것이 없고,
/// 도크 상태(`DockState`)에 섞으면 저장 형식과 무관한 값이 그 구조에 들어온다
#[derive(Debug, Default, Clone, PartialEq)]
pub struct MenuState {
    /// 직전 프레임에 메뉴가 떠 있었는가 — 억제를 그동안 유지하는 데 쓴다
    menu_open: bool,
    /// 다음 프레임에 복사를 시켜야 하는가 — `복사`를 누른 프레임에는 아직 시키지 못한다
    pending_copy: bool,
}

/// 한 줄이 이번 프레임에 관측한 것
#[derive(Default)]
struct LineOutcome {
    /// 이 줄의 메뉴가 떠 있는가
    menu_open: bool,
    /// 그 메뉴에서 `복사`를 눌렀는가
    copy_picked: bool,
}

/// 본문 위쪽 여백 — 호출부가 자리를 잡을 때 쓴다 (`:308` `padding:6px 10px`)
pub const BODY_PAD_Y: f32 = PAD_Y;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 로그_치수는_원본과_같다() {
        // Acceptance ① — 시각 62px·종류 44px·12px/17px 고정폭
        assert_eq!(TIME_WIDTH, 62.0);
        assert_eq!(KIND_WIDTH, 44.0);
        assert_eq!(FONT_PX, 12.0);
        assert_eq!(LINE_HEIGHT, 17.0);
        assert_eq!(PAD_X, 10.0);
        assert_eq!(PAD_Y, 6.0);
        assert_eq!(LINE_GAP, 2.0);
        // 원본이 적은 글꼴 이름 — 근거를 잃지 않게 남긴다
        assert_eq!(FONT_STACK, ["Consolas", "D2Coding"]);
    }

    /// 이 파일의 **생산 코드만** — 시험 모듈 아래는 시험이 쓴 문자열이라 함께 세면
    /// 시험 자신이 적은 이름 때문에 건수가 부풀어 규약 검사가 뜻을 잃는다.
    ///
    /// 자르는 표식이 `#[cfg(test)]`가 아니라 `mod tests {` 인 이유가 둘이다: 파일 앞쪽에도
    /// 시험 전용 상수(`FONT_STACK`)가 같은 특성으로 서 있어 첫 번째에서 자르면 생산 코드가
    /// 통째로 빠지고, 특성과 `mod`를 개행으로 이어 찾으면 줄바꿈 방식에 따라 어긋난다
    fn 생산_코드() -> String {
        let source = include_str!("log_panel.rs");
        let model = source
            .split_once("mod tests {")
            .map(|(앞, _)| 앞)
            .unwrap_or(source);
        format!("{model}\n{}", include_str!("log_panel/egui_view.rs"))
    }

    #[test]
    fn 메뉴는_팝업_규약과_카탈로그를_거친다() {
        // Acceptance ④ — 팝업을 여는 구문과 공통 스타일 호출이 **한 곳**에 모여 있어야
        // `ui::theme`의 소스 훑기 시험(팝업 수 ≤ 스타일 호출 수)이 통과한다
        let source = 생산_코드();
        assert_eq!(
            source.matches(".context_menu(").count(),
            1,
            "팝업을 여는 자리가 여럿이면 칸마다 스타일을 다시 불러야 한다"
        );
        assert_eq!(
            source.matches("theme::menu_style(").count(),
            1,
            "팝업이 공통 항목 스타일을 거치지 않는다"
        );
        // 문구는 카탈로그를 거친다 — 셸 메뉴의 `복사`와 같은 키를 쓴다
        assert!(source.contains("crate::i18n::menu_copy()"));
    }

    #[test]
    fn 잘린_칸은_원문을_툴팁으로_보인다() {
        // Acceptance ⑦ — `Label::ui`가 기본으로 하던 일(`show_tooltip_when_elided`)을
        // 직접 그리기로 바꾸면서 잃었다. 되살린 자리를 소스로 고정한다.
        // 툴팁 자체를 렌더로 잡지 않는 이유: egui의 hover 지연·팝업 레이어에 기대 불안정하다
        let source = 생산_코드();
        assert_eq!(
            source.matches("galley.elided").count(),
            1,
            "잘렸는지 보지 않으면 툴팁이 서지 않는다"
        );
        assert_eq!(source.matches("on_hover_text(").count(), 1);
    }

    #[test]
    fn 복사본에도_비밀번호가_없다() {
        // Acceptance ③ — 로그는 클립보드로 그대로 나가므로 한 번 들어가면 회수할 수 없다.
        // 가리기는 버퍼에 쌓을 때 이미 끝나 있고(D14·T5), 복사는 그 버퍼를 그대로 옮긴다
        let mut log = LogBuffer::new();
        log.push(LogKind::Command, "PASS 진짜비밀번호");
        log.push(
            LogKind::Status,
            "sftp://deploy:진짜비밀번호@example.test:22 에 연결 중...",
        );

        let copied = log.to_text();
        assert!(
            !copied.contains("진짜비밀번호"),
            "복사본에 평문이 남았다: {copied}"
        );
        assert!(copied.contains("PASS"), "명령 자체는 남아야 한다");
    }

    mod egui_view;
}
