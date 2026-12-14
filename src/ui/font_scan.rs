//! 고를 수 있는 글꼴 목록을 워커 스레드에서 만든다 (FR-48).
//!
//! **UI 스레드에서 만들 수 없다** — 설치된 한글 글꼴을 전수로 읽는 데 1.5초쯤 걸리고
//! (2026-08-13 실측: 이름 열거 1ms + 93개 읽기 1,525ms), 그 위에 아래의 등록 검증이 더 붙는다.
//! 설정 대화를 여는 순간 그만큼 창이 멈추면 안 되므로 `ui::panel`의 `DirLoad`와 같은
//! 방식(워커 + 1회용 채널 + 다시 그리기 요청)으로 감싼다 (AGENTS: UI 스레드 블로킹 I/O 금지).
//!
//! **읽히는 것과 쓸 수 있는 것은 다르다** — `D2Coding`은 바이트가 정상으로 돌아오는데
//! egui에 등록하면 한글 폭이 0이 된다(글자가 통째로 사라진다). 그래서 목록을 만들 때
//! 각 글꼴을 실제로 등록해 보고 **한글이 그려지는 것만** 남긴다. 목록에 있는데 고르면
//! 깨지는 항목이 있으면 사용자에게는 그저 고장이다
use crate::app::fonts;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

pub mod egui_view;
#[allow(unused_imports)]
pub use egui_view::*;

/// 등록 검증에 쓰는 글자 — 한글이 실제로 그려지는지만 보면 되므로 짧을수록 좋다
const PROBE_TEXT: &str = "한글";
const PROBE_FONT_PX: f32 = 14.0;
/// 검증용으로 잠깐 등록할 때 쓰는 이름 (화면 글꼴 이름과 겹치지 않으면 된다)
const PROBE_SLOT: &str = "글꼴 검증";

/// 글꼴 목록 상태 — 아직 없음 / 만드는 중 / 준비됨.
///
/// 한 번 만든 목록은 다시 만들지 않는다. 앱이 도는 동안 설치 글꼴이 바뀌는 일은 드물고,
/// 그때마다 1.5초를 다시 쓰면 대화를 여닫을 때마다 목록이 사라졌다 나타난다
#[derive(Default)]
pub struct FontScan {
    pending: Option<Receiver<Vec<String>>>,
    ready: Option<Vec<String>>,
}

impl FontScan {
    pub fn new() -> FontScan {
        FontScan::default()
    }

    /// 워커가 끝냈으면 결과를 거둔다 — 매 프레임 불러도 된다
    pub fn poll(&mut self) {
        let Some(rx) = self.pending.as_ref() else {
            return;
        };
        match rx.try_recv() {
            Ok(names) => {
                self.pending = None;
                self.ready = Some(names);
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                // 워커가 결과 없이 사라졌다 — 다시 시도할 수 있게 비워 둔다
                self.pending = None;
            }
        }
    }

    /// 준비된 목록. 아직이면 `None`(대화는 그동안 안내 문구를 보인다)
    pub fn names(&self) -> Option<&[String]> {
        self.ready.as_deref()
    }

    /// 아직 읽는 중인가 — **시험 전용**이다. 화면은 `names()`가 `None`인 것으로 충분하다
    #[cfg(test)]
    pub fn is_scanning(&self) -> bool {
        self.pending.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 처음에는_목록도_작업도_없다() {
        let scan = FontScan::new();
        assert!(scan.names().is_none());
        assert!(!scan.is_scanning());
    }

    mod egui_view;
}
