//! 서버 로그 화면 (FR-40) — 원본 `FileExplorer-FTP.dc.html:308-313`.
//!
//! 도크 셸(`ui::dock`)을 큐 화면과 나눠 쓰고, 여기서는 본문만 그린다.
//! 한 줄은 **시각(62px) · 종류(44px) · 본문**이며 고정폭 글꼴 12px/17px이다 — 서버가 준
//! 응답 코드와 경로가 자리를 맞춰 읽히도록.
//!
//! **버퍼를 고치지 않는다** — 읽어서 그리고, `⧉`(복사)는 값으로 돌려준다.
//! 비밀번호 가리기는 이미 버퍼에 들어가기 전에 끝나 있다(D14·T5) — 여기서 다시 하지 않는다.

use crate::remote::log::LogKind;

// ── 시각 토큰 (원본 `:308-313`) ──
/// 본문 안쪽 여백
pub(crate) const PAD_X: f32 = 10.0;
pub(crate) const PAD_Y: f32 = 6.0;
/// 줄 사이 간격
pub(crate) const LINE_GAP: f32 = 2.0;
/// 글꼴 — 고정폭 12px, 줄 높이 17px
pub(crate) const FONT_PX: f32 = 12.0;
pub(crate) const LINE_HEIGHT: f32 = 17.0;
/// 시각 열·종류 열 폭
pub(crate) const TIME_WIDTH: f32 = 62.0;
pub(crate) const KIND_WIDTH: f32 = 44.0;
/// 열 사이 간격 (`:310` `gap:10px`)
pub(crate) const COLUMN_GAP: f32 = 10.0;

#[cfg(test)]
const FONT_STACK: [&str; 2] = ["Consolas", "D2Coding"];

/// 본문 위쪽 여백 — 호출부가 자리를 잡을 때 쓴다 (`:308` `padding:6px 10px`)
pub const BODY_PAD_Y: f32 = PAD_Y;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogTone {
    Plain,
    Command,
    Muted,
    Error,
    Body,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineTones {
    pub time: LogTone,
    pub kind: LogTone,
    pub body: LogTone,
    pub error_fill: bool,
}

pub fn line_tones(kind: LogKind) -> LineTones {
    LineTones {
        time: LogTone::Muted,
        kind: match kind {
            LogKind::Status => LogTone::Plain,
            LogKind::Command => LogTone::Command,
            LogKind::Response => LogTone::Muted,
            LogKind::Error => LogTone::Error,
        },
        body: LogTone::Body,
        error_fill: kind == LogKind::Error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remote::log::LogBuffer;

    #[test]
    fn 종류별_색이_인벤토리와_같다() {
        assert_eq!(line_tones(LogKind::Status).kind, LogTone::Plain);
        assert_eq!(line_tones(LogKind::Command).kind, LogTone::Command);
        assert_eq!(line_tones(LogKind::Response).kind, LogTone::Muted);
        assert_eq!(line_tones(LogKind::Error).kind, LogTone::Error);
        for kind in [LogKind::Status, LogKind::Command, LogKind::Response] {
            assert!(!line_tones(kind).error_fill, "{kind:?} 줄에 배경이 깔렸다");
        }
        assert!(
            line_tones(LogKind::Error).error_fill,
            "오류 줄만 배경이 깔린다"
        );
    }

    #[test]
    fn 종류_표기는_디자인_원문_그대로다() {
        let _guard =
            crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
        assert_eq!(LogKind::Status.label(), "상태:");
        assert_eq!(LogKind::Command.label(), "명령:");
        assert_eq!(LogKind::Response.label(), "응답:");
        assert_eq!(LogKind::Error.label(), "오류:");
    }

    #[test]
    fn 본문_색은_종류와_무관하게_하나다() {
        let kinds = [
            LogKind::Status,
            LogKind::Command,
            LogKind::Response,
            LogKind::Error,
        ];
        for kind in kinds {
            assert_eq!(
                line_tones(kind).body,
                LogTone::Body,
                "{kind:?} 본문 색이 갈렸다"
            );
            assert_eq!(line_tones(kind).time, LogTone::Muted);
        }
        assert_ne!(
            line_tones(LogKind::Error).kind,
            line_tones(LogKind::Status).kind,
            "종류 열은 종류별로 갈린다"
        );
    }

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
}
