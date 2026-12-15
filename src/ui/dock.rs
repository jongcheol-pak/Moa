//! 창 아래에 붙는 도크 — 전송 큐와 서버 로그가 **같은 자리를 번갈아 쓴다** (FR-36·FR-40·D19).
//!
//! 원본 `FileExplorer-FTP.dc.html:262-271`(큐)·`:299-307`(로그). 두 화면의 셸(268px 높이·
//! 28px 탭 스트립·우측 아이콘 버튼)이 같아서 여기 한 벌만 둔다 — 각자 그리면 탭 줄이
//! 화면마다 조금씩 어긋난다.
//!
//! **본문은 여기서 그리지 않는다** — 큐 표는 `ui::queue_panel`, 로그는 `ui::log_panel`(T20)이
//! 그린다. 이 모듈은 자리(높이·탭·닫기)만 정한다.
use crate::remote::connection::TransferId;
use crate::remote::queue::{QueueFilter, TransferQueue};
use crate::remote::types::SiteId;
use std::collections::HashSet;

// ── 시각 토큰 (원본 `:262-270`) ──
/// 도크 높이 — 원본이 고정으로 정한 값
pub const DOCK_HEIGHT: f32 = 268.0;
/// 도크가 열려도 패널 그리드에 남겨 두는 최소 높이 (plan Edge Case: 창이 낮을 때)
const GRID_MIN_HEIGHT: f32 = 120.0;
/// 탭 스트립 — 호출부가 본문 자리를 계산할 때 함께 쓴다
pub const STRIP_HEIGHT: f32 = 28.0;
pub(crate) const STRIP_PAD_RIGHT: f32 = 6.0;
pub(crate) const TAB_PAD_X: f32 = 14.0;
pub(crate) const ICON_SIZE: f32 = 26.0;

/// 도크가 지금 보이는 화면 — **둘은 같은 자리를 배타로 쓴다** (D19)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockPanel {
    Queue,
    Log,
}

/// 도크의 화면 상태 — 어떤 화면을, 어떤 필터·사이트로 보고 있는가.
///
/// 앱이 들고 프레임마다 넘긴다. 큐·로그 모듈이 각자 들면 탭을 옮길 때 두 상태가 어긋난다
#[derive(Debug, Clone, PartialEq)]
pub struct DockState {
    /// `None`이면 접혀 있다 (상태 표시줄의 캐럿이 다시 편다 — T21)
    pub panel: Option<DockPanel>,
    /// 큐 화면의 성공·실패 필터 (인벤토리 #31·#32)
    pub filter: QueueFilter,
    /// 연결별 탭에서 고른 사이트 — `None`이면 `전체` (인벤토리 #35).
    ///
    /// **로그 화면도 이 값을 쓴다** — 그 사이트의 연결 로그를 보인다. 두 화면이 같은 줄을
    /// 쓰므로 고른 것도 하나다(디자인 `:272-276` — 탭 줄은 도크에 하나뿐)
    pub site: Option<SiteId>,
    /// 큐 표의 열 폭 — **탭마다 한 벌씩** 든다 (FR-11 세션 저장 · FR-36).
    ///
    /// 도크는 앱에 하나뿐이라 여기가 제자리다. 탭별로 나누는 이유는 `QueueColumns` doc 참조
    pub columns: crate::ui::queue_panel::QueueColumns,
    /// 큐 표에서 지금 고른 전송들 (FR-36).
    ///
    /// **번호로 든다** — 목록은 프레임마다 다시 걸러지므로 자리 번호로 들면 거르개가 바뀔 때
    /// 엉뚱한 행을 가리킨다. `TransferId`에 `Ord`가 없어 집합은 `HashSet`이다.
    /// **세션에 담지 않는다** — `site`와 같은 이유다(`to_session` 참조)
    pub queue_selection: HashSet<TransferId>,
    /// `Shift` 범위 선택의 기준점 — 파일 목록의 `anchor`와 같은 규칙이다
    pub queue_anchor: Option<TransferId>,
}

pub(crate) const TAB_DIVIDER_GAP: f32 = 13.0;
pub(crate) const TAB_DIVIDER_INSET: f32 = 7.0;

const FILTER_ALL: &str = "all";
const FILTER_DONE: &str = "done";
const FILTER_ERROR: &str = "error";

impl Default for DockState {
    fn default() -> DockState {
        DockState {
            panel: None,
            filter: QueueFilter::All,
            site: None,
            columns: crate::ui::queue_panel::QueueColumns::default(),
            queue_selection: HashSet::new(),
            queue_anchor: None,
        }
    }
}

impl DockState {
    /// 세션에 담을 형태로 (FR-44) — **담지 않는 것이 둘이다**.
    ///
    /// **사이트 고르기**: 연결이 없는 채로 시작하므로 되살려도 가리킬 곳이 없다.
    ///
    /// **열려 있었는가**: 앱은 언제나 도크가 닫힌 채로 시작한다(2026-08-21 사용자 요청) —
    /// 전송이 도는 중이 아닌데 재시작마다 화면 아래가 268px 먹힌 채 뜨는 것을 막는다.
    /// 트레이로 숨겼다 되부르는 것은 같은 실행이라 보고 있던 그대로다(세션을 다시 읽지 않는다).
    /// 필터·열 폭은 종전대로 담는다 — 다시 열었을 때 보던 조건이 남아야 한다
    pub fn to_session(&self) -> crate::app::settings::DockSession {
        crate::app::settings::DockSession {
            filter: match self.filter {
                QueueFilter::All => FILTER_ALL,
                QueueFilter::Done => FILTER_DONE,
                QueueFilter::Error => FILTER_ERROR,
            }
            .to_owned(),
            columns: self.columns.to_saved(QueueFilter::All),
            columns_done: self.columns.to_saved(QueueFilter::Done),
            columns_error: self.columns.to_saved(QueueFilter::Error),
            column_order: self.columns.order_saved(QueueFilter::All),
            column_order_done: self.columns.order_saved(QueueFilter::Done),
            column_order_error: self.columns.order_saved(QueueFilter::Error),
            column_hidden: self.columns.hidden_saved(QueueFilter::All),
            column_hidden_done: self.columns.hidden_saved(QueueFilter::Done),
            column_hidden_error: self.columns.hidden_saved(QueueFilter::Error),
        }
    }

    /// 저장된 것에서 되살린다 — 모르는 키는 기본값(전체)이다.
    ///
    /// **`panel`은 언제나 `None`이다** — 열려 있었는지를 담지 않으므로 되살릴 것도 없다
    /// (위 `to_session` 참조). 옛 설정 파일에 남은 `"panel"` 키는 serde가 무시한다
    pub fn from_session(saved: &crate::app::settings::DockSession) -> DockState {
        DockState {
            panel: None,
            filter: match saved.filter.as_str() {
                FILTER_DONE => QueueFilter::Done,
                FILTER_ERROR => QueueFilter::Error,
                _ => QueueFilter::All,
            },
            site: None,
            columns: {
                // 폭을 먼저 세우고 차례·숨김을 얹는다 — 셋이 서로를 건드리지 않으므로
                // 순서 자체에 뜻은 없으나, 폭이 정본이라 그것을 먼저 둔다
                let mut columns = crate::ui::queue_panel::QueueColumns::from_saved(
                    &saved.columns,
                    &saved.columns_done,
                    &saved.columns_error,
                );
                for (filter, order, hidden) in [
                    (QueueFilter::All, &saved.column_order, &saved.column_hidden),
                    (
                        QueueFilter::Done,
                        &saved.column_order_done,
                        &saved.column_hidden_done,
                    ),
                    (
                        QueueFilter::Error,
                        &saved.column_order_error,
                        &saved.column_hidden_error,
                    ),
                ] {
                    columns.apply_saved_order(filter, order);
                    columns.apply_saved_hidden(filter, hidden);
                }
                columns
            },
            // 고른 행은 담지 않는다 — 큐 항목 자체가 완료·취소분을 버리고 되살아나므로
            // 번호를 되살려 봐야 가리킬 곳이 없다 (`site`와 같은 이유)
            queue_selection: HashSet::new(),
            queue_anchor: None,
        }
    }

    pub fn is_open(&self) -> bool {
        self.panel.is_some()
    }

    /// 상태 표시줄의 캐럿이 누르는 토글 — 같은 화면을 다시 누르면 접힌다 (README §8)
    pub fn toggle(&mut self, panel: DockPanel) {
        self.panel = if self.panel == Some(panel) {
            None
        } else {
            Some(panel)
        };
    }
}

/// 탭 스트립에서 사용자가 고른 것
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockAction {
    /// `⏸` — 전송을 멈추거나 다시 시작한다
    TogglePause,
    /// `✕` — 끝난 항목을 치운다
    ClearDone,
    /// `⧉` — 로그를 복사한다 (T20이 처리한다)
    CopyLog,
}

/// 도크가 실제로 차지한 높이 — 창이 낮으면 줄어든다 (plan Edge Case).
///
/// 패널 그리드에 최소 높이를 남기는 이유: 도크가 화면을 통째로 먹으면 파일을 고를 수 없어
/// 전송을 새로 걸 수도 없다
pub fn dock_height(available: f32) -> f32 {
    let room = available - GRID_MIN_HEIGHT;
    DOCK_HEIGHT.min(room.max(0.0))
}

/// 큐·로그가 함께 보는 값 — 탭 라벨의 건수와 연결별 탭이 여기서 나온다
pub struct DockView<'a> {
    pub queue: &'a TransferQueue,
    /// **연결이 실패한 상태로 남아 있는** 사이트들 — 연결별 탭의 점이 빨강이 되는 조건이다.
    ///
    /// "연결이 있는가"가 아니라 "실패했는가"를 받는 이유: 원본은 `phase === "error"`일 때만
    /// 빨강이고 그 밖(연결 중·연결됨·연결 없음)은 초록이다(`:728`). 연결 객체의 유무로
    /// 가르면 **실패한 사이트가 초록**으로, 정상 종료한 사이트가 빨강으로 뒤집힌다
    pub failed: &'a [SiteId],
    /// 지금 **연결이 열려 있는** 사이트들 — 큐가 비어 있어도 연결별 탭에 서야 한다.
    ///
    /// 원본은 큐에 든 항목에서 이름을 모으지만(`:722`), 그러면 **연결만 하고 아직 아무것도
    /// 옮기지 않은 서버가 탭에 없다** — 사용자가 서버를 고를 수 없다(2026-08-05 보고)
    pub connected: &'a [SiteId],
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 열_배치가_세션을_왕복한다() {
        // G3 — 탭마다 따로 왕복해야 한다. 한 벌만 담으면 탭을 옮길 때 배치가 흔들린다
        use crate::ui::queue_panel::QueueColumnKind;
        let mut state = DockState::default();
        state
            .columns
            .toggle(QueueFilter::All, QueueColumnKind::Server);
        state.columns.reorder(QueueFilter::All, 0, 2);
        state
            .columns
            .toggle(QueueFilter::Done, QueueColumnKind::Size);

        let back = DockState::from_session(&state.to_session());
        for filter in [QueueFilter::All, QueueFilter::Done, QueueFilter::Error] {
            assert_eq!(
                back.columns.visible(filter),
                state.columns.visible(filter),
                "{filter:?} 탭의 배치가 왕복하지 않는다"
            );
            assert_eq!(
                back.columns.to_saved(filter),
                state.columns.to_saved(filter),
                "{filter:?} 탭의 폭이 왕복하지 않는다"
            );
        }
    }

    #[test]
    fn 열_배치가_없는_옛_세션은_기본_배치로_선다() {
        // G4의 짝 — 키가 비어 있어도 그 탭의 기본 차례가 서고 숨긴 열은 없다
        let 기본 = DockState::default();
        let mut 옛것 = 기본.to_session();
        옛것.column_order = Vec::new();
        옛것.column_order_done = Vec::new();
        옛것.column_order_error = Vec::new();
        옛것.column_hidden = Vec::new();
        옛것.column_hidden_done = Vec::new();
        옛것.column_hidden_error = Vec::new();

        let back = DockState::from_session(&옛것);
        for filter in [QueueFilter::All, QueueFilter::Done, QueueFilter::Error] {
            assert_eq!(
                back.columns.visible(filter),
                기본.columns.visible(filter),
                "{filter:?} 탭이 기본 배치로 서지 않았다"
            );
        }
    }

    #[test]
    fn 도크_치수는_원본과_같다() {
        // Acceptance ① — 268px·탭 스트립 28px
        assert_eq!(DOCK_HEIGHT, 268.0);
        assert_eq!(STRIP_HEIGHT, 28.0);
        assert_eq!(ICON_SIZE, 26.0);
        assert_eq!(TAB_PAD_X, 14.0);
    }

    #[test]
    fn 탭_문구는_인벤토리_원문_그대로다() {
        let _guard =
            crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
        assert_eq!(crate::i18n::dock_queue(), "전송 큐");
        assert_eq!(crate::i18n::dock_log(), "서버 로그");
        assert_eq!(crate::i18n::dock_success(), "성공");
        assert_eq!(crate::i18n::dock_failed(), "실패");
    }

    #[test]
    fn 창이_낮으면_도크가_줄어든다() {
        // plan Edge Case — 도크가 화면을 통째로 먹으면 파일을 고를 수 없다
        assert_eq!(dock_height(1000.0), DOCK_HEIGHT);
        assert_eq!(dock_height(300.0), 180.0, "그리드 몫 120px를 남긴다");
        assert_eq!(
            dock_height(100.0),
            0.0,
            "남길 자리가 없으면 도크가 사라진다"
        );
    }

    #[test]
    fn 같은_화면을_다시_누르면_접힌다() {
        // README §8 — 상태 표시줄 캐럿의 토글
        let mut state = DockState::default();
        assert!(!state.is_open());
        state.toggle(DockPanel::Queue);
        assert_eq!(state.panel, Some(DockPanel::Queue));
        state.toggle(DockPanel::Log);
        assert_eq!(state.panel, Some(DockPanel::Log), "다른 화면이면 갈아탄다");
        state.toggle(DockPanel::Log);
        assert!(!state.is_open());
    }
}
