//! 앱이 **자동 업데이트를 다루는 배선** (FR-62) — `ui::app`의 자식 모듈.
//!
//! 새 판을 확인하고, 받고, 설치 프로그램을 띄우고 앱을 닫는 흐름이 여기 있다.
//! 확인·내려받기 자체는 `crate::app::update`가 맡고 이 파일은 그것을 **화면에 잇는 층**이다 —
//! 배지에 무엇을 보일지, 전송이 도는 중에 물을지, 결과를 언제 알릴지가 이쪽 관심사다.
//!
//! **부모(`ui::app`)의 자식으로 둔 이유**: 이 배선은 `ExplorerApp`의 private 필드
//! (`update`·`update_confirm`·`update_asked_by_hand`·`queue`·`toast`)를 직접 만진다.
//! 형제 모듈로 두면 그 필드를 `pub(crate)`로 넓혀야 하지만, 자식이면 가시성을 그대로 두고
//! 나눌 수 있다(`app::remote`·`app::transfer_conflict`와 같은 판단).
use super::ExplorerApp;
use crate::ui::dialog;
use crate::ui::titlebar;

pub mod egui_view;
#[allow(unused_imports)]
pub use egui_view::*;

/// 업데이트 확인 대화 본문 폭 — 두 줄짜리 문장이 들어가 삭제 확인(360)보다 넓다
const UPDATE_DIALOG_WIDTH: f32 = 420.0;

impl ExplorerApp {
    /// 설정 메뉴의 `업데이트` — 지금 다시 확인하고 **결과를 알린다**.
    ///
    /// 앱이 뜰 때 도는 확인은 조용하지만(있으면 배지가 서고 없으면 아무 일도 없다),
    /// 손으로 누른 것은 눌렸다는 것 자체를 알려야 한다
    pub(super) fn check_update_by_hand(&mut self) {
        self.update_asked_by_hand = true;
        self.update.start_check(self.repaint.clone());
    }

    /// 아직 끝나지 않은 전송 건수 — 대기·진행을 함께 센다
    fn pending_transfer_count(&self) -> usize {
        self.queue
            .items()
            .iter()
            .filter(|item| item.state.is_pending())
            .count()
    }

    /// 타이틀바에 넘길 배지 상태 — 상태 기계를 화면 값 둘로 옮긴다
    pub(super) fn update_badge(&self) -> titlebar::UpdateBadge {
        use crate::app::update::UpdateStatus;
        let enabled = self.update.enabled();
        match self.update.status() {
            UpdateStatus::Available(_) => titlebar::UpdateBadge {
                visible: true,
                downloading: false,
                percent: None,
                update_enabled: enabled,
            },
            UpdateStatus::Downloading { received, total } => titlebar::UpdateBadge {
                visible: true,
                downloading: true,
                // 서버가 전체 크기를 알려 주지 않으면 `None`이 되고 배지는 종전 문구를 쓴다 (D1)
                percent: crate::app::update::download_percent(*received, *total),
                update_enabled: enabled,
            },
            // **다 받아 둔 채로 머무는 자리** — 설치 프로그램을 띄우지 못했을 때 여기 남는다.
            // 배지를 거두면 다시 눌러 볼 자리가 사라져, 「잠시 후 다시 시도해 주세요」라고
            // 알려 놓고 정작 그 길을 없애는 꼴이 된다(설정 메뉴로 다시 확인하면 이미 받아
            // 대조까지 마친 파일을 버리고 처음부터 받는다)
            UpdateStatus::Ready(_) => titlebar::UpdateBadge {
                visible: true,
                downloading: false,
                percent: None,
                update_enabled: enabled,
            },
            _ => titlebar::UpdateBadge {
                update_enabled: enabled,
                ..titlebar::UpdateBadge::default()
            },
        }
    }
}
