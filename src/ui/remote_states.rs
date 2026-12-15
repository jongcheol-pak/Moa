//! 원격 탭의 단계별 화면과 호스트 키 확인 대화 (FR-30·FR-32·D15).
//!
//! 원격 탭은 연결 상태에 따라 **본문이 통째로 달라진다** — 아직 연결하지 않았으면 안내 문구,
//! 연결 중이면 자리 표시 막대, 실패했으면 사유와 조치 버튼, 연결됐으면 보통의 파일 목록이다.
//!
//! 넷을 하나의 상태 머신 컴포넌트로 묶지 않는다 — 레이아웃이 전혀 달라 묶으면 분기가 함수 안으로
//! 옮겨질 뿐이고, 어느 화면을 고치는지 한눈에 보이지 않게 된다 (plan T10 비추상화 선언).
//!
//! **조작은 값으로 돌려주고 여기서 실행하지 않는다** — 기존 패널 규약과 같다.
use std::sync::mpsc::{Receiver, Sender, channel};

use crate::panel::tabs::TabPhase;
use crate::remote::hostkey::{HostKeyCheck, HostKeyDecision};
use crate::remote::sftp::HostKeyPrompt;
use crate::remote::sites::SiteStore;
use crate::remote::types::{FailureKind, Protocol, SiteId};

// ── 시각 토큰 (plan `## 시각 요소 분해` 1:1, 96DPI 기준 고정 px) ──
/// 호스트 키 확인 대화의 본문 폭 — SHA256 지문 한 줄이 접히지 않는 너비
const HOSTKEY_BODY_WIDTH: f32 = 460.0;
/// 호스트 키 확인 대화의 제목 글꼴 크기 — 다른 확인 대화와 같은 값
const HOSTKEY_TITLE_FONT_PX: f32 = 16.0;

/// 배지 높이 (README §4)
const BADGE_HEIGHT: f32 = 15.0;
/// 배지 좌우 여백
const BADGE_PAD_X: f32 = 5.0;
/// 배지 글자 크기
const BADGE_TEXT_PX: f32 = 11.0;
/// 배지와 그 앞 이름 사이 간격
const BADGE_GAP: f32 = 4.0;
/// 배지 안 상태 점 지름
const BADGE_DOT: f32 = 5.0;

/// 연결 중 자리 표시 막대 수 (README §4)
pub(crate) const SKELETON_BARS: usize = 8;
/// 막대 하나의 높이
pub(crate) const SKELETON_BAR_HEIGHT: f32 = 12.0;
/// 막대 사이 간격
pub(crate) const SKELETON_GAP: f32 = 6.0;
/// 막대 묶음 위 여백
pub(crate) const SKELETON_TOP: f32 = 14.0;
pub(crate) const SKELETON_FILL: u32 = 0x26_26_26;

/// 실패 화면의 아이콘 원 지름 (HTML:245)
const FAIL_ICON_SIZE: f32 = 34.0;
/// 실패 화면 요소 사이 간격
const FAIL_GAP: f32 = 14.0;
/// 실패 화면 좌우 여백
const FAIL_PAD_X: f32 = 28.0;
/// 실패 화면 버튼 높이·좌우 여백 (HTML:249)
const FAIL_BUTTON_HEIGHT: f32 = 28.0;
const FAIL_BUTTON_PAD_X: f32 = 16.0;
/// 사유 문구가 길 때 보일 최대 줄 수 — 그보다 길면 말줄임한다
const FAIL_REASON_MAX_ROWS: usize = 3;

/// `서버 로그 보기` 글자 크기 — 버튼보다 한 단계 작다
const VIEW_LOG_FONT_PX: f32 = 12.0;

/// 연결 중 취소 버튼 높이·좌우 여백 (HTML:228)
const CANCEL_BUTTON_HEIGHT: f32 = 22.0;
const CANCEL_PAD_X: f32 = 10.0;

/// 미연결 원격 패널의 항목 수 표기 (인벤토리 #95)
pub const UNKNOWN_COUNT: &str = "—";

// ── 화면 문구 (인벤토리 원문 그대로 — 여기서 다듬으면 화면과 명세가 갈린다) ──
/// 미연결 탭 안내 첫 줄 (인벤토리 #14). `sftp://호스트`만 다른 색이라 셋으로 나눠 든다
pub(crate) const EMPTY_HINT_SCHEME: &str = "sftp://호스트";

/// 원격 화면이 함께 보는 읽기 전용 상태 — 사이트 목록과 **지금 연결된 사이트들**.
///
/// 탭 스트립·드롭다운·패널이 같은 두 값을 필요로 해서 한 묶음으로 나른다. 따로 넘기면
/// 화면을 거칠 때마다 인자가 둘씩 늘고, 한쪽만 전달하는 실수가 생긴다.
///
/// **연결 자체(`ConnectionManager`)는 넘기지 않는다** — 화면이 알아야 하는 것은
/// "이 사이트에 연결이 있는가" 하나뿐이라, 연결 계층까지 알게 하면 의존만 넓어진다
#[derive(Clone, Copy)]
pub struct RemoteView<'a> {
    pub sites: &'a SiteStore,
    pub connected: &'a [SiteId],
    /// 원격 트리가 읽어 둔 하위 폴더들 (T24) — 트리는 여기서 읽기만 한다
    pub tree: &'a crate::remote::tree_cache::TreeCache,
}

impl RemoteView<'_> {
    /// 그 사이트에 지금 연결이 열려 있는가 — 상태 점이 이것으로 갈린다
    pub fn is_connected(&self, site: SiteId) -> bool {
        self.connected.contains(&site)
    }
}

/// 실패 화면에서 사용자가 고른 것
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailedAction {
    Retry,
    OpenSettings,
    ViewLog,
}

/// 탭 배지에 보일 문구 (인벤토리 #11~13).
///
/// 연결됐을 때는 **프로토콜 이름 그대로**다 — 사용자가 이 탭이 어느 방식으로 붙어 있는지를
/// 한눈에 알아야 한다(같은 서버에 ftp와 sftp로 각각 붙을 수 있다).
pub fn badge_label(phase: &TabPhase, protocol: Protocol) -> &'static str {
    match phase {
        TabPhase::Ok => protocol.label(),
        TabPhase::Connecting => crate::i18n::remote_connecting(),
        // 실패한 탭도 "연결이 없는" 상태다 — 사유는 본문이 보인다
        TabPhase::New | TabPhase::Error { .. } => crate::i18n::remote_not_connected(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeTone {
    Live,
    Busy,
    Idle,
}

pub fn badge_tone(phase: &TabPhase) -> BadgeTone {
    match phase {
        TabPhase::Ok => BadgeTone::Live,
        TabPhase::Connecting => BadgeTone::Busy,
        TabPhase::New | TabPhase::Error { .. } => BadgeTone::Idle,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum RemoteScreen {
    Hint,
    Reconnect,
    Connecting,
    Failed { detail: String, kind: FailureKind },
    Loading,
    List,
}

pub fn remote_screen(phase: Option<&TabPhase>, site_known: bool, loading: bool) -> RemoteScreen {
    match phase {
        Some(TabPhase::New) if site_known => RemoteScreen::Reconnect,
        Some(TabPhase::New) => RemoteScreen::Hint,
        Some(TabPhase::Connecting) => RemoteScreen::Connecting,
        Some(TabPhase::Error { message, kind }) => RemoteScreen::Failed {
            detail: failure_reason(message, *kind),
            kind: *kind,
        },
        Some(TabPhase::Ok) | None if loading => RemoteScreen::Loading,
        Some(TabPhase::Ok) | None => RemoteScreen::List,
    }
}

/// 실패 화면의 사유 문구 — 서버가 준 것에 **그 갈래에 맞는** 안내를 덧붙인다 (인벤토리 #17).
///
/// 서버가 아무 말도 하지 않았으면 빈 줄만 남으므로 일반 문구로 메운다 (plan Edge Case).
///
/// 갈래를 모르는 실패(`Other`)에는 아무것도 덧붙이지 않는다 — **짐작으로 원인을 대느니
/// 사유만 보이는 편이 낫다**. 틀린 원인을 지목하면 사용자는 맞는 설정을 바꿔 보게 된다
pub fn failure_reason(detail: &str, kind: FailureKind) -> String {
    let detail = detail.trim();
    let body = if detail.is_empty() {
        crate::i18n::remote_fail_reason_fallback()
    } else {
        detail
    };
    match kind {
        // 끊김만 사유 **앞**에 선다 — 나머지는 사유를 읽은 뒤 무엇을 고칠지 덧붙이는 자리인데,
        // 이것은 고칠 것을 지목하는 말이 아니라 무슨 일이 일어났는지를 먼저 알리는 말이다
        FailureKind::LinkLost => format!("{} — {body}", crate::i18n::remote_fail_lost()),
        FailureKind::Connect => format!("{body} {}", crate::i18n::remote_fail_reason_hint()),
        FailureKind::Auth => format!("{body} {}", crate::i18n::remote_fail_hint_auth()),
        FailureKind::HostKey => format!("{body} {}", crate::i18n::remote_fail_hint_hostkey()),
        FailureKind::Other => body.to_owned(),
    }
}

/// 워커가 올린 지문 확인 요청 — 화면이 대화를 띄우고 답을 돌려준다
struct HostKeyRequest {
    /// 어느 서버인가 (`호스트:포트`)
    host: String,
    check: HostKeyCheck,
    /// 결정을 돌려보낼 통로. **이것이 버려지면 워커는 거절로 읽는다**
    reply: Sender<HostKeyDecision>,
}

/// 연결 워커와 확인 대화를 잇는 통로 (D15).
///
/// `remote`는 화면을 모르고, 화면은 워커 스레드에서 그릴 수 없다 — 그래서 워커가 요청을 채널로
/// 올리고 **그 자리에서 답을 기다린다**. 기다리는 것은 그 연결의 워커 하나뿐이라 다른 연결과
/// 로컬 탐색은 그대로 돈다 (NFR-11).
///
/// **자동 수락 경로가 없다**: 통로가 끊기거나(앱 종료) 화면이 사라지면 거절로 떨어진다.
pub struct HostKeyGate {
    tx: Sender<HostKeyRequest>,
    rx: Receiver<HostKeyRequest>,
    /// 지금 대화로 떠 있는 요청 — 사용자가 고를 때까지 여기 머문다
    pending: Option<HostKeyRequest>,
}

impl Default for HostKeyGate {
    fn default() -> HostKeyGate {
        HostKeyGate::new()
    }
}

impl HostKeyGate {
    pub fn new() -> HostKeyGate {
        let (tx, rx) = channel();
        HostKeyGate {
            tx,
            rx,
            pending: None,
        }
    }

    /// SFTP 세션에 넘길 확인 통로를 만든다. `host`는 대화에 그대로 보인다
    pub fn prompt(&self, host: String) -> HostKeyPrompt {
        let tx = self.tx.clone();
        Box::new(move |check: &HostKeyCheck| {
            let (reply, answer) = channel();
            let request = HostKeyRequest {
                host: host.clone(),
                check: check.clone(),
                reply,
            };
            if tx.send(request).is_err() {
                // 물을 곳이 없으면 거절이다 — 조용히 수락하는 경로를 두지 않는다 (D15)
                return HostKeyDecision::Reject;
            }
            // 사용자가 고를 때까지 이 연결의 워커만 기다린다.
            // 앱이 닫히면 회신 통로가 끊겨 거절이 된다 (plan Edge Case: 대화 중 앱 종료 → 연결 취소)
            answer.recv().unwrap_or(HostKeyDecision::Reject)
        })
    }

    pub fn question(&mut self) -> Option<(String, HostKeyCheck)> {
        if self.pending.is_none() {
            self.pending = self.rx.try_recv().ok();
        }
        let request = self.pending.as_ref()?;
        if request.check == HostKeyCheck::Match {
            self.answer(HostKeyDecision::Accept);
            return None;
        }
        Some((request.host.clone(), request.check.clone()))
    }

    pub fn answer(&mut self, decision: HostKeyDecision) {
        let _ = self.resolve(|_, _| Some(decision));
    }

    /// 확인 대화가 떠 있는가 — 모달이 뜬 동안 단축키를 받지 않기 위해 호출부가 본다
    pub fn is_open(&self) -> bool {
        self.pending.is_some()
    }

    /// 요청 수신 → 사용자 결정 → 워커 회신의 순서만 담는다.
    ///
    /// 묻는 방법을 인자로 받는 이유: 대화 그리기는 화면이 있어야 하지만 **이 순서 자체는
    /// 서버도 화면도 없이 검증돼야 한다** — 회신이 끊기면 워커가 영영 기다린다
    fn resolve(
        &mut self,
        ask: impl FnOnce(&str, &HostKeyCheck) -> Option<HostKeyDecision>,
    ) -> Option<HostKeyDecision> {
        if self.pending.is_none() {
            self.pending = self.rx.try_recv().ok();
        }
        let request = self.pending.as_ref()?;
        let decision = ask(&request.host, &request.check)?;
        let request = self.pending.take()?;
        // 워커가 그 사이 사라졌으면 보낼 곳이 없다 — 조용히 넘어간다
        let _ = request.reply.send(decision);
        Some(decision)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 배지_문구는_단계별로_정해져_있다() {
        // 인벤토리 #11~13 — 문구가 바뀌면 화면과 명세가 갈린다.
        // `badge_label`이 카탈로그를 그대로 돌려주므로 **원문 리터럴**과 견줘야 한다 —
        // 같은 함수끼리 견주면 문구가 무엇으로 바뀌어도 통과한다
        let _guard =
            crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
        assert_eq!(badge_label(&TabPhase::Ok, Protocol::Sftp), "sftp");
        assert_eq!(badge_label(&TabPhase::Ok, Protocol::Ftps), "ftps");
        assert_eq!(badge_label(&TabPhase::Ok, Protocol::Ftp), "ftp");
        assert_eq!(
            badge_label(&TabPhase::Connecting, Protocol::Sftp),
            "연결 중…"
        );
        assert_eq!(badge_label(&TabPhase::New, Protocol::Sftp), "연결 없음");
        // 실패한 탭도 연결이 없는 상태다 — 사유는 본문이 보인다
        assert_eq!(
            badge_label(
                &TabPhase::Error {
                    message: "530".to_owned(),
                    kind: FailureKind::Auth
                },
                Protocol::Sftp
            ),
            "연결 없음"
        );
    }

    #[test]
    fn 미연결_안내_문구는_원문_그대로다() {
        // 인벤토리 #14·#15 — 색을 나누느라 셋으로 쪼갠 첫 줄도 이어 붙이면 원문과 같아야 한다.
        // 카탈로그를 거쳐도 한국어 값은 원문이어야 하므로 언어를 고정한다
        let _guard =
            crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
        let first = format!(
            "{}{EMPTY_HINT_SCHEME}{}",
            crate::i18n::remote_hint_head(),
            crate::i18n::remote_hint_tail()
        );
        // 조사는 앞말에 붙여 쓴다 — 종전에는 `호스트 를`로 떨어져 있었다 (2026-08-16 검토)
        assert_eq!(first, "주소창에 sftp://호스트를 입력해 연결하세요");
        assert_eq!(
            crate::i18n::remote_hint_drag(),
            "사이드바의 사이트를 이 탭으로 끌어다 놓아도 됩니다"
        );
    }

    #[test]
    fn 실패_화면과_취소_문구는_원문_그대로다() {
        let _guard =
            crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
        // 인벤토리 #16~21 — 다듬으면 화면과 명세가 갈린다
        assert_eq!(crate::i18n::remote_fail_title(), "연결하지 못했습니다");
        assert_eq!(
            crate::i18n::remote_fail_reason_hint(),
            "암호화 설정이 서버와 다를 수도 있습니다."
        );
        assert_eq!(crate::i18n::remote_fail_retry(), "재시도");
        assert_eq!(crate::i18n::remote_fail_settings(), "설정 열기");
        assert_eq!(crate::i18n::remote_fail_view_log(), "서버 로그 보기");
        assert_eq!(crate::i18n::cancel(), "취소");
    }

    #[test]
    fn 실패_사유가_비면_일반_문구로_메운다() {
        let _guard =
            crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
        // 서버가 아무 말도 하지 않으면 빈 줄만 남는다 (plan Edge Case)
        let empty = failure_reason("   ", FailureKind::Connect);
        assert!(empty.starts_with("서버가 응답하지 않았습니다."), "{empty}");
        assert!(empty.ends_with("암호화 설정이 서버와 다를 수도 있습니다."));

        // 사유가 있으면 그대로 두고 안내만 덧붙인다
        let given = failure_reason("530 Login incorrect", FailureKind::Connect);
        assert!(given.starts_with("530 Login incorrect"));
        assert!(given.ends_with("암호화 설정이 서버와 다를 수도 있습니다."));
    }

    #[test]
    fn 실패_안내는_갈래마다_다르다() {
        let _guard =
            crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
        // 종전에는 갈래를 가리지 않고 암호화 안내를 붙여, 비밀번호가 틀린 사람에게
        // 엉뚱한 원인을 지목했다 (2026-08-16 검토)
        let auth = failure_reason("530 Login incorrect", FailureKind::Auth);
        assert!(
            auth.ends_with("사용자 이름과 비밀번호를 확인해 주세요."),
            "{auth}"
        );
        let hostkey = failure_reason("fingerprint mismatch", FailureKind::HostKey);
        assert!(
            hostkey.ends_with("서버 지문이 바뀌었는지 확인해 주세요."),
            "{hostkey}"
        );
        // 갈래를 모르면 아무것도 덧붙이지 않는다 — 짐작으로 원인을 대지 않는다
        assert_eq!(
            failure_reason("550 Denied", FailureKind::Other),
            "550 Denied"
        );
    }

    #[test]
    fn 끊긴_연결은_사유_앞에_그_사실을_적는다() {
        let _guard =
            crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
        // 사용자 보고 2026-09-16 — 서 있던 연결이 끊긴 것은 「무엇을 고쳐라」가 아니라
        // 「무슨 일이 났다」라, 사유 뒤가 아니라 앞에 선다
        let lost = failure_reason("연결이 끊어졌습니다", FailureKind::LinkLost);
        assert!(lost.starts_with("연결이 끊어졌습니다 —"), "{lost}");
        // 최초 연결 실패의 안내는 붙지 않는다 — 방금까지 쓰던 설정을 의심하게 만든다
        assert!(!lost.contains("암호화 설정"), "{lost}");
        assert!(!lost.contains("사용자 이름"), "{lost}");
        drop(_guard);

        // **문장 틀이 그릴 때 만들어지는지**를 여기서 잰다 — 워커가 조합했다면 그 문자열이
        // 탭 상태에 굳어 언어를 바꿔도 한국어로 남는다(대장 2026-08-14 항목이 그 결함이다)
        let _guard =
            crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::English);
        let lost = failure_reason("connection reset by peer", FailureKind::LinkLost);
        assert!(lost.starts_with("The connection was lost —"), "{lost}");
    }

    #[test]
    fn 미연결_항목수는_줄표다() {
        // 인벤토리 #95 — 연결되지 않은 원격 패널은 개수를 모른다
        assert_eq!(UNKNOWN_COUNT, "—");
    }

    fn 미등록() -> HostKeyCheck {
        HostKeyCheck::Unknown {
            fingerprint: "SHA256:47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU".to_owned(),
        }
    }

    #[test]
    fn 물을_곳이_없으면_거절한다() {
        // 화면이 사라진 뒤에도 워커는 답을 얻어야 한다 — 자동 수락으로 새면 D15가 무너진다
        let gate = HostKeyGate::new();
        let mut prompt = gate.prompt("example.test:22".to_owned());
        drop(gate);
        assert_eq!(prompt(&미등록()), HostKeyDecision::Reject);
    }

    #[test]
    fn 화면이_고른_결정이_워커에게_돌아간다() {
        // 워커는 답이 올 때까지 그 자리에서 기다린다 — 회신이 끊기면 연결이 영영 멈춘다
        let mut gate = HostKeyGate::new();
        let mut prompt = gate.prompt("example.test:22".to_owned());
        let worker = std::thread::spawn(move || prompt(&미등록()));

        // 요청이 올라오기 전에는 물을 것이 없다
        assert_eq!(gate.resolve(|_, _| Some(HostKeyDecision::Accept)), None);
        assert!(!gate.is_open());

        // 요청이 도착하면 대화를 띄우고(여기서는 "고르는 중"), 고르기 전에는 회신하지 않는다
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while !gate.is_open() && std::time::Instant::now() < deadline {
            assert_eq!(gate.resolve(|_, _| None), None);
        }
        assert!(gate.is_open(), "워커가 올린 요청을 받지 못했다");

        let answered = gate.resolve(|host, check| {
            assert_eq!(host, "example.test:22");
            assert_eq!(check, &미등록());
            Some(HostKeyDecision::Accept)
        });
        assert_eq!(answered, Some(HostKeyDecision::Accept));
        assert!(!gate.is_open(), "답한 요청이 남았다");
        assert_eq!(worker.join().expect("워커 종료"), HostKeyDecision::Accept);
    }

    #[test]
    fn 자리표시_막대는_여덟_개다() {
        // README §4의 수치를 상수로 고정한다 — 그리기 코드에서 숫자를 바꾸면 이 테스트가 잡는다
        assert_eq!(SKELETON_BARS, 8);
        assert_eq!(SKELETON_BAR_HEIGHT, 12.0);
        assert_eq!(SKELETON_GAP, 6.0);
    }

    #[test]
    fn 배지_색은_단계마다_다르다() {
        let ok = badge_tone(&TabPhase::Ok);
        let connecting = badge_tone(&TabPhase::Connecting);
        let new = badge_tone(&TabPhase::New);
        assert_ne!(ok, connecting);
        assert_ne!(ok, new);
        assert_ne!(connecting, new);
        assert_eq!(
            badge_tone(&TabPhase::Error {
                message: "530".to_owned(),
                kind: FailureKind::Auth,
            }),
            new,
            "실패한 탭도 연결 없음과 같은 배지다"
        );
    }

    #[test]
    fn 단계마다_본문이_통째로_달라진다() {
        assert_eq!(
            remote_screen(Some(&TabPhase::New), true, false),
            RemoteScreen::Reconnect
        );
        assert_eq!(
            remote_screen(Some(&TabPhase::Connecting), true, false),
            RemoteScreen::Connecting
        );
        let failed = remote_screen(
            Some(&TabPhase::Error {
                message: "530 Login incorrect".to_owned(),
                kind: FailureKind::Auth,
            }),
            true,
            false,
        );
        assert!(
            matches!(&failed, RemoteScreen::Failed { detail, kind: FailureKind::Auth } if detail.contains("530 Login incorrect")),
            "{failed:?}"
        );
        assert_eq!(
            remote_screen(Some(&TabPhase::Ok), true, true),
            RemoteScreen::Loading
        );
        assert_eq!(
            remote_screen(Some(&TabPhase::Ok), true, false),
            RemoteScreen::List
        );
    }

    #[test]
    fn 사이트를_아는_미연결_탭은_안내_대신_다시_연결을_보인다() {
        assert_eq!(
            remote_screen(Some(&TabPhase::New), true, false),
            RemoteScreen::Reconnect
        );
    }

    #[test]
    fn 사이트를_찾을_수_없는_탭에는_주소_안내가_남는다() {
        assert_eq!(
            remote_screen(Some(&TabPhase::New), false, false),
            RemoteScreen::Hint
        );
    }

    #[test]
    fn 지문이_같으면_묻지_않고_수락한다() {
        let mut gate = HostKeyGate::new();
        let mut prompt = gate.prompt("fake.invalid:22".to_owned());
        let worker = std::thread::spawn(move || prompt(&HostKeyCheck::Match));
        let mut asked = None;
        for _ in 0..200 {
            asked = gate.question();
            if worker.is_finished() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(asked.is_none(), "같은 지문인데 물었다");
        assert_eq!(worker.join().ok(), Some(HostKeyDecision::Accept));
    }
}
