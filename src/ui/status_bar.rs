//! 창 맨 아래 상태 표시줄 — **언제나 보인다** (FR-41·D18).
//!
//! 원본 `FileExplorer-FTP.dc.html:320-333`. 왼쪽부터 큐 토글 · 큐 요약 · 전체 진행 막대 ·
//! 지금 옮기는 파일이 오고, 오른쪽 끝에 실패 알약이 붙는다.
//!
//! 오른쪽 끝에 있던 **연결 상태와 로그 토글은 뺐다**(사용자 결정) — 연결 상태는 사이드바의
//! 상태 점과 탭 배지가 이미 알리고, 서버 로그는 도크 안 `서버 로그` 탭으로 연다.
//!
//! **도크를 여는 문이다** — 큐·로그 화면(T19·T20)은 이 줄의 캐럿으로 도크를 연 뒤 그 안에서 고른다
//! (README §8 "the status bar carets toggle them").
//!
//! 항목을 슬롯 목록으로 일반화하지 않는다(plan 비추상화 선언) — 다섯이 고정이고 조건이 제각각이라
//! 목록으로 만들면 조건이 자료구조 속으로 숨는다.
use crate::remote::connection::TransferDirection;
use crate::remote::queue::TransferQueue;
use crate::ui::queue_panel::format_speed;

// ── 시각 토큰 (원본 `:320-332`) ──
/// 줄 높이·좌우 여백·항목 사이 간격
pub const HEIGHT: f32 = 30.0;
pub(crate) const PAD_X: f32 = 10.0;
pub(crate) const GAP: f32 = 14.0;
/// 전체 진행 막대 (`:323`)
pub(crate) const BAR_WIDTH: f32 = 240.0;
pub(crate) const BAR_HEIGHT: f32 = 6.0;
/// 실패 알약 (`:329`)
pub(crate) const PILL_HEIGHT: f32 = 20.0;
pub(crate) const PILL_PAD_X: f32 = 8.0;
/// 상태 점 지름 — 알약·연결 상태가 함께 쓴다
pub(crate) const DOT: f32 = 7.0;
/// 사용자가 상태 표시줄에서 고른 것 — 지금은 큐 토글 하나뿐이다.
///
/// 열거형으로 남겨 둔다: 이 줄이 도크를 여는 문이라 나중에 다른 화면이 붙을 자리다
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusAction {
    ToggleQueue,
}

/// 큐 요약 문구 (인벤토리 #54) — `5건 대기 · 12.4 MB/s · 00:41 남음`.
///
/// **대기가 없으면 빈 문자열**이다 — 아무 일도 없을 때 `0건 대기`를 띄우면 줄이 늘 차 있어
/// 정작 무슨 일이 생겼을 때 눈에 띄지 않는다.
/// 속도를 못 재면 남은 시간을 적지 않는다(0초로 적으면 곧 끝난다는 거짓말이 된다)
pub fn format_queue_summary(queue: &TransferQueue) -> String {
    let summary = queue.summary();
    if summary.pending == 0 {
        return String::new();
    }
    // 조각을 이어 붙이지 않고 문장을 통째로 만든다 — 영어는 `3 pending · 1분 left`처럼
    // 조각 순서가 달라 여기서 붙이면 어순이 깨진다 (D2)
    let speed = (summary.speed > 0).then(|| format_speed(summary.speed));
    let eta = summary.eta_secs.map(format_duration);
    crate::i18n::dynamic::queue_summary(
        summary.pending,
        speed.as_deref(),
        eta.as_deref(),
        crate::remote::queue::UNKNOWN,
    )
}

/// 남은 시간 — 한 시간을 넘으면 `HH:MM:SS`, 아니면 `MM:SS` (plan Edge Case)
pub fn format_duration(secs: u64) -> String {
    let (hours, minutes, seconds) = (secs / 3600, (secs % 3600) / 60, secs % 60);
    if hours > 0 {
        format!("{hours:02}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

pub fn format_current(queue: &TransferQueue) -> Option<(TransferDirection, String)> {
    let item = queue.items().iter().find(|item| item.state.is_active())?;
    let name = item
        .local
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| item.remote.as_str().to_owned());
    let text = match item.progress() {
        Some(ratio) => format!("{name} — {}%", (ratio * 100.0).round() as u32),
        None => match &item.state {
            crate::remote::queue::TransferState::Active { sent, .. } => {
                format!("{name} — {}", crate::ui::queue_panel::format_size(*sent))
            }
            _ => name,
        },
    };
    Some((item.direction, text))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusTone {
    Plain,
    Muted,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusMessage {
    pub text: String,
    pub tone: StatusTone,
    pub direction: Option<TransferDirection>,
}

pub fn status_message(view: &StatusView<'_>) -> StatusMessage {
    if let Some(notice) = view.notice {
        return StatusMessage {
            text: notice.to_owned(),
            tone: StatusTone::Error,
            direction: None,
        };
    }
    if view.expanding > 0 {
        return StatusMessage {
            text: crate::i18n::status_expanding().to_owned(),
            tone: StatusTone::Muted,
            direction: None,
        };
    }
    let current = format_current(view.queue);
    StatusMessage {
        direction: current.as_ref().map(|(direction, _)| *direction),
        text: current.map(|(_, text)| text).unwrap_or_default(),
        tone: StatusTone::Plain,
    }
}

/// 상태 표시줄이 그릴 값 — 화면은 여기 담긴 것만 안다
pub struct StatusView<'a> {
    pub queue: &'a TransferQueue,
    /// 지금 펼치고 있는 폴더 수 (T22 Edge Case) — 0이면 표시하지 않는다.
    ///
    /// 큰 폴더를 끌어다 놓으면 큐가 채워질 때까지 화면에 아무 변화가 없어, 사용자가
    /// 아무 일도 안 일어난 줄 알고 다시 끈다 (F-7 리뷰 M1)
    pub expanding: usize,
    /// 방금 실패한 파일 작업의 사유 (FR-39·D22) — 있으면 "지금 옮기는 파일" 자리를 대신 쓴다.
    ///
    /// 실패는 잠깐이고 전송은 계속되므로 자리를 새로 만들지 않는다 — 이 줄에서 가장 급한
    /// 소식 하나만 보이면 된다
    pub notice: Option<&'a str>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remote::connection::TransferDirection;
    use crate::remote::queue::TransferState;
    use crate::remote::types::{RemotePath, SiteId};
    use std::path::PathBuf;

    #[test]
    fn 상태_표시줄_치수는_원본과_같다() {
        // Acceptance ① — 30px·gap 14px·막대 240×6px
        assert_eq!(HEIGHT, 30.0);
        assert_eq!(GAP, 14.0);
        assert_eq!(PAD_X, 10.0);
        assert_eq!(BAR_WIDTH, 240.0);
        assert_eq!(BAR_HEIGHT, 6.0);
        assert_eq!(PILL_HEIGHT, 20.0);
        assert_eq!(PILL_PAD_X, 8.0);
        assert_eq!(DOT, 7.0);
    }

    fn queue_with(states: &[TransferState]) -> TransferQueue {
        let mut queue = TransferQueue::new();
        for (index, state) in states.iter().enumerate() {
            let id = queue.enqueue(
                SiteId(1),
                TransferDirection::Upload,
                PathBuf::from(format!(r"C:\work\app.bundle{index}.js")),
                RemotePath::new("/var/www/app.js"),
                1000,
            );
            queue.update(id, state.clone());
        }
        queue
    }

    #[test]
    fn 요약은_대기가_있을_때만_나온다() {
        // Acceptance ④ — 아무 일도 없을 때 `0건 대기`를 띄우면 줄이 늘 차 있다
        assert_eq!(format_queue_summary(&TransferQueue::new()), "");
        assert_eq!(
            format_queue_summary(&queue_with(&[TransferState::Done])),
            ""
        );

        // 남은 바이트 = 진행 600 + 대기 1000 = 1600, 초당 200 → 8초
        let queue = queue_with(&[
            TransferState::Active {
                sent: 400,
                speed: 200,
            },
            TransferState::Wait,
        ]);
        assert_eq!(
            format_queue_summary(&queue),
            "2건 대기 · 200 B/s · 00:08 남음"
        );

        // 속도가 아주 빠르면 남은 시간이 0초로 떨어진다 — 그대로 적는다(곧 끝난다는 뜻이다)
        let fast = queue_with(&[TransferState::Active {
            sent: 400,
            speed: 13_002_342,
        }]);
        assert_eq!(
            format_queue_summary(&fast),
            "1건 대기 · 12.4 MB/s · 00:00 남음"
        );
    }

    #[test]
    fn 속도를_못_재면_남은_시간을_적지_않는다() {
        // Acceptance ④ 뒷문장
        let queue = queue_with(&[TransferState::Wait]);
        assert_eq!(format_queue_summary(&queue), "1건 대기 · —");
    }

    #[test]
    fn 남은_시간은_한_시간을_넘으면_시까지_적는다() {
        // plan Edge Case
        assert_eq!(format_duration(41), "00:41");
        assert_eq!(format_duration(605), "10:05");
        assert_eq!(format_duration(3661), "01:01:01");
    }

    #[test]
    fn 지금_옮기는_파일은_하나만_보인다() {
        assert_eq!(format_current(&TransferQueue::new()), None);
        let queue = queue_with(&[
            TransferState::Active {
                sent: 620,
                speed: 100,
            },
            TransferState::Active {
                sent: 100,
                speed: 100,
            },
        ]);
        assert_eq!(
            format_current(&queue),
            Some((TransferDirection::Upload, "app.bundle0.js — 62%".to_owned()))
        );
    }

    #[test]
    fn 실패_사유가_있으면_진행_문구_대신_그것이_보인다() {
        let queue = queue_with(&[TransferState::Active { sent: 50, speed: 0 }]);
        let plain = StatusView {
            queue: &queue,
            expanding: 0,
            notice: None,
        };
        let message = status_message(&plain);
        assert_eq!(message.tone, StatusTone::Plain);
        assert_eq!(message.direction, Some(TransferDirection::Upload));
        assert!(
            message.text.contains("app.bundle0.js"),
            "진행 문구: {}",
            message.text
        );

        let notice =
            "권한 바꾸기 실패 — 서버가 'SITE CHMOD'을(를) 지원하지 않습니다 — 500 Unknown command";
        let failed = StatusView {
            queue: &queue,
            expanding: 0,
            notice: Some(notice),
        };
        let message = status_message(&failed);
        assert_eq!(
            message.text, notice,
            "전송이 도는 중에도 실패 사유가 먼저다"
        );
        assert_eq!(
            message.tone,
            StatusTone::Error,
            "실패인지 색으로도 구분돼야 한다"
        );
        assert_eq!(message.direction, None);
    }

    #[test]
    fn 펼치는_중에는_그_사실을_먼저_알린다() {
        let _guard =
            crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
        let queue = TransferQueue::new();
        let view = StatusView {
            queue: &queue,
            expanding: 3,
            notice: None,
        };
        let message = status_message(&view);
        assert_eq!(message.text, "펼치는 중…", "건수는 묶음 수라 적지 않는다");
        assert_eq!(message.tone, StatusTone::Muted);
        let done = StatusView {
            expanding: 0,
            ..view
        };
        assert_eq!(status_message(&done).text, "");
        let failed = StatusView {
            queue: &queue,
            expanding: 3,
            notice: Some("삭제 실패 — 550"),
        };
        assert_eq!(status_message(&failed).text, "삭제 실패 — 550");
    }
}
