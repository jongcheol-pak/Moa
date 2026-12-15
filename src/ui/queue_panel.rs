//! 전송 큐 표 (FR-36) — 원본 `FileExplorer-FTP.dc.html:272-294`.
//!
//! 연결별 탭 한 줄 · 머리글 한 줄 · 항목 행들로 이뤄진다.
//!
//! **열 구성은 탭마다 다르다** (FR-36) — `전송 큐`는 진행률·상태를 든 일곱 열,
//! `성공`은 그 둘 대신 `시간`을 든 여섯 열, `실패`는 거기에 `이유`가 붙은 일곱 열이다
//! (`QueueColumnKind`·`columns_for`). 폭도 탭마다 한 벌씩 기억하고(`QueueColumns`),
//! 합이 표 폭보다 좁으면 **그 탭의 마지막 열**이 차이를 흡수한다 — 흡수 열이 앞자리면
//! 그 오른쪽 경계를 끌어도 흡수분이 같은 양을 반대로 먹어 폭 조절이 성립하지 않는다
//! (2026-08-18 plan D6).
//!
//! 그래도 `ui::list_details`의 열 부품과 합치지는 않는다(plan 비추상화 선언) — 두 열거값이
//! 겹치는 것은 `크기` 하나뿐이고, 그쪽은 **사용자가 켜고 끄는** 열이지만 이쪽은 **탭이 정하는**
//! 열이라 다루는 규칙이 다르다.
//!
//! **큐를 고치지 않는다** — 읽어서 그리고, 사용자가 고른 것은 값으로 돌려준다.
use crate::panel::file_list::LocalTime;
use crate::remote::connection::TransferId;
use crate::remote::queue::{QueueFilter, TransferItem, TransferState, UNKNOWN};
use crate::remote::sites::SiteStore;
use crate::remote::types::SiteId;
use std::collections::HashSet;

// ── 시각 토큰 (원본 `:272-292`) ──
/// 연결별 탭 행 (`:272`)
pub const SITE_ROW_HEIGHT: f32 = 28.0;
pub(crate) const SITE_ROW_PAD_X: f32 = 4.0;
pub(crate) const SITE_TAB_GAP: f32 = 2.0;
pub(crate) const SITE_TAB_PAD_X: f32 = 12.0;
pub(crate) const SITE_TAB_INNER_GAP: f32 = 7.0;
pub(crate) const SITE_DOT: f32 = 6.0;
/// 활성 탭 아래 강조 띠
pub(crate) const SITE_TAB_EDGE: f32 = 2.0;
/// 머리글·항목 행 (`:279`·`:283`)
pub(crate) const HEADER_HEIGHT: f32 = 22.0;
pub(crate) const ROW_HEIGHT: f32 = 24.0;
pub(crate) const CELL_PAD_X: f32 = 6.0;
/// 빈 표 안내가 머리글 아래에서 떨어지는 거리
pub(crate) const EMPTY_HINT_TOP: f32 = 24.0;
/// 진행 막대 (`:290`)
pub(crate) const BAR_WIDTH: f32 = 110.0;
pub(crate) const BAR_HEIGHT: f32 = 6.0;
/// 열 경계 드래그 핸들 폭 — 경계 중심에서 좌우로 절반씩.
/// `list_details::HANDLE_WIDTH`는 private이라 같은 값을 여기 둔다
pub(crate) const HANDLE_WIDTH: f32 = 6.0;

/// 큐 표의 열 한 종류 (FR-36).
///
/// **자리 번호가 아니라 종류로 든다** — 탭마다 열 구성이 달라(성공은 진행률·상태 대신 `시간`,
/// 실패는 거기에 `이유`가 더 붙는다) 번호로 두면 같은 인덱스가 탭에 따라 다른 열을 가리킨다.
/// `ui::list_details`가 `ColumnKind`로 같은 판단을 이미 했고, 그렇다고 그 타입과 합치지는
/// 않는다(그쪽은 파일 목록의 열이라 뜻이 겹치는 것이 `크기` 하나뿐이다)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueColumnKind {
    Direction,
    Local,
    Remote,
    Server,
    Size,
    Progress,
    State,
    /// 시작 ~ 끝을 한 칸에 (성공·실패 탭)
    Time,
    /// 서버가 준 실패 사유 원문 (실패 탭)
    Reason,
}

impl QueueColumnKind {
    /// 머리글 문구 — 언어를 따르므로 상수가 아니라 그때그때 만든다 (인벤토리 #37~#43).
    ///
    /// **열 메뉴도 이 문구를 쓴다** — 메뉴에서 고르는 것과 표에 서는 것이 같은 이름이어야
    /// 무엇을 켜고 끄는지 알 수 있다 (`list_details::ColumnKind::label`과 같은 규칙)
    pub fn header(self) -> &'static str {
        match self {
            QueueColumnKind::Direction => crate::i18n::queue_column_direction(),
            QueueColumnKind::Local => crate::i18n::queue_column_local(),
            QueueColumnKind::Remote => crate::i18n::queue_column_remote(),
            QueueColumnKind::Server => crate::i18n::queue_column_server(),
            QueueColumnKind::Size => crate::i18n::queue_column_size(),
            QueueColumnKind::Progress => crate::i18n::queue_column_progress(),
            QueueColumnKind::State => crate::i18n::queue_column_state(),
            QueueColumnKind::Time => crate::i18n::queue_column_time(),
            QueueColumnKind::Reason => crate::i18n::queue_column_reason(),
        }
    }

    /// 기본 폭 — 앞 일곱은 원본 `34px 1fr 300px 120px 84px 118px 150px` (`:279`)에서
    /// `1fr`(로컬 파일)만 고정값으로 바꾼 값이다. 흡수 열이 앞자리에 있으면 그 오른쪽 경계를
    /// 끌어도 흡수분이 같은 양을 반대로 먹어 **잡은 경계가 제자리에 선다** (plan D6).
    ///
    /// `시간`은 `08-27 14:03:21 ~ 08-27 14:03:48`이 드는 폭이고, `이유`는 서버 사유가
    /// 대개 한 줄로 보이는 폭이다
    fn default_width(self) -> f32 {
        match self {
            QueueColumnKind::Direction => 34.0,
            QueueColumnKind::Local => 280.0,
            QueueColumnKind::Remote => 300.0,
            QueueColumnKind::Server => 120.0,
            QueueColumnKind::Size => 84.0,
            QueueColumnKind::Progress => 118.0,
            QueueColumnKind::State => 150.0,
            QueueColumnKind::Time => 170.0,
            QueueColumnKind::Reason => 220.0,
        }
    }

    /// 세션에 담는 키 (FR-11) — `list_details::ColumnKind::as_key`와 같은 방식이다.
    ///
    /// **숫자가 아니라 문자열인 이유**: 열이 늘거나 `ALL_QUEUE_COLUMNS`의 차례가 바뀌면
    /// 숫자는 값이 밀려 옛 파일이 엉뚱한 열을 가리킨다
    pub fn as_key(self) -> &'static str {
        match self {
            QueueColumnKind::Direction => "direction",
            QueueColumnKind::Local => "local",
            QueueColumnKind::Remote => "remote",
            QueueColumnKind::Server => "server",
            QueueColumnKind::Size => "size",
            QueueColumnKind::Progress => "progress",
            QueueColumnKind::State => "state",
            QueueColumnKind::Time => "time",
            QueueColumnKind::Reason => "reason",
        }
    }

    /// 저장 키를 되읽는다 — 모르는 키는 `None`이라 그 자리를 버린다
    fn from_key(key: &str) -> Option<QueueColumnKind> {
        ALL_QUEUE_COLUMNS
            .into_iter()
            .find(|kind| kind.as_key() == key)
    }

    /// 끌 수 없는 열인가 — `방향`·`로컬`·`원격`은 열 메뉴에서 **항상 체크된 채 비활성**이다.
    ///
    /// 그 셋이 빠지면 「무엇을 어디서 어디로 옮기는가」가 사라져 행이 읽히지 않는다
    /// (2026-09-07 사용자 결정 — `list_details::ColumnKind::is_fixed`가 `이름`에 대해 하는
    /// 판단과 같은 성질이다)
    pub fn is_fixed(self) -> bool {
        matches!(
            self,
            QueueColumnKind::Direction | QueueColumnKind::Local | QueueColumnKind::Remote
        )
    }

    /// 폭 배열에서의 자리 — **탭 안의 차례가 아니라 종류에 매인 고정 자리다**.
    ///
    /// 차례를 바꿔도 각 열이 자기 폭을 그대로 갖게 하는 근거다
    /// (`list_details::ColumnKind::slot`과 같은 규칙)
    fn slot(self) -> usize {
        match self {
            QueueColumnKind::Direction => 0,
            QueueColumnKind::Local => 1,
            QueueColumnKind::Remote => 2,
            QueueColumnKind::Server => 3,
            QueueColumnKind::Size => 4,
            QueueColumnKind::Progress => 5,
            QueueColumnKind::State => 6,
            QueueColumnKind::Time => 7,
            QueueColumnKind::Reason => 8,
        }
    }
}

/// 큐 열 전부 — 폭 배열의 자리 수와 저장 키 되읽기의 후보 목록이다.
/// **차례는 `slot()`과 같아야 한다** (시험이 고정한다)
pub const ALL_QUEUE_COLUMNS: [QueueColumnKind; QUEUE_COLUMN_COUNT] = [
    QueueColumnKind::Direction,
    QueueColumnKind::Local,
    QueueColumnKind::Remote,
    QueueColumnKind::Server,
    QueueColumnKind::Size,
    QueueColumnKind::Progress,
    QueueColumnKind::State,
    QueueColumnKind::Time,
    QueueColumnKind::Reason,
];

/// 큐 열의 가짓수 — 폭 배열의 길이다
pub const QUEUE_COLUMN_COUNT: usize = 9;

// **앞 다섯 열은 세 탭이 함께 쓴다** — 무엇을 어디로 옮기는가는 어느 탭에서 보든 같다.
// 그 다섯을 상수로 빼 이어붙이지 않는 것은 const 문맥에서 배열을 잇는 길이 마땅치 않아서다.
// 대신 「세 탭의 앞 다섯이 서로 같다」를 시험이 고정한다(`성공과_실패_탭은_…`)

/// `전송 큐` 탭 — 종전 일곱 열 그대로다(진행 중인 것을 보는 자리라 진행률·상태가 필요하다)
const ALL_TAB_COLUMNS: [QueueColumnKind; 7] = [
    QueueColumnKind::Direction,
    QueueColumnKind::Local,
    QueueColumnKind::Remote,
    QueueColumnKind::Server,
    QueueColumnKind::Size,
    QueueColumnKind::Progress,
    QueueColumnKind::State,
];

/// `성공` 탭 — 끝난 것만 모이므로 진행률은 언제나 가득이고 상태는 언제나 `완료`다.
/// 그 두 칸을 빼고 **언제 오갔는지**를 대신 적는다
const DONE_TAB_COLUMNS: [QueueColumnKind; 6] = [
    QueueColumnKind::Direction,
    QueueColumnKind::Local,
    QueueColumnKind::Remote,
    QueueColumnKind::Server,
    QueueColumnKind::Size,
    QueueColumnKind::Time,
];

/// `실패` 탭 — `성공`과 같되 **왜 실패했는지**가 한 열 더 붙는다.
/// 종전에는 그 사유가 `상태` 열에 있었다
const ERROR_TAB_COLUMNS: [QueueColumnKind; 7] = [
    QueueColumnKind::Direction,
    QueueColumnKind::Local,
    QueueColumnKind::Remote,
    QueueColumnKind::Server,
    QueueColumnKind::Size,
    QueueColumnKind::Time,
    QueueColumnKind::Reason,
];

/// 그 탭에 설 열들 (FR-36).
///
/// **거르개가 곧 탭이다** — `DockState`가 이미 그 값을 들고 있어(`dock.rs`) 화면이 따로
/// 탭 종류를 알 필요가 없다
pub fn columns_for(filter: QueueFilter) -> &'static [QueueColumnKind] {
    match filter {
        QueueFilter::All => &ALL_TAB_COLUMNS,
        QueueFilter::Done => &DONE_TAB_COLUMNS,
        QueueFilter::Error => &ERROR_TAB_COLUMNS,
    }
}
// 상태 문구(인벤토리 #45~#47)와 행 우클릭 메뉴는 카탈로그에서 가져온다.
// 그 메뉴는 **디자인에 진입점이 없어 이 구현이 정한 문구**다 — 큐 항목을 하나씩
// 다시 걸거나 그만두는 길이 달리 없다(`⏸`·`✕`는 큐 전체를 다룬다)

/// 사용자가 큐에서 고른 조작.
///
/// **번호를 여럿 든다** — 행 메뉴는 우클릭한 그 행이 아니라 **고른 것 전부**를 대상으로
/// 삼는다(2026-08-28 사용자 결정). 선택이 없거나 선택 밖을 우클릭하면 그 행 하나가 대상이다
/// (`effective_selection`).
///
/// `…All`은 **지금 보고 있는 목록**(상단 거르개 ∩ 연결별 탭)이 대상이다 — 대상 계산은
/// 화면이 아니라 앱이 한다(`ui::app::apply_queue_action`). 이 모듈은 큐를 고치지 않는다
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueueAction {
    /// 실패·취소한 항목을 다시 대기로 되돌린다
    Retry(Vec<TransferId>),
    /// 보이는 목록의 실패한 항목을 모두 다시 대기로
    RetryAll,
    /// 아직 끝나지 않은 항목을 그만둔다
    Cancel(Vec<TransferId>),
    /// 끝난 항목을 목록에서 지운다
    Remove(Vec<TransferId>),
    /// 보이는 목록을 통째로 지운다 (진행 중인 것도 멈추고 지운다)
    RemoveAll,
}

/// 행 우클릭 메뉴에 설 항목 — **탭이 아니라 행 상태가 정한다** (2026-08-18 사용자 결정).
///
/// `전송 취소`와 `삭제`는 동작이 같아(전송 중단 + 목록 제거 + `.part` 삭제) 나란히 두면
/// 무엇을 눌러야 할지 헷갈린다 — 상태별로 한 쪽만 보인다
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowMenuItem {
    Retry,
    RetryAll,
    Cancel,
    Remove,
    RemoveAll,
}

/// 메뉴에 보일 항목들 (순수 판정 — 그리기와 나눠 두어 시험할 수 있게 한다).
///
/// **대상은 고른 것 전부다** — 여러 줄을 골라 놓고 메뉴를 열면 상태가 섞일 수 있어
/// **「하나라도」 규칙**으로 가린다(하나라도 다시 걸 수 있으면 `다시 시도`가 서고, 하나라도
/// 진행 중·대기면 `전송 취소`가 선다). 한 줄만 골랐을 때의 결과는 종전과 같다.
///
/// 섞인 선택에서 `전송 취소`와 `삭제`가 나란히 서는 것은 정상이다 — 둘은 하는 일이 다르다
/// (취소는 `취소됨`으로 남기고 삭제는 목록에서 지운다 — 2026-08-28 개정).
///
/// `has_retryable_in_view`는 **보이는 목록에 다시 걸 것이 하나라도 있는가**다(실패·취소).
/// 없으면 `전체 다시 시도`를 내지 않는다 — 눌러도 아무 일이 없는 메뉴는 두지 않는다
pub fn row_menu_items(states: &[TransferState], has_retryable_in_view: bool) -> Vec<RowMenuItem> {
    let mut items = Vec::new();
    // 취소한 줄에도 `다시 시도`가 선다 — 목록에 남기기로 한 이유가 그것이다 (2026-08-28)
    if states.iter().any(TransferState::is_retryable) {
        items.push(RowMenuItem::Retry);
    }
    if states.iter().any(TransferState::is_pending) {
        items.push(RowMenuItem::Cancel);
    }
    if has_retryable_in_view {
        items.push(RowMenuItem::RetryAll);
    }
    // 진행 중·대기는 `전송 취소`가 그 자리를 맡는다
    if states.iter().any(|state| !state.is_pending()) {
        items.push(RowMenuItem::Remove);
    }
    items.push(RowMenuItem::RemoveAll);
    items
}

/// 얼룩 규칙 — 원본은 **거른 뒤의 자리 번호**(0부터)가 홀수인 행을 칠한다 (`:721`)
pub(crate) fn stripe(index: usize) -> bool {
    !index.is_multiple_of(2)
}

/// 큐의 크기 표기 — 표시 규칙은 파일 목록과 **한 벌**이고(`panel::file_list::format_size`),
/// 여기서는 큐에만 있는 판정 하나를 앞에 둔다.
///
/// 0은 "크기를 모른다"는 뜻이라 `—`다 — 목록에서는 같은 0이 "빈 파일"이라 `0.00 KB`로
/// 나가야 해서, 이 갈래를 코어 함수에 넣지 않는다 (plan D2)
pub fn format_size(bytes: u64) -> String {
    if bytes == 0 {
        return UNKNOWN.to_owned();
    }
    crate::panel::file_list::format_size(bytes)
}

/// 시간 열의 표기 — `시작 ~ 끝`을 한 칸에 적는다 (성공·실패 탭).
///
/// **오늘이면 시각만, 아니면 `MM-DD`를 앞에 붙인다** — 전송은 대개 그날 안에 끝나 날짜를
/// 늘 적으면 칸만 넓어진다. 다만 세션에서 되살아난 실패 항목은 며칠 전 것일 수 있어,
/// 그때는 날짜가 없으면 사용자가 방금 실패한 것으로 오해한다.
///
/// **연도는 적지 않는다** — 칸을 넘긴다. 큐 세션은 대기·실패만 담아 해를 넘겨 남는 일이
/// 드물고, 넘긴 경우에도 `MM-DD`가 다르므로 오늘이 아님은 드러난다.
///
/// `today`를 인자로 받는 것은 시계에 기대지 않고 시험하기 위해서다
/// (속도 계산이 시각을 인자로 받는 것과 같은 이유)
pub fn format_time_range(start: Option<u64>, end: Option<u64>, today: LocalTime) -> String {
    let stamp = |ft: u64| {
        crate::panel::file_list::local_time_parts(ft).map(|t| {
            if t.same_day(today) {
                format!("{:02}:{:02}:{:02}", t.hour, t.minute, t.second)
            } else {
                format!(
                    "{:02}-{:02} {:02}:{:02}:{:02}",
                    t.month, t.day, t.hour, t.minute, t.second
                )
            }
        })
    };
    let started = start.and_then(&stamp);
    let finished = end.and_then(&stamp);
    match (started, finished) {
        (Some(a), Some(b)) => format!("{a} ~ {b}"),
        // 아직 끝나지 않았다 — 시작만 적고 뒤를 비워 둔다
        (Some(a), None) => format!("{a} ~"),
        // 시작을 모르는데 끝만 아는 길은 없지만, 값이 그렇게 오면 아는 것만 적는다
        (None, Some(b)) => format!("~ {b}"),
        // 크기를 모를 때와 같은 글자를 쓴다 (`format_size`)
        (None, None) => UNKNOWN.to_owned(),
    }
}

/// 속도 표기 — 원본 `12.4 MB/s` (`:704`).
///
/// GB/s까지 올린다 — 로컬 네트워크·SSD 사이에서는 실제로 그 단위가 나오는데, MB/s에서 멈추면
/// `2048.0 MB/s` 같은 읽기 어려운 숫자가 된다 (plan T21 Edge Case)
pub fn format_speed(bytes_per_sec: u64) -> String {
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const KB: f64 = 1024.0;
    let value = bytes_per_sec as f64;
    if value >= GB {
        format!("{:.1} GB/s", value / GB)
    } else if value >= MB {
        format!("{:.1} MB/s", value / MB)
    } else if value >= KB {
        format!("{:.1} KB/s", value / KB)
    } else {
        format!("{bytes_per_sec} B/s")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueTone {
    Plain,
    Muted,
    Accent,
    Ok,
    Error,
}

pub fn state_text(item: &TransferItem, retry_limit: u32) -> (String, QueueTone) {
    let retry = if item.attempts > 0 && item.state.is_pending() {
        format!(
            " · {}",
            crate::i18n::dynamic::transfer_retrying(item.attempts, retry_limit)
        )
    } else {
        String::new()
    };
    match &item.state {
        TransferState::Wait => (
            format!("{}{retry}", crate::i18n::queue_state_pending()),
            QueueTone::Muted,
        ),
        TransferState::Active { speed, .. } => {
            let speed = if *speed > 0 {
                format!(" · {}", format_speed(*speed))
            } else {
                String::new()
            };
            (
                format!("{}{speed}{retry}", crate::i18n::queue_state_active()),
                QueueTone::Accent,
            )
        }
        TransferState::Done => (crate::i18n::queue_state_done().to_owned(), QueueTone::Ok),
        TransferState::Error { message } => (message.clone(), QueueTone::Error),
        TransferState::Cancelled => (
            crate::i18n::queue_state_cancelled().to_owned(),
            QueueTone::Muted,
        ),
    }
}

pub fn reason_text(state: &TransferState) -> (String, QueueTone) {
    match state {
        TransferState::Error { message } => (message.clone(), QueueTone::Error),
        TransferState::Cancelled => (
            crate::i18n::queue_reason_user_cancelled().to_owned(),
            QueueTone::Muted,
        ),
        _ => (String::new(), QueueTone::Error),
    }
}

pub fn bar_tone(state: &TransferState) -> QueueTone {
    match state {
        TransferState::Error { .. } => QueueTone::Error,
        TransferState::Done => QueueTone::Ok,
        _ => QueueTone::Accent,
    }
}

pub fn site_dot_tone(failed: &[SiteId], site: SiteId) -> QueueTone {
    if failed.contains(&site) {
        QueueTone::Error
    } else {
        QueueTone::Ok
    }
}

pub fn select_rows(
    selection: &HashSet<TransferId>,
    anchor: Option<TransferId>,
    items: &[&TransferItem],
    index: usize,
    (ctrl, shift): (bool, bool),
) -> (HashSet<TransferId>, Option<TransferId>) {
    let Some(clicked) = items.get(index).map(|item| item.id) else {
        return (selection.clone(), anchor);
    };
    let anchor_index = anchor.and_then(|id| items.iter().position(|item| item.id == id));
    if shift && let Some(from) = anchor_index {
        let (lo, hi) = if from <= index {
            (from, index)
        } else {
            (index, from)
        };
        return (items[lo..=hi].iter().map(|item| item.id).collect(), anchor);
    }
    let mut next = selection.clone();
    if ctrl {
        if !next.remove(&clicked) {
            next.insert(clicked);
        }
    } else {
        next.clear();
        next.insert(clicked);
    }
    (next, Some(clicked))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SiteTab {
    pub site: Option<SiteId>,
    pub label: String,
    pub dot: Option<QueueTone>,
}

pub struct SiteTabInput<'a> {
    pub queue: &'a crate::remote::queue::TransferQueue,
    pub filter: QueueFilter,
    pub sites: &'a SiteStore,
    pub failed: &'a [SiteId],
    pub connected: &'a [SiteId],
    pub show_counts: bool,
}

pub fn site_tabs(input: &SiteTabInput<'_>) -> Vec<SiteTab> {
    let members = input.queue.counts_by_site(QueueFilter::All);
    let counts = input.queue.counts_by_site(input.filter);
    let mut order: Vec<SiteId> = input
        .sites
        .sites()
        .iter()
        .map(|record| record.id)
        .filter(|id| members.contains_key(id) || input.connected.contains(id))
        .collect();
    let mut extra: Vec<SiteId> = members
        .keys()
        .copied()
        .chain(input.connected.iter().copied())
        .filter(|id| !order.contains(id))
        .collect();
    extra.sort();
    extra.dedup();
    order.append(&mut extra);
    let label = |name: &str, count: usize| {
        if input.show_counts {
            format!("{name} ({count})")
        } else {
            name.to_owned()
        }
    };
    std::iter::once(SiteTab {
        site: None,
        label: label(
            crate::i18n::queue_filter_all(),
            input.queue.count(input.filter),
        ),
        dot: None,
    })
    .chain(order.into_iter().map(|id| {
        let name = input
            .sites
            .get(id)
            .map(|record| record.name.clone())
            .unwrap_or_else(|| crate::i18n::dynamic::queue_site_fallback(id.0));
        SiteTab {
            site: Some(id),
            label: label(&name, counts.get(&id).copied().unwrap_or(0)),
            dot: Some(site_dot_tone(input.failed, id)),
        }
    }))
    .collect()
}

/// 지금 화면에 보일 항목들 — 필터와 연결별 탭을 함께 적용한다.
///
/// 둘을 한자리에서 거르는 이유: 화면·건수·빈 상태 판정이 전부 같은 목록을 봐야 한다
pub fn visible_items(
    queue: &crate::remote::queue::TransferQueue,
    filter: QueueFilter,
    site: Option<SiteId>,
) -> Vec<&TransferItem> {
    // 큐를 한 번만 훑어 모은다 — 매 프레임 불리는 자리라 상태로 한 번 모은 뒤 사이트로 다시
    // 모으면 1만 건 큐에서 벡터 둘을 프레임마다 만든다
    queue
        .iter_filter(filter)
        .filter(|item| site.is_none_or(|site| item.site == site))
        .collect()
}

/// 보이는 목록에 없는 번호를 걷어낸다 — 지워지거나 걸러진 항목이 선택에 남지 않게 한다.
///
/// **되살리지 않는다** — 파일 목록은 갱신 뒤 이름으로 선택을 복원하지만(`matching_selection`),
/// 큐는 번호가 안정적이라 사라진 것은 정말 사라진 것이다.
///
/// 매 프레임 불린다 — 고른 것이 없으면 아무것도 만들지 않고, 있으면 보이는 항목을 한 번 훑어
/// **고른 것만** 남긴다(보이는 번호 전부로 집합을 만들면 1만 건 큐에서 프레임마다 그만큼 할당한다)
pub fn prune_selection(
    selection: &HashSet<TransferId>,
    anchor: Option<TransferId>,
    items: &[&TransferItem],
) -> (HashSet<TransferId>, Option<TransferId>) {
    if selection.is_empty() && anchor.is_none() {
        return (HashSet::new(), None);
    }
    let kept: HashSet<TransferId> = items
        .iter()
        .map(|item| item.id)
        .filter(|id| selection.contains(id))
        .collect();
    let anchor = anchor.filter(|id| items.iter().any(|item| item.id == *id));
    (kept, anchor)
}

/// 이 행을 우클릭했을 때 **이번 프레임의 대상**은 무엇인가 — 고른 것 안이면 선택 전체,
/// 밖이면 그 행 하나다.
///
/// 이 계산이 따로 있는 이유: 메뉴(`Popup::context_menu`)는 우클릭한 **그 프레임에 바로**
/// 그려지는데 선택 대입은 행을 다 그린 뒤에 오므로, 그 프레임의 메뉴는 아직 옛 선택을 본다.
/// 상태를 고치지 않고 값으로만 답해 대입 자리가 늘지 않게 한다.
///
/// **항목 자체를 돌려준다** — 부르는 쪽이 번호와 상태를 둘 다 쓰는데, 번호만 주면 그것으로
/// 상태를 다시 찾느라 목록을 한 번 더 훑게 된다. 차례는 **보이는 목록의 차례**다(집합을
/// 그대로 쓰면 조작 대상의 순서가 실행할 때마다 달라진다).
pub fn effective_selection<'a>(
    selection: &HashSet<TransferId>,
    item: &'a TransferItem,
    items: &[&'a TransferItem],
) -> Vec<&'a TransferItem> {
    if selection.contains(&item.id) {
        items
            .iter()
            .copied()
            .filter(|item| selection.contains(&item.id))
            .collect()
    } else {
        vec![item]
    }
}

/// 큐 표의 열 폭 — **탭마다 한 벌씩** 든다 (FR-36).
///
/// 각 벌은 그 탭의 열 수만큼이고 모두 고정 폭이며, 합이 표 폭보다 좁을 때만 마지막 열이
/// 그 차이를 표시 폭으로 흡수한다 (plan D6 · `list_details::Columns`와 같은 규칙).
///
/// **탭마다 따로 두는 이유**: 열 구성이 달라 한 벌로는 자리가 어긋난다(성공 탭 6열의 넷째를
/// 끌었는데 실패 탭 7열의 넷째가 함께 움직이면 사용자가 맞춰 둔 화면이 탭을 옮길 때마다
/// 흔들린다). 넘칠 때는 저장 폭 그대로 그려 오른쪽이 잘린다 — 가로 스크롤은 두지 않는다
#[derive(Debug, Clone, PartialEq)]
pub struct QueueColumns {
    all: TabColumns,
    done: TabColumns,
    error: TabColumns,
}

/// 탭 하나의 열 상태 — 폭·차례·숨김.
///
/// **폭을 아홉 칸 전부 드는 이유**(2026-09-07): 자리를 **탭 안의 차례가 아니라 종류**
/// (`QueueColumnKind::slot`)에 매어야 차례를 바꿔도 각 열이 자기 폭을 그대로 갖는다.
/// 그 탭에 없는 열의 폭도 함께 들지만 저장할 때는 그 탭 몫만 내므로 파일 형식은 그대로다
/// (`list_details::Columns`가 같은 규칙을 쓴다)
#[derive(Debug, Clone, PartialEq)]
struct TabColumns {
    widths: [f32; QUEUE_COLUMN_COUNT],
    /// 열이 서는 차례 — 언제나 `columns_for(filter)`의 순열이다
    order: Vec<QueueColumnKind>,
    /// 숨긴 열 — `is_fixed()`인 열은 들어오지 않는다
    hidden: Vec<QueueColumnKind>,
}

impl TabColumns {
    fn new(filter: QueueFilter) -> TabColumns {
        let mut widths = [0.0; QUEUE_COLUMN_COUNT];
        for kind in ALL_QUEUE_COLUMNS {
            widths[kind.slot()] = kind.default_width();
        }
        TabColumns {
            widths,
            order: columns_for(filter).to_vec(),
            hidden: Vec::new(),
        }
    }

    /// 그릴 열 — 차례대로, 숨긴 것을 뺀다
    fn visible(&self) -> Vec<QueueColumnKind> {
        self.order
            .iter()
            .filter(|kind| !self.hidden.contains(kind))
            .copied()
            .collect()
    }
}

impl Default for QueueColumns {
    fn default() -> QueueColumns {
        QueueColumns {
            all: TabColumns::new(QueueFilter::All),
            done: TabColumns::new(QueueFilter::Done),
            error: TabColumns::new(QueueFilter::Error),
        }
    }
}

/// 그 탭의 기본 폭 한 벌 — **시험 전용**이다.
///
/// 폭을 종류에 매인 아홉 칸으로 옮기면서(2026-09-07) 프로덕션은 `TabColumns::new`가
/// 그 일을 맡았고, 여기 남은 것은 「기본 폭이 원본과 같은가」를 재는 시험의 기대값이다
#[cfg(test)]
fn default_widths(filter: QueueFilter) -> Vec<f32> {
    columns_for(filter)
        .iter()
        .map(|kind| kind.default_width())
        .collect()
}

/// 그 열이 줄 수 있는 하한 — 대개 `MIN_COL_WIDTH`(40px)지만, **기본 폭이 그보다 좁은 열**
/// (`방향` 34px)은 그 기본값이 하한이다.
///
/// 하한을 일괄로 40px에 맞추면 저장했다 되살릴 때 `방향`이 34 → 40으로 넓어져
/// **사용자가 맞춰 둔 화면이 그대로 돌아오지 않는다**(2026-08-18 시험이 잡았다)
fn min_column_width(kind: QueueColumnKind) -> f32 {
    let floor = crate::ui::list_details::MIN_COL_WIDTH;
    kind.default_width().min(floor)
}

impl QueueColumns {
    /// 저장된 폭으로 되살린다 (FR-11 세션 복원).
    ///
    /// **앞에서부터 있는 만큼만 받는다** — 열 수가 달라진 옛 세션이 와도 나머지는 기본값이다.
    /// 옛 파일에는 `전송 큐` 탭 몫(일곱)만 있고 나머지 두 벌은 비어 있으므로 기본값이 선다.
    /// 유한하지 않은 값은 그 자리만 되돌린다(설정 파일이 손상돼도 표를 못 그리지 않게)
    pub fn from_saved(all: &[f32], done: &[f32], error: &[f32]) -> QueueColumns {
        QueueColumns {
            all: restore_widths(QueueFilter::All, all),
            done: restore_widths(QueueFilter::Done, done),
            error: restore_widths(QueueFilter::Error, error),
        }
    }

    /// 세션에 저장할 폭 — **그 탭 몫 한 벌을 그 탭의 기본 차례로** 낸다.
    ///
    /// 차례가 아니라 종류로 들고 있으면서 저장은 기본 차례로 내는 이유는 **파일 형식을
    /// 그대로 두기 위해서다** — 사용자가 순서를 바꿔도 폭 배열의 뜻은 변하지 않는다
    pub fn to_saved(&self, filter: QueueFilter) -> Vec<f32> {
        let tab = self.tab(filter);
        columns_for(filter)
            .iter()
            .map(|kind| tab.widths[kind.slot()])
            .collect()
    }

    /// 세션에 저장할 열 차례 — 저장 키로 낸다
    pub fn order_saved(&self, filter: QueueFilter) -> Vec<String> {
        self.tab(filter)
            .order
            .iter()
            .map(|kind| kind.as_key().to_owned())
            .collect()
    }

    /// 세션에 저장할 숨긴 열
    pub fn hidden_saved(&self, filter: QueueFilter) -> Vec<String> {
        self.tab(filter)
            .hidden
            .iter()
            .map(|kind| kind.as_key().to_owned())
            .collect()
    }

    /// 저장된 차례를 되살린다 — **모르는 키와 그 탭에 없는 열은 버리고, 빠진 열은 뒤에 채운다**.
    ///
    /// 열이 늘거나 준 판으로 갈아타도 목록이 못 그려지지 않게 하려는 것이다
    pub fn apply_saved_order(&mut self, filter: QueueFilter, saved: &[String]) {
        let kinds = columns_for(filter);
        let mut order: Vec<QueueColumnKind> = Vec::with_capacity(kinds.len());
        for key in saved {
            if let Some(kind) = QueueColumnKind::from_key(key)
                && kinds.contains(&kind)
                && !order.contains(&kind)
            {
                order.push(kind);
            }
        }
        for &kind in kinds {
            if !order.contains(&kind) {
                order.push(kind);
            }
        }
        self.tab_mut(filter).order = order;
    }

    /// 저장된 숨김을 되살린다 — 고정 열과 그 탭에 없는 열은 무시한다
    pub fn apply_saved_hidden(&mut self, filter: QueueFilter, saved: &[String]) {
        let kinds = columns_for(filter);
        let mut hidden: Vec<QueueColumnKind> = Vec::new();
        for key in saved {
            if let Some(kind) = QueueColumnKind::from_key(key)
                && kinds.contains(&kind)
                && !kind.is_fixed()
                && !hidden.contains(&kind)
            {
                hidden.push(kind);
            }
        }
        self.tab_mut(filter).hidden = hidden;
    }

    /// 그 탭에 그릴 열 — 차례대로, 숨긴 것을 뺀다
    pub fn visible(&self, filter: QueueFilter) -> Vec<QueueColumnKind> {
        self.tab(filter).visible()
    }

    /// 그 탭에서 숨긴 열 — 열 메뉴가 체크 표시를 가르는 데 쓴다
    pub fn hidden_kinds(&self, filter: QueueFilter) -> Vec<QueueColumnKind> {
        self.tab(filter).hidden.clone()
    }

    /// 열을 끄고 켠다 — **고정 열에는 아무 일도 하지 않는다**
    pub fn toggle(&mut self, filter: QueueFilter, kind: QueueColumnKind) {
        if kind.is_fixed() || !columns_for(filter).contains(&kind) {
            return;
        }
        let hidden = &mut self.tab_mut(filter).hidden;
        if let Some(at) = hidden.iter().position(|k| *k == kind) {
            hidden.remove(at);
        } else {
            hidden.push(kind);
        }
    }

    /// 보이는 열 `from`번째를 `to`번째 자리로 옮긴다 (화면상 자리 기준).
    ///
    /// **숨긴 열은 제자리에 남는다** — 차례는 전체 목록이 들고 있고 여기서는 보이는 것끼리만
    /// 자리를 바꾸므로, 숨긴 열을 다시 켜면 종전 이웃 사이로 돌아온다
    pub fn reorder(&mut self, filter: QueueFilter, from: usize, to: usize) {
        let visible = self.visible(filter);
        let (Some(&moving), Some(&target)) = (visible.get(from), visible.get(to)) else {
            return;
        };
        if moving == target {
            return;
        }
        let order = &mut self.tab_mut(filter).order;
        let (Some(at), Some(mut dest)) = (
            order.iter().position(|k| *k == moving),
            order.iter().position(|k| *k == target),
        ) else {
            return;
        };
        order.remove(at);
        if at < dest {
            dest -= 1;
        }
        order.insert(dest, moving);
    }

    fn tab(&self, filter: QueueFilter) -> &TabColumns {
        match filter {
            QueueFilter::All => &self.all,
            QueueFilter::Done => &self.done,
            QueueFilter::Error => &self.error,
        }
    }

    fn tab_mut(&mut self, filter: QueueFilter) -> &mut TabColumns {
        match filter {
            QueueFilter::All => &mut self.all,
            QueueFilter::Done => &mut self.done,
            QueueFilter::Error => &mut self.error,
        }
    }

    /// 실제로 그릴 폭. 합이 표 폭보다 좁으면 **마지막 열만 늘려** 오른쪽 빈틈을 없앤다.
    /// 늘리는 것은 표시뿐이며 저장 폭은 그대로다 — 창 크기를 바꿀 때마다 사용자가 정한
    /// 폭이 덮어써지면 안 된다
    pub(crate) fn effective(&self, filter: QueueFilter, total: f32) -> Vec<f32> {
        let tab = self.tab(filter);
        let mut widths: Vec<f32> = tab
            .visible()
            .iter()
            .map(|kind| tab.widths[kind.slot()])
            .collect();
        let slack = total - widths.iter().sum::<f32>();
        if slack > 0.0
            && let Some(last) = widths.last_mut()
        {
            *last += slack;
        }
        widths
    }

    /// 경계 드래그 — 그 **왼쪽 열**의 폭을 바꾼다. 최소 폭 아래로는 줄지 않는다.
    ///
    /// `slot`은 **화면상 자리**다(숨긴 열을 뺀 차례). 마지막 열의 오른쪽에는 핸들이 없어
    /// 그 열의 저장 폭은 여기서 바뀌지 않는다
    pub(crate) fn apply_drag(&mut self, filter: QueueFilter, slot: usize, delta: f32) {
        let Some(kind) = self.visible(filter).get(slot).copied() else {
            return;
        };
        let floor = min_column_width(kind);
        let width = &mut self.tab_mut(filter).widths[kind.slot()];
        *width = (*width + delta).max(floor);
    }
}

/// 저장된 한 벌을 되살린다 — **그 탭의 기본 차례로 읽어 각 열의 고정 자리에 넣는다**.
///
/// **앞에서부터 있는 만큼만 받는다** — 열 수가 달라진 옛 세션이 와도 나머지는 기본값이다.
/// 유한하지 않은 값은 그 자리만 되돌린다(설정 파일이 손상돼도 표를 못 그리지 않게)
fn restore_widths(filter: QueueFilter, saved: &[f32]) -> TabColumns {
    let mut tab = TabColumns::new(filter);
    for (kind, &value) in columns_for(filter).iter().zip(saved) {
        if value.is_finite() {
            tab.widths[kind.slot()] = value.max(min_column_width(*kind));
        }
    }
    tab
}

/// 그 x가 몇 번째 열 위인가 — 차례 드래그의 놓을 자리 판정
pub(crate) fn slot_at_x(offsets: &[f32], widths: &[f32], x: f32) -> Option<usize> {
    offsets.iter().enumerate().position(|(slot, &start)| {
        let width = widths.get(slot).copied().unwrap_or_default();
        x >= start && x < start + width
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remote::connection::TransferDirection;
    use crate::remote::queue::TransferQueue;
    use crate::remote::types::RemotePath;
    use std::path::PathBuf;

    #[test]
    fn 열_저장_키가_왕복한다() {
        // 키가 갈리지 않으면 두 열이 같은 자리를 가리켜 순서·숨김이 뒤섞인다
        let mut keys: Vec<&str> = ALL_QUEUE_COLUMNS.iter().map(|k| k.as_key()).collect();
        keys.sort_unstable();
        let 원래수 = keys.len();
        keys.dedup();
        assert_eq!(keys.len(), 원래수, "키가 겹치는 열이 있다");

        for kind in ALL_QUEUE_COLUMNS {
            assert_eq!(
                QueueColumnKind::from_key(kind.as_key()),
                Some(kind),
                "{}이 왕복하지 않는다",
                kind.as_key()
            );
        }
        assert_eq!(QueueColumnKind::from_key("없는열"), None);
        assert_eq!(QueueColumnKind::from_key(""), None);
    }

    #[test]
    fn 방향_로컬_원격만_끌_수_없다() {
        // 그 셋이 빠지면 「무엇을 어디서 어디로」가 사라진다 (2026-09-07 사용자 결정)
        let 고정: Vec<QueueColumnKind> = ALL_QUEUE_COLUMNS
            .into_iter()
            .filter(|k| k.is_fixed())
            .collect();
        assert_eq!(
            고정,
            vec![
                QueueColumnKind::Direction,
                QueueColumnKind::Local,
                QueueColumnKind::Remote
            ]
        );
    }

    #[test]
    fn 열_자리가_전체_목록의_차례와_같다() {
        // `slot()`이 폭 배열의 색인이고 `ALL_QUEUE_COLUMNS`가 그 길이를 정한다 —
        // 둘이 어긋나면 폭이 남의 열로 간다
        for (index, kind) in ALL_QUEUE_COLUMNS.into_iter().enumerate() {
            assert_eq!(kind.slot(), index, "{}의 자리가 어긋난다", kind.as_key());
        }
        assert_eq!(ALL_QUEUE_COLUMNS.len(), QUEUE_COLUMN_COUNT);
    }

    #[test]
    fn 탭별_열은_전부_전체_목록에_있다() {
        // 탭 구성에 전체 목록 밖의 열이 들어오면 그 열은 폭도 저장 자리도 갖지 못한다
        for filter in [QueueFilter::All, QueueFilter::Done, QueueFilter::Error] {
            for kind in columns_for(filter) {
                assert!(
                    ALL_QUEUE_COLUMNS.contains(kind),
                    "{}이 전체 목록에 없다",
                    kind.as_key()
                );
            }
        }
    }

    #[test]
    fn 차례를_바꿔도_각_열이_자기_폭을_지킨다() {
        // D2의 핵심 — 폭이 탭 안의 차례가 아니라 종류에 매여 있어야 한다.
        // 차례로 들면 `서버`를 넓힌 뒤 순서를 바꿨을 때 그 폭이 남의 열로 간다
        let mut columns = QueueColumns::default();
        let 서버자리 = columns
            .visible(QueueFilter::All)
            .iter()
            .position(|k| *k == QueueColumnKind::Server)
            .expect("서버 열");
        columns.apply_drag(QueueFilter::All, 서버자리, 60.0);
        let 넓힌폭 = columns.to_saved(QueueFilter::All)[QueueColumnKind::Server.slot()];
        assert_eq!(넓힌폭, 120.0 + 60.0);

        // `서버`를 맨 앞으로 옮긴다
        columns.reorder(QueueFilter::All, 서버자리, 0);
        assert_eq!(
            columns.visible(QueueFilter::All)[0],
            QueueColumnKind::Server
        );
        assert_eq!(
            columns.to_saved(QueueFilter::All)[QueueColumnKind::Server.slot()],
            넓힌폭,
            "차례를 바꿨더니 폭이 남의 자리로 갔다"
        );
    }

    #[test]
    fn 고정_열은_꺼지지_않는다() {
        // G2 — `toggle`이 유일한 끄기 경로이므로 여기서 막으면 어디서도 꺼지지 않는다
        let mut columns = QueueColumns::default();
        let 원래 = columns.visible(QueueFilter::All);
        for kind in [
            QueueColumnKind::Direction,
            QueueColumnKind::Local,
            QueueColumnKind::Remote,
        ] {
            columns.toggle(QueueFilter::All, kind);
        }
        assert_eq!(columns.visible(QueueFilter::All), 원래, "고정 열이 꺼졌다");

        // 끌 수 있는 열은 꺼지고 다시 켜진다
        columns.toggle(QueueFilter::All, QueueColumnKind::Server);
        assert!(
            !columns
                .visible(QueueFilter::All)
                .contains(&QueueColumnKind::Server)
        );
        columns.toggle(QueueFilter::All, QueueColumnKind::Server);
        assert_eq!(columns.visible(QueueFilter::All), 원래);
    }

    #[test]
    fn 탭마다_열_배치를_따로_기억한다() {
        // D1 — 폭과 같은 이유다. 한 탭에서 바꾼 것이 다른 탭을 흔들면 안 된다
        let mut columns = QueueColumns::default();
        let 원래_전송큐 = columns.visible(QueueFilter::All);
        let 원래_실패 = columns.visible(QueueFilter::Error);

        columns.toggle(QueueFilter::Done, QueueColumnKind::Server);
        columns.reorder(QueueFilter::Done, 0, 2);

        assert_eq!(columns.visible(QueueFilter::All), 원래_전송큐);
        assert_eq!(columns.visible(QueueFilter::Error), 원래_실패);
        assert!(
            !columns
                .visible(QueueFilter::Done)
                .contains(&QueueColumnKind::Server)
        );
    }

    #[test]
    fn 숨긴_열은_제자리로_돌아온다() {
        // 차례는 전체 목록이 들고 보이는 것끼리만 자리를 바꾸므로, 다시 켜면 종전 이웃 사이다
        let mut columns = QueueColumns::default();
        let 원래 = columns.visible(QueueFilter::All);
        columns.toggle(QueueFilter::All, QueueColumnKind::Size);
        columns.toggle(QueueFilter::All, QueueColumnKind::Size);
        assert_eq!(columns.visible(QueueFilter::All), 원래);
    }

    #[test]
    fn 보이는_열은_그_탭의_것뿐이다() {
        // `visible`이 탭 밖의 열을 내면 그리는 쪽이 값이 없는 칸을 그린다
        for filter in [QueueFilter::All, QueueFilter::Done, QueueFilter::Error] {
            let columns = QueueColumns::default();
            let mut 보이는 = columns.visible(filter);
            let mut 기대 = columns_for(filter).to_vec();
            assert_eq!(보이는.len(), 기대.len());
            보이는.sort_by_key(|k| k.slot());
            기대.sort_by_key(|k| k.slot());
            assert_eq!(보이는, 기대, "{filter:?} 탭의 열 구성이 어긋난다");
        }
    }

    #[test]
    fn 저장된_배치가_모르는_키와_빠진_키를_견딘다() {
        // 열이 늘거나 준 판으로 갈아타도 목록이 못 그려지지 않아야 한다
        let mut columns = QueueColumns::default();
        columns.apply_saved_order(
            QueueFilter::All,
            &[
                "없는열".to_owned(),
                QueueColumnKind::State.as_key().to_owned(),
                // 그 탭에 없는 열은 버린다 — `이유`는 실패 탭 전용이다
                QueueColumnKind::Reason.as_key().to_owned(),
                QueueColumnKind::State.as_key().to_owned(), // 중복도 버린다
            ],
        );
        let 차례 = columns.visible(QueueFilter::All);
        assert_eq!(차례[0], QueueColumnKind::State, "적힌 열이 앞에 서야 한다");
        assert_eq!(
            차례.len(),
            columns_for(QueueFilter::All).len(),
            "빠진 열이 뒤에 채워지지 않았다"
        );
        assert!(!차례.contains(&QueueColumnKind::Reason));

        // 고정 열은 숨김 목록에 적혀 있어도 무시된다
        columns.apply_saved_hidden(
            QueueFilter::All,
            &[
                QueueColumnKind::Local.as_key().to_owned(),
                QueueColumnKind::Server.as_key().to_owned(),
            ],
        );
        let 보이는 = columns.visible(QueueFilter::All);
        assert!(
            보이는.contains(&QueueColumnKind::Local),
            "고정 열이 숨겨졌다"
        );
        assert!(!보이는.contains(&QueueColumnKind::Server));
    }

    #[test]
    fn 표_치수는_원본과_같다() {
        // Acceptance ①·② — 머리글 22px·행 24px·열 폭 `34/1fr/300/120/84/118/150`
        assert_eq!(SITE_ROW_HEIGHT, 28.0);
        assert_eq!(HEADER_HEIGHT, 22.0);
        assert_eq!(ROW_HEIGHT, 24.0);
        assert_eq!(BAR_WIDTH, 110.0);
        assert_eq!(BAR_HEIGHT, 6.0);
        // `전송 큐` 탭의 일곱 열이 원본 폭 그대로다 (T4가 탭별로 갈랐어도 이 탭은 무변경)
        let all = default_widths(QueueFilter::All);
        assert_eq!(all[0], 34.0);
        assert_eq!(&all[2..], &[300.0, 120.0, 84.0, 118.0, 150.0]);
        // 원본의 `1fr` 자리만 고정값이 됐다 — 합이 기본 창 폭(1100px)보다 좁아야
        // 흡수가 실제로 돈다 (plan D6)
        assert_eq!(all[1], 280.0);
        assert_eq!(all.iter().sum::<f32>(), 1086.0);
    }

    #[test]
    fn 남는_자리는_마지막_열이_갖는다() {
        // plan D6 — 흡수 열이 앞자리면 그 오른쪽 경계가 손을 따라오지 않아
        // 폭 조절 자체가 성립하지 않는다. 그래서 `상태`(마지막)가 잔여를 먹는다
        let columns = QueueColumns::default();
        let all = default_widths(QueueFilter::All);
        let widths = columns.effective(QueueFilter::All, 1200.0);
        assert_eq!(widths.iter().sum::<f32>(), 1200.0);
        assert_eq!(widths[6], 150.0 + (1200.0 - 1086.0));
        assert_eq!(&widths[..6], &all[..6], "앞 여섯 열은 그대로다");

        // 합이 표 폭을 넘으면 저장 폭 그대로 그리고 오른쪽이 잘린다(가로 스크롤 없음)
        let widths = columns.effective(QueueFilter::All, 800.0);
        assert_eq!(widths, all);

        // 탭마다 마지막 열이 다르다 — 성공은 `시간`, 실패는 `이유`가 잔여를 먹는다
        let done = columns.effective(QueueFilter::Done, 2000.0);
        assert_eq!(done.len(), 6);
        assert_eq!(done.iter().sum::<f32>(), 2000.0);
        let error = columns.effective(QueueFilter::Error, 2000.0);
        assert_eq!(error.len(), 7);
        assert_eq!(error.iter().sum::<f32>(), 2000.0);
    }

    #[test]
    fn 경계_드래그는_왼쪽_열을_바꾸고_하한을_지킨다() {
        // plan D6 — 경계 k는 열 k−1의 폭을 바꾼다. 마지막 열은 핸들이 없어 여기 오지 않는다
        let mut columns = QueueColumns::default();
        columns.apply_drag(QueueFilter::All, 4, 30.0);
        assert_eq!(columns.effective(QueueFilter::All, 2000.0)[4], 84.0 + 30.0);

        // 최소 폭 아래로는 줄지 않는다
        columns.apply_drag(QueueFilter::All, 4, -1000.0);
        assert_eq!(
            columns.effective(QueueFilter::All, 2000.0)[4],
            crate::ui::list_details::MIN_COL_WIDTH
        );

        // **기본이 하한보다 좁은 열은 그 기본값이 하한**이다 — `방향`(34px)을 40px로 올리면
        // 저장했다 되살릴 때 화면이 넓어진다
        columns.apply_drag(QueueFilter::All, 0, -1000.0);
        assert_eq!(columns.effective(QueueFilter::All, 2000.0)[0], 34.0);
    }

    #[test]
    fn 성공과_실패_탭은_진행률과_상태_대신_시간을_세운다() {
        // 요청 — 끝난 것만 모이는 탭이라 진행률은 언제나 가득이고 상태는 언제나 같다.
        // 그 두 칸을 빼고 **언제 오갔는지**를 적는다 (FR-36)
        let 종류 = |filter| columns_for(filter).to_vec();

        assert_eq!(
            종류(QueueFilter::All),
            vec![
                QueueColumnKind::Direction,
                QueueColumnKind::Local,
                QueueColumnKind::Remote,
                QueueColumnKind::Server,
                QueueColumnKind::Size,
                QueueColumnKind::Progress,
                QueueColumnKind::State,
            ],
            "`전송 큐` 탭은 종전 일곱 열 그대로여야 한다"
        );
        assert_eq!(
            종류(QueueFilter::Done),
            vec![
                QueueColumnKind::Direction,
                QueueColumnKind::Local,
                QueueColumnKind::Remote,
                QueueColumnKind::Server,
                QueueColumnKind::Size,
                QueueColumnKind::Time,
            ]
        );
        assert_eq!(
            종류(QueueFilter::Error),
            vec![
                QueueColumnKind::Direction,
                QueueColumnKind::Local,
                QueueColumnKind::Remote,
                QueueColumnKind::Server,
                QueueColumnKind::Size,
                QueueColumnKind::Time,
                QueueColumnKind::Reason,
            ]
        );

        // 진행률·상태가 두 탭 어디에도 없어야 한다
        for filter in [QueueFilter::Done, QueueFilter::Error] {
            for 빠진_것 in [QueueColumnKind::Progress, QueueColumnKind::State] {
                assert!(
                    !종류(filter).contains(&빠진_것),
                    "{filter:?} 탭에 {빠진_것:?}이 남아 있다"
                );
            }
        }
        // `이유`는 실패 탭에만 선다 — 성공한 것에는 적을 사유가 없다
        assert!(종류(QueueFilter::Error).contains(&QueueColumnKind::Reason));
        assert!(!종류(QueueFilter::Done).contains(&QueueColumnKind::Reason));
        assert!(!종류(QueueFilter::All).contains(&QueueColumnKind::Reason));

        // 앞 다섯은 세 탭이 함께 쓴다 — 한 탭만 순서가 어긋나면 같은 자리가 다른 뜻이 된다
        let 공통 = 종류(QueueFilter::All)[..5].to_vec();
        for filter in [QueueFilter::Done, QueueFilter::Error] {
            assert_eq!(
                종류(filter)[..5],
                공통[..],
                "{filter:?} 탭의 앞 다섯이 어긋났다"
            );
        }
    }

    #[test]
    fn 탭마다_열_폭을_따로_기억한다() {
        // 열 구성이 달라 한 벌로는 자리가 어긋난다 — 성공 탭 여섯째를 끌었는데
        // 실패 탭 여섯째가 함께 움직이면 탭을 옮길 때마다 화면이 흔들린다
        let mut columns = QueueColumns::default();
        let 원래_전송큐 = columns.to_saved(QueueFilter::All);
        let 원래_실패 = columns.to_saved(QueueFilter::Error);

        columns.apply_drag(QueueFilter::Done, 1, 50.0);

        assert_eq!(
            columns.to_saved(QueueFilter::Done)[1],
            280.0 + 50.0,
            "끈 탭의 폭이 바뀌어야 한다"
        );
        assert_eq!(
            columns.to_saved(QueueFilter::All),
            원래_전송큐,
            "다른 탭의 폭이 함께 움직였다"
        );
        assert_eq!(
            columns.to_saved(QueueFilter::Error),
            원래_실패,
            "다른 탭의 폭이 함께 움직였다"
        );
    }

    #[test]
    fn 열_폭이_세션을_왕복한다() {
        // FR-11 — 파일 목록 열 폭과 같은 관례
        let mut columns = QueueColumns::default();
        columns.apply_drag(QueueFilter::All, 1, 40.0);
        columns.apply_drag(QueueFilter::Done, 2, -20.0);
        columns.apply_drag(QueueFilter::Error, 5, 25.0);
        let back = QueueColumns::from_saved(
            &columns.to_saved(QueueFilter::All),
            &columns.to_saved(QueueFilter::Done),
            &columns.to_saved(QueueFilter::Error),
        );
        assert_eq!(back, columns, "세 벌이 각각 왕복해야 한다");

        let 기본 = QueueColumns::default();
        let all = default_widths(QueueFilter::All);
        // 저장된 것이 없으면 기본값이다(옛 세션 파일)
        assert_eq!(QueueColumns::from_saved(&[], &[], &[]), 기본);
        // **옛 파일에는 `전송 큐` 몫만 있다** — 나머지 두 탭은 기본 폭으로 서야 한다
        let 옛것 = QueueColumns::from_saved(&all, &[], &[]);
        assert_eq!(옛것, 기본, "옛 세션이 두 탭의 폭을 흔들었다");
        // 개수가 모자라면 앞에서부터 받고 나머지는 기본값
        let 부분 = QueueColumns::from_saved(&[50.0, 60.0], &[], &[]);
        assert_eq!(부분.to_saved(QueueFilter::All)[..2], [50.0, 60.0]);
        assert_eq!(부분.to_saved(QueueFilter::All)[2..], all[2..]);
        // 유한하지 않은 값은 그 자리만 되돌리고, 하한 미만은 하한으로 올린다
        let 손상 = QueueColumns::from_saved(&[f32::NAN, 5.0], &[], &[]);
        assert_eq!(손상.to_saved(QueueFilter::All)[0], all[0]);
        assert_eq!(
            손상.to_saved(QueueFilter::All)[1],
            crate::ui::list_details::MIN_COL_WIDTH
        );
        // `방향`은 기본 34px이 곧 하한이라 그 값으로 되살아난다(왕복이 깨지지 않는다)
        assert_eq!(
            QueueColumns::from_saved(&[34.0], &[], &[]).to_saved(QueueFilter::All)[0],
            34.0
        );
    }

    #[test]
    fn 머리글_문구는_인벤토리_원문_그대로다() {
        let _guard =
            crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
        // 인벤토리 #37~#43
        let 문구 = |filter| {
            columns_for(filter)
                .iter()
                .map(|kind| kind.header())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            문구(QueueFilter::All),
            [
                "방향",
                "로컬 파일",
                "원격 파일",
                "서버",
                "크기",
                "진행률",
                "상태"
            ]
        );
        assert_eq!(crate::i18n::queue_filter_all(), "전체");
        assert_eq!(crate::i18n::queue_state_pending(), "대기 중");
        assert_eq!(crate::i18n::queue_state_done(), "완료");
        assert_eq!(crate::i18n::queue_state_active(), "전송 중");
    }

    /// 오늘 안에서 끝난 전송은 시각만 적는다 — 날짜를 늘 적으면 칸만 넓어진다
    #[test]
    fn 오늘_안의_전송은_시각만_적는다() {
        let today = 시각(2026, 8, 28, 14, 3, 21);
        let start = 파일시각(2026, 8, 28, 14, 3, 21);
        let end = 파일시각(2026, 8, 28, 14, 3, 48);
        assert_eq!(
            format_time_range(Some(start), Some(end), today),
            "14:03:21 ~ 14:03:48"
        );
    }

    /// 세션에서 되살아난 실패 항목은 며칠 전 것일 수 있다 — 날짜가 없으면 방금 실패한
    /// 것으로 오해한다
    #[test]
    fn 오늘이_아니면_날짜를_붙인다() {
        let today = 시각(2026, 8, 28, 9, 0, 0);
        let start = 파일시각(2026, 8, 27, 23, 59, 5);
        let end = 파일시각(2026, 8, 28, 0, 0, 12);
        // 자정을 걸친 전송 — 시작만 어제라 그쪽에만 날짜가 붙는다
        assert_eq!(
            format_time_range(Some(start), Some(end), today),
            "08-27 23:59:05 ~ 00:00:12"
        );

        // 둘 다 다른 날이면 둘 다 붙는다
        let 어제만 = 파일시각(2026, 8, 27, 10, 0, 0);
        assert_eq!(
            format_time_range(Some(어제만), Some(start), today),
            "08-27 10:00:00 ~ 08-27 23:59:05"
        );
    }

    /// 아직 끝나지 않았거나 시각을 모르는 갈래
    #[test]
    fn 모르는_시각은_비우거나_물결로_적는다() {
        let today = 시각(2026, 8, 28, 14, 0, 0);
        let start = 파일시각(2026, 8, 28, 14, 3, 21);

        // 시작만 안다 — 끝을 비워 둔다
        assert_eq!(format_time_range(Some(start), None, today), "14:03:21 ~");
        // 둘 다 모르면 크기를 모를 때와 같은 글자다
        assert_eq!(format_time_range(None, None, today), UNKNOWN);
        // 0은 FILETIME으로 풀리지 않아 모르는 것과 같다
        assert_eq!(format_time_range(Some(0), Some(0), today), UNKNOWN);
    }

    /// 시계가 뒤로 조정돼 끝이 시작보다 앞서도 **값을 고치지 않는다** —
    /// 화면이 사실과 다른 것을 지어내는 것보다 어긋난 값을 그대로 보이는 편이 낫다
    #[test]
    fn 끝이_시작보다_앞서도_그대로_적는다() {
        let today = 시각(2026, 8, 28, 14, 0, 0);
        let 늦은 = 파일시각(2026, 8, 28, 14, 3, 48);
        let 이른 = 파일시각(2026, 8, 28, 14, 3, 21);
        assert_eq!(
            format_time_range(Some(늦은), Some(이른), today),
            "14:03:48 ~ 14:03:21"
        );
    }

    /// 시험용 `LocalTime` — 시계에 기대지 않는다
    fn 시각(y: u16, mo: u16, d: u16, h: u16, mi: u16, se: u16) -> LocalTime {
        LocalTime {
            year: y,
            month: mo,
            day: d,
            hour: h,
            minute: mi,
            second: se,
        }
    }

    /// 그 **로컬** 시각을 가리키는 FILETIME을 만든다.
    ///
    /// 로컬 → UTC 변환을 시험이 직접 하지 않고 `TzSpecificLocalTimeToSystemTime`에 맡긴다 —
    /// 시간대 오프셋을 손으로 빼면 서머타임이 있는 곳에서 하루가 어긋난다
    fn 파일시각(y: u16, mo: u16, d: u16, h: u16, mi: u16, se: u16) -> u64 {
        use windows::Win32::Foundation::SYSTEMTIME;
        use windows::Win32::System::Time::{SystemTimeToFileTime, TzSpecificLocalTimeToSystemTime};
        let local = SYSTEMTIME {
            wYear: y,
            wMonth: mo,
            wDay: d,
            wHour: h,
            wMinute: mi,
            wSecond: se,
            ..Default::default()
        };
        // 안전성: 인자가 모두 스택 소유다. 실패하면 0(= 모르는 시각)으로 둔다
        unsafe {
            let mut utc = Default::default();
            if TzSpecificLocalTimeToSystemTime(None, &local, &mut utc).is_err() {
                return 0;
            }
            let mut ft = Default::default();
            if SystemTimeToFileTime(&utc, &mut ft).is_err() {
                return 0;
            }
            u64::from(ft.dwLowDateTime) | (u64::from(ft.dwHighDateTime) << 32)
        }
    }
    #[test]
    fn 얼룩은_거른_뒤의_홀수_자리다() {
        // Acceptance ⑥ — 원본은 거른 목록의 0부터 센 자리 번호가 홀수인 행을 칠한다 (`:721`)
        assert!(!stripe(0));
        assert!(stripe(1));
        assert!(!stripe(2));
        assert!(stripe(3));
    }

    #[test]
    fn 크기와_속도_표기가_원본_꼴이다() {
        // 크기는 파일 목록과 같은 규칙이다 — 소수 둘째자리 + KB·MB·GB (2026-08-18)
        assert_eq!(format_size(12 * 1024), "12.00 KB");
        assert_eq!(format_size(900 * 1024), "900.00 KB");
        // MB·GB로 올라간다 — KB에 고정하면 `1,887,437 KB` 같은 수가 나온다 (2026-08-16 검토)
        assert_eq!(format_size(1_884_160), "1.80 MB");
        assert_eq!(format_size(2 * 1024 * 1024 * 1024), "2.00 GB");
        assert_eq!(format_size(1), "0.01 KB", "1KB 미만도 한 칸은 채운다");
        // 큐에서만 0이 "모른다"다 — 파일 목록의 같은 0은 빈 파일이라 `0.00 KB`다
        assert_eq!(format_size(0), "—", "크기를 모르면 표기가 없다");
        assert_eq!(crate::panel::file_list::format_size(0), "0.00 KB");

        assert_eq!(format_speed(13_002_342), "12.4 MB/s");
        assert_eq!(format_speed(2048), "2.0 KB/s");
        assert_eq!(format_speed(512), "512 B/s");
        // 로컬 네트워크·SSD 사이에서는 GB/s가 실제로 나온다 (T21 Edge Case)
        assert_eq!(format_speed(2 * 1024 * 1024 * 1024), "2.0 GB/s");
    }

    fn queue_with_two_sites() -> (TransferQueue, SiteStore, SiteId, SiteId) {
        let mut sites = SiteStore::new();
        let first = sites.add("web-prod");
        let second = sites.add("cdn-assets");
        let mut queue = TransferQueue::new();
        for _ in 0..3 {
            queue.enqueue(
                first,
                TransferDirection::Upload,
                PathBuf::from(r"C:\a.js"),
                RemotePath::new("/a.js"),
                1024,
            );
        }
        let done = queue.enqueue(
            second,
            TransferDirection::Download,
            PathBuf::from(r"C:\b.log"),
            RemotePath::new("/b.log"),
            2048,
        );
        queue.update(done, TransferState::Done);
        (queue, sites, first, second)
    }

    #[test]
    fn 필터와_연결별_탭이_함께_걸린다() {
        // Acceptance ④·⑤ — 성공·실패 탭이 같은 집합을 거르고, 연결별 탭이 그 위에 얹힌다
        let (queue, _, first, second) = queue_with_two_sites();
        assert_eq!(visible_items(&queue, QueueFilter::All, None).len(), 4);
        assert_eq!(
            visible_items(&queue, QueueFilter::All, Some(first)).len(),
            3
        );
        assert_eq!(visible_items(&queue, QueueFilter::Done, None).len(), 1);
        assert_eq!(
            visible_items(&queue, QueueFilter::Done, Some(first)).len(),
            0,
            "그 사이트에는 끝난 것이 없다"
        );
        assert_eq!(
            visible_items(&queue, QueueFilter::Done, Some(second)).len(),
            1
        );
    }

    #[test]
    fn 큐가_비면_그릴_행이_없다() {
        // plan Edge Case — 머리글만 남는다
        let queue = TransferQueue::new();
        assert!(visible_items(&queue, QueueFilter::All, None).is_empty());
    }

    #[test]
    fn 사라진_항목은_선택에서_빠진다() {
        // Acceptance ⑤ — `✕`(끝난 항목 지우기)·사이트 삭제로 항목이 없어지면 죈다.
        // 기준점이 사라졌으면 기준점도 함께 비운다
        let (mut queue, _, _, _) = queue_with_two_sites();
        let 살아있는 = visible_items(&queue, QueueFilter::All, None);
        let ids: Vec<TransferId> = 살아있는.iter().map(|item| item.id).collect();
        let 고른것: HashSet<TransferId> = ids.iter().copied().collect();

        queue.remove(&[ids[0], ids[1]]);
        let 남은것 = visible_items(&queue, QueueFilter::All, None);
        let (죈것, 기준) = prune_selection(&고른것, Some(ids[0]), &남은것);
        assert_eq!(죈것.len(), 2, "지운 둘이 선택에 남았다");
        assert!(!죈것.contains(&ids[0]) && !죈것.contains(&ids[1]));
        assert_eq!(기준, None, "사라진 기준점이 남았다");

        // 살아 있는 기준점은 그대로다
        let (_, 살아있는기준) = prune_selection(&고른것, Some(ids[2]), &남은것);
        assert_eq!(살아있는기준, Some(ids[2]));
    }

    #[test]
    fn 유효_선택은_고른_것_안이면_전체_밖이면_그_행이다() {
        // Acceptance ④-b — 메뉴는 우클릭한 **그 프레임에 바로** 그려지는데 선택 대입은
        // 행을 다 그린 뒤에 오므로, 그 프레임의 메뉴는 옛 선택을 본다. 이 계산이 그 간극을 메운다
        let (queue, _, _, _) = queue_with_two_sites();
        let items = visible_items(&queue, QueueFilter::All, None);
        let ids: Vec<TransferId> = items.iter().map(|item| item.id).collect();

        let 번호 = |대상: Vec<&TransferItem>| -> Vec<TransferId> {
            대상.iter().map(|item| item.id).collect()
        };

        // 고른 것 안의 행 → 선택 전체, **보이는 목록의 차례로**
        let 고른것: HashSet<TransferId> = [ids[2], ids[0]].into_iter().collect();
        assert_eq!(
            번호(effective_selection(&고른것, items[0], &items)),
            vec![ids[0], ids[2]],
            "고른 것 안을 우클릭했는데 대상이 선택 전체가 아니다"
        );
        assert_eq!(
            번호(effective_selection(&고른것, items[2], &items)),
            vec![ids[0], ids[2]],
            "같은 선택 안이면 어느 행을 눌러도 대상이 같아야 한다"
        );

        // 고른 것 밖의 행 → 그 행 하나
        assert_eq!(
            번호(effective_selection(&고른것, items[1], &items)),
            vec![ids[1]]
        );
        // 아무것도 고르지 않았어도 그 행 하나 — 빈 대상이 나가지 않는다
        assert_eq!(
            번호(effective_selection(&HashSet::new(), items[1], &items)),
            vec![ids[1]]
        );
    }

    #[test]
    fn 메뉴는_고른_것_전부의_상태를_본다() {
        // Acceptance ①·③ — 「하나라도」 규칙. 섞인 선택에서는 `전송 취소`와 `삭제`가
        // 나란히 선다(둘은 하는 일이 다르다 — 취소는 `취소됨`으로 남기고 삭제는 지운다)
        use RowMenuItem::*;
        let 실패 = TransferState::Error {
            message: "550".to_owned(),
        };

        // 대기 + 실패 — 다시 시도(실패 때문)·전송 취소(대기 때문)·삭제(실패 때문)가 모두 선다
        assert_eq!(
            row_menu_items(&[TransferState::Wait, 실패.clone()], true),
            vec![Retry, Cancel, RetryAll, Remove, RemoveAll]
        );
        // 완료만 여럿 — 다시 걸 것도 그만둘 것도 없다
        assert_eq!(
            row_menu_items(&[TransferState::Done, TransferState::Done], false),
            vec![Remove, RemoveAll]
        );
        // 대기만 여럿 — 삭제는 서지 않는다(`전송 취소`가 그 자리를 맡는다)
        assert_eq!(
            row_menu_items(&[TransferState::Wait, TransferState::Wait], false),
            vec![Cancel, RemoveAll]
        );
        // 빈 선택은 있을 수 없지만(대상이 최소 하나다) 들어와도 터지지 않는다
        assert_eq!(row_menu_items(&[], false), vec![RemoveAll]);
    }

    #[test]
    fn 행_메뉴는_탭이_아니라_행_상태가_정한다() {
        // 2026-08-18 사용자 결정(D5) — `전송 취소`와 `삭제`는 동작이 같아 한 쪽만 보인다
        use RowMenuItem::*;
        let 실패 = TransferState::Error {
            message: "550".to_owned(),
        };

        assert_eq!(
            row_menu_items(std::slice::from_ref(&실패), true),
            vec![Retry, RetryAll, Remove, RemoveAll]
        );
        assert_eq!(
            row_menu_items(&[TransferState::Wait], true),
            vec![Cancel, RetryAll, RemoveAll],
            "진행 중·대기에는 `삭제`가 없다 — 그 자리는 `전송 취소`가 맡는다"
        );
        assert_eq!(
            row_menu_items(&[TransferState::Active { sent: 1, speed: 1 }], true),
            vec![Cancel, RetryAll, RemoveAll]
        );
        assert_eq!(
            row_menu_items(&[TransferState::Done], true),
            vec![RetryAll, Remove, RemoveAll]
        );

        // 보이는 목록에 실패가 없으면 `전체 다시 시도`를 내지 않는다
        assert_eq!(
            row_menu_items(&[TransferState::Done], false),
            vec![Remove, RemoveAll]
        );
        assert_eq!(
            row_menu_items(&[TransferState::Wait], false),
            vec![Cancel, RemoveAll]
        );
    }

    /// 취소한 줄은 실패 줄과 **같은 넷**을 든다 — 목록에 남기기로 한 이유가 다시 거는 것이다
    #[test]
    fn 취소한_줄의_메뉴는_실패_줄과_같다() {
        use RowMenuItem::*;
        assert_eq!(
            row_menu_items(&[TransferState::Cancelled], true),
            vec![Retry, RetryAll, Remove, RemoveAll]
        );
    }

    /// 목록에 취소분만 있어도 `전체 다시 시도`가 선다 — `retry`가 그것을 되살리므로
    /// 눌러 일이 일어난다
    #[test]
    fn 취소분만_있어도_전체_다시_시도가_선다() {
        use RowMenuItem::*;
        // `has_retryable_in_view` 판정과 같은 식이다(`show`가 목록 전량에서 계산한다)
        let 목록 = [TransferState::Cancelled];
        let 다시_걸_것이_있다 = 목록.iter().any(|state| state.is_retryable());
        assert!(다시_걸_것이_있다);
        assert_eq!(
            row_menu_items(&[TransferState::Cancelled], 다시_걸_것이_있다),
            vec![Retry, RetryAll, Remove, RemoveAll]
        );
    }

    fn 취소된_항목() -> TransferItem {
        let mut queue = crate::remote::queue::TransferQueue::new();
        let id = queue.enqueue(
            crate::remote::types::SiteId(1),
            crate::remote::connection::TransferDirection::Upload,
            std::path::PathBuf::from(r"C:\그만둔.zip"),
            crate::remote::types::RemotePath::new("/그만둔.zip"),
            100,
        );
        queue.cancel(id);
        queue.get(id).expect("항목").clone()
    }

    #[test]
    fn 행_메뉴_문구는_카탈로그를_거친다() {
        let _guard =
            crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
        // 사용자 요청 원문 그대로다 — `모두 …`가 아니라 `전체 …`
        assert_eq!(crate::i18n::queue_retry(), "다시 시도");
        assert_eq!(crate::i18n::queue_retry_all(), "전체 다시 시도");
        assert_eq!(crate::i18n::queue_cancel(), "전송 취소");
        assert_eq!(crate::i18n::queue_remove(), "삭제");
        assert_eq!(crate::i18n::queue_remove_all(), "전체 삭제");
    }

    fn 한_항목(state: TransferState) -> TransferItem {
        let mut queue = TransferQueue::new();
        let id = queue.enqueue(
            SiteId(1),
            TransferDirection::Upload,
            PathBuf::from(r"C:\a.txt"),
            RemotePath::new("/a.txt"),
            100,
        );
        queue.update(id, state);
        queue.get(id).expect("항목").clone()
    }

    #[test]
    fn 상태_문구와_색이_상태별로_갈린다() {
        let _guard =
            crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
        assert_eq!(
            state_text(&한_항목(TransferState::Wait), 3),
            ("대기 중".to_owned(), QueueTone::Muted)
        );
        assert_eq!(
            state_text(
                &한_항목(TransferState::Active {
                    sent: 10,
                    speed: 13_002_342,
                }),
                3
            ),
            ("전송 중 · 12.4 MB/s".to_owned(), QueueTone::Accent)
        );
        assert_eq!(
            state_text(&한_항목(TransferState::Active { sent: 0, speed: 0 }), 3).0,
            "전송 중"
        );
        assert_eq!(
            state_text(&한_항목(TransferState::Done), 3),
            ("완료".to_owned(), QueueTone::Ok)
        );
        assert_eq!(
            state_text(
                &한_항목(TransferState::Error {
                    message: "550 권한 거부".to_owned(),
                }),
                3
            ),
            ("550 권한 거부".to_owned(), QueueTone::Error)
        );
    }

    #[test]
    fn 자동_재시도로_다시_도는_항목은_회차를_보인다() {
        let _guard =
            crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
        let mut queue = TransferQueue::new();
        let id = queue.enqueue(
            SiteId(1),
            TransferDirection::Upload,
            PathBuf::from(r"C:\a.txt"),
            RemotePath::new("/a.txt"),
            100,
        );
        queue.update(
            id,
            TransferState::Error {
                message: "550 실패".to_owned(),
            },
        );
        assert!(queue.retry_automatically(id, 3, 0.0));
        let item = queue.get(id).expect("항목").clone();
        assert_eq!(state_text(&item, 3).0, "대기 중 · 재시도 1/3");
        queue.update(id, TransferState::Active { sent: 0, speed: 0 });
        let item = queue.get(id).expect("항목").clone();
        assert_eq!(state_text(&item, 3).0, "전송 중 · 재시도 1/3");
        queue.update(id, TransferState::Done);
        let item = queue.get(id).expect("항목").clone();
        assert_eq!(state_text(&item, 3).0, "완료");
    }

    #[test]
    fn 진행_막대_색이_상태별로_갈린다() {
        assert_eq!(bar_tone(&TransferState::Wait), QueueTone::Accent);
        assert_eq!(bar_tone(&TransferState::Done), QueueTone::Ok);
        assert_eq!(
            bar_tone(&TransferState::Error {
                message: String::new()
            }),
            QueueTone::Error
        );
    }

    #[test]
    fn 연결별_탭의_점은_실패한_사이트만_빨강이다() {
        assert_eq!(site_dot_tone(&[SiteId(1)], SiteId(1)), QueueTone::Error);
        assert_eq!(site_dot_tone(&[SiteId(1)], SiteId(2)), QueueTone::Ok);
        assert_eq!(site_dot_tone(&[], SiteId(1)), QueueTone::Ok);
    }

    #[test]
    fn 클릭은_단독_ctrl은_토글_shift는_범위다() {
        let (queue, _, _, _) = queue_with_two_sites();
        let items = visible_items(&queue, QueueFilter::All, None);
        let ids: Vec<TransferId> = items.iter().map(|item| item.id).collect();
        let 빈것 = HashSet::new();
        let one = |id| std::iter::once(id).collect::<HashSet<_>>();

        let (단독, 기준) = select_rows(&빈것, None, &items, 1, (false, false));
        assert_eq!(단독, one(ids[1]));
        assert_eq!(기준, Some(ids[1]));

        let (더한것, _) = select_rows(&단독, 기준, &items, 3, (true, false));
        assert_eq!(더한것.len(), 2);
        assert!(더한것.contains(&ids[1]) && 더한것.contains(&ids[3]));
        let (뺀것, _) = select_rows(&더한것, Some(ids[3]), &items, 1, (true, false));
        assert_eq!(뺀것, one(ids[3]));

        let (범위, 기준그대로) = select_rows(&단독, Some(ids[1]), &items, 3, (false, true));
        assert_eq!(범위.len(), 3, "1~3 세 줄이 잡혀야 한다");
        assert!(범위.contains(&ids[1]) && 범위.contains(&ids[2]) && 범위.contains(&ids[3]));
        assert_eq!(
            기준그대로,
            Some(ids[1]),
            "범위 선택은 기준점을 옮기지 않는다"
        );

        let (기준없음, _) = select_rows(&빈것, None, &items, 2, (false, true));
        assert_eq!(기준없음, one(ids[2]));
    }

    #[test]
    fn 이유_열은_취소를_사용자_취소로_적는다() {
        let _guard =
            crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
        let (취소, 취소색) = reason_text(&TransferState::Cancelled);
        assert_eq!(취소, "사용자 취소");
        let (실패, 실패색) = reason_text(&TransferState::Error {
            message: "550 권한 거부".to_owned(),
        });
        assert_eq!(실패, "550 권한 거부", "서버가 준 사유는 그대로 적는다");
        assert_ne!(취소색, 실패색, "같은 탭에 섞이므로 색으로 갈린다");
        assert_eq!(
            reason_text(&TransferState::Done).0,
            "",
            "사유가 없는 상태는 빈칸이다"
        );
    }

    #[test]
    fn 상태_열은_취소를_취소됨으로_적는다() {
        let _guard =
            crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
        assert_eq!(state_text(&취소된_항목(), 3).0, "취소됨");
    }
}
