//! 사이트 관리자 대화 — 목록과 `일반` 탭 (FR-27).
//!
//! 원본 `FileExplorer-FTP.dc.html:384-499`. 대화는 1080×680 고정이고 헤더(40px)·본문(574px)·
//! 오류 줄(22px)·바닥 버튼 줄(44px, 공통 셸이 그린다) 네 층으로 나뉜다. 본문은 좌측
//! 400px(사이트 목록 + 버튼 두 줄 — 윗줄 `이름 바꾸기`·`삭제`·`복제`, 아랫줄
//! `새 사이트`·`내보내기`·`가져오기`)과 우측 가변(탭 + 폼)이다.
//!
//! **조작은 값으로 돌려주고 연결·토스트는 여기서 하지 않는다** — 기존 화면 규약과 같다.
//! 다만 사이트 목록 자체의 변경(이름 바꾸기·삭제·복제·추가·차례 바꾸기·등록)은
//! `SiteStore`를 직접 고친다:
//! 평문 비밀번호를 봉인해 담을 수 있는 곳이 `SiteStore::set_password`뿐이라(FR-28),
//! 초안을 값으로 넘기면 봉인 경로가 화면 쪽에 한 벌 더 생긴다.
use crate::remote::sites::SiteStore;
use crate::remote::types::{
    CONNECTION_LIMIT_RANGE, Charset, Encryption, LogonType, Protocol, SiteId, TransferMode,
};

/// 내보내기·가져오기 흐름 (FR-59) — 이 대화의 자식 모듈.
///
/// **부모의 자식으로 둔 이유**: 그 흐름은 `SiteManager`의 private 필드
/// (`exchange`·`pending_file`·`notice`·`error`)를 직접 만진다. 형제 모듈로 두면 그 필드를
/// `pub(crate)`로 넓혀야 하지만, 자식이면 가시성을 그대로 두고 나눌 수 있다
/// (`ui::app`과 `ui::app::transfer_conflict`가 같은 배치다).
///
/// 나눈 까닭은 변경 이유가 둘이기 때문이다 — 사이트 목록을 고치는 일과 파일로 주고받는
/// 일은 서로 다른 이유로 바뀐다 (AGENTS 「파일」 규약의 네 질문 중 ①·③).
mod exchange;

/// 앱이 이 이름으로 파일 요청을 받는다 — 실체는 자식 모듈에 있다 (FR-59)
pub use exchange::FileRequest;
use exchange::{Exchange, ExchangeAction};

pub(crate) const DIALOG_WIDTH: f32 = 1080.0;
pub(crate) const DIALOG_HEIGHT: f32 = 680.0;
pub(crate) const DELETE_CONFIRM_WIDTH: f32 = 360.0;
pub(crate) const HEADER_HEIGHT: f32 = 40.0;
pub(crate) const BODY_GAP: f32 = 22.0;
pub(crate) const LEFT_WIDTH: f32 = 400.0;
pub(crate) const LEFT_GAP: f32 = 8.0;
pub(crate) const LIST_ROW_HEIGHT: f32 = 24.0;
pub(crate) const LIST_ICON: f32 = 16.0;
pub(crate) const GRID_GAP: f32 = 8.0;
pub(crate) const GRID_BUTTON_HEIGHT: f32 = 28.0;

/// 우측 탭 — 28px · `padding 0 14px` (`:415-417`)
pub(crate) const TAB_HEIGHT: f32 = 28.0;
pub(crate) const TAB_PAD_X: f32 = 14.0;

/// 폼 — `gap 11px`(행간) · `padding 16px 2px 0` (`:421`)
pub(crate) const FORM_PAD_TOP: f32 = 16.0;
pub(crate) const FORM_PAD_X: f32 = 2.0;
pub(crate) const FORM_ROW_GAP: f32 = 11.0;
/// `포트(P):` 라벨 앞 여백 — 행 기본 간격에 더해진다 (`:431` `margin-left:6px`)
pub(crate) const PORT_LABEL_MARGIN: f32 = 6.0;
/// 포트 필드 폭 (`:434`)
pub(crate) const PORT_WIDTH: f32 = 96.0;

pub(crate) const TRANSFER_GAP: f32 = 14.0;
pub(crate) const CHARSET_GAP: f32 = 12.0;
pub(crate) const RADIO_GAP: f32 = 28.0;
pub(crate) const SPINNER_INDENT: f32 = 34.0;
pub(crate) const ENCODING_INDENT: f32 = 26.0;
pub(crate) const ENCODING_WIDTH: f32 = 210.0;

/// 바닥 버튼 줄 **바로 위**의 오류 문구 줄 높이 — 13px 글자 한 줄이 드는 자리다.
///
/// 버튼이 대화 전폭을 나눠 갖게 되면서(공통 셸) 종전처럼 오류를 버튼 왼쪽에 둘 자리가
/// 없어졌다. 버튼 줄 높이는 `dialog::FOOTER_HEIGHT`(44px)가 정본이고, 이 줄과 더한
/// 66px이 종전 바닥(58px) 자리를 대신한다 — 그만큼 본문이 8px 줄어든다
pub(crate) const ERROR_ROW_HEIGHT: f32 = 22.0;

/// 바닥 버튼의 자리 번호 — 배열에 넣은 순서이며 눌린 칸을 이 이름으로 가려낸다
const CONNECT_BUTTON: usize = 0;
const CONFIRM_BUTTON: usize = 1;

// ── 선택지 목록 — 문구는 카탈로그가 정하고 여기서는 값과 짝짓기만 한다 ──
/// 프로토콜 선택지 — 첫 항목의 문구는 원본 그대로다 (인벤토리 #69, `:1011`).
/// 나머지 둘은 원본에 없어 같은 말투로 새로 적었다
pub(crate) fn protocol_options() -> [(Protocol, &'static str); 3] {
    [
        (Protocol::Ftp, crate::i18n::site_protocol_ftp()),
        (Protocol::Ftps, crate::i18n::site_protocol_ftps()),
        (Protocol::Sftp, crate::i18n::site_protocol_sftp()),
    ]
}

/// 암호화 선택지 — 기본값 문구는 원본 그대로다 (인벤토리 #72, `:1013`)
pub(crate) fn encryption_options() -> [(Encryption, &'static str); 4] {
    [
        (Encryption::Plain, crate::i18n::site_encryption_plain()),
        (
            Encryption::ExplicitIfAvailable,
            crate::i18n::site_encryption_explicit_optional(),
        ),
        (
            Encryption::ExplicitRequired,
            crate::i18n::site_encryption_explicit(),
        ),
        (
            Encryption::Implicit,
            crate::i18n::site_encryption_implicit(),
        ),
    ]
}

/// 로그온 유형 선택지 (인벤토리 #73, `:1014`).
///
/// **`키 파일`은 SFTP에서만 선다**(D7) — FTP 계열에 없는 개념이라, 세워 두면
/// 고를 수 있는데 반드시 실패하는 값이 된다
pub(crate) fn logon_options(protocol: Protocol) -> Vec<(LogonType, &'static str)> {
    let mut options = vec![
        (LogonType::Normal, crate::i18n::site_logon_normal()),
        (LogonType::Anonymous, crate::i18n::site_logon_anonymous()),
    ];
    if protocol.is_ssh() {
        options.push((LogonType::KeyFile, crate::i18n::site_logon_key_file()));
    }
    options
}

/// 전송 모드 라디오 3종 (인벤토리 #77~79, `:852`) — 라벨과 그 설명을 함께 든다
pub(crate) fn transfer_options() -> [(TransferMode, &'static str, &'static str); 3] {
    [
        (
            TransferMode::Default,
            crate::i18n::site_mode_default(),
            crate::i18n::site_hint_mode_default(),
        ),
        (
            TransferMode::Active,
            crate::i18n::site_mode_active(),
            crate::i18n::site_hint_mode_active(),
        ),
        (
            TransferMode::Passive,
            crate::i18n::site_mode_passive(),
            crate::i18n::site_hint_mode_passive(),
        ),
    ]
}

/// 문자셋 라디오 2종 (인벤토리 #84·#85, `:867`)
pub(crate) fn charset_options() -> [&'static str; 2] {
    ["UTF-8(U)", crate::i18n::site_charset_custom()]
}

/// 포트가 가질 수 있는 범위 — 0은 실제 포트가 아니다
const PORT_RANGE: std::ops::RangeInclusive<u32> = 1..=65535;

/// 대화의 우측 탭 (인벤토리 #66~68). 바깥에서 탭을 지정해 여는 진입점이 없어 모듈 안에 둔다
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum ManagerTab {
    #[default]
    General,
    Transfer,
    Charset,
}

/// 사용자가 대화에서 고른 결과
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SiteManagerOutcome {
    /// 아직 고르지 않았다(대화가 떠 있거나 닫혀 있다)
    None,
    /// 그냥 닫았다 — 초안은 버려진다
    Close,
    /// `확인(O)` — 등록만 한다. 호출부가 토스트를 띄운다 (인벤토리 #89·#91)
    Register(SiteId),
    /// `연결(C)` — 등록하고 곧바로 연결한다 (인벤토리 #88)
    RegisterAndConnect(SiteId),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct BottomOutcome {
    list: Option<ListAction>,
    exchange: Option<ExchangeAction>,
}

/// 좌측 버튼들이 목록에 가하는 변경
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ListAction {
    StartRename,
    Delete,
    Duplicate,
    /// `새 사이트` — 기본 이름의 빈 사이트를 목록에 곧바로 더하고 그것을 고른다 (FR-27).
    /// **고른 사이트가 없어도 되는 조작**이라 `apply_list_action`의 선택 가드보다
    /// 앞에서 갈린다
    New,
    /// 끌어 놓아 차례를 바꾼다 — `from` 줄을 목록의 `to` 자리로 옮긴다 (FR-27).
    /// 끄는 줄과 고른 줄이 다를 수 있어 이것도 선택 가드보다 앞에서 갈린다
    Reorder(usize, usize),
}

/// 편집 중인 사이트 설정 한 벌.
///
/// **이름은 여기 없다** — 이름은 목록과 `이름 바꾸기(R)`가 정하고, 새로 등록하는 사이트는
/// 호스트를 이름으로 쓴다(원본의 토스트도 호스트로 사이트를 가리킨다 — 인벤토리 #91).
#[derive(Debug, Clone, PartialEq)]
struct Draft {
    protocol: Protocol,
    host: String,
    /// 사용자가 적은 그대로 둔다 — 숫자로 바꾸는 것은 등록할 때 한 번만 (`parse_port`)
    port: String,
    /// 포트를 사용자가 직접 손댔는가 — 손댄 뒤에는 프로토콜을 바꿔도 값을 지킨다 (Acceptance ③)
    port_edited: bool,
    encryption: Encryption,
    logon: LogonType,
    user: String,
    /// 평문 비밀번호 — 화면에서는 `●`로 가려지고, 등록할 때 `SiteStore::set_password`가 봉인한다.
    /// 대화가 닫히면 초안과 함께 버려진다 (FR-28)
    password: String,
    /// 개인 키 파일 경로 (FR-66) — 다른 필드와 같이 문자열로 쥐고 등록할 때 경로로 바꾼다.
    /// 비어 있으면 「고르지 않음」이다
    pub(super) key_path: String,
    /// 평문 키 암호 — 비밀번호와 같이 가려 보이고 등록할 때 봉인된다 (FR-66·FR-28)
    key_passphrase: String,
    transfer_mode: TransferMode,
    /// `동시 연결 수 제한(L)` 체크 (인벤토리 #80)
    limit_on: bool,
    /// 스피너 값 — 체크를 껐다 켜도 적어 둔 값이 남게 기록과 따로 든다 (인벤토리 #81)
    limit: u8,
    /// `문자셋 직접 설정(C)`을 골랐는가 (인벤토리 #85)
    charset_custom: bool,
    /// `인코딩(E):`에 적은 이름 (인벤토리 #86)
    encoding: String,
}

impl Default for Draft {
    fn default() -> Draft {
        let protocol = Protocol::Ftp;
        Draft {
            protocol,
            host: String::new(),
            port: protocol.default_port().to_string(),
            port_edited: false,
            encryption: Encryption::default(),
            logon: LogonType::default(),
            user: String::new(),
            password: String::new(),
            key_path: String::new(),
            key_passphrase: String::new(),
            transfer_mode: TransferMode::default(),
            limit_on: false,
            limit: *CONNECTION_LIMIT_RANGE.start(),
            charset_custom: false,
            encoding: String::new(),
        }
    }
}

impl Draft {
    /// 등록된 사이트를 편집 상태로 불러온다.
    ///
    /// 비밀번호는 **풀어서** 담는다 — 저장된 것이 있는데 빈칸으로 보이면 사용자는 저장된 적이
    /// 없다고 읽고, 그대로 등록하면 있던 비밀번호가 지워진다. 풀지 못하면(다른 PC에서 가져온
    /// 설정) 빈칸이며 다시 입력받는다
    fn load(store: &SiteStore, id: SiteId) -> Option<Draft> {
        let record = store.get(id)?;
        Some(Draft {
            protocol: record.protocol,
            host: record.host.clone(),
            port: record.port.to_string(),
            // 기본 포트와 다르면 사용자가 정한 값이다 — 프로토콜을 바꿔도 지켜야 한다
            port_edited: record.port != record.protocol.default_port(),
            encryption: record.encryption,
            logon: record.logon,
            user: record.user.clone(),
            password: store.password(id).unwrap_or_default(),
            key_path: record
                .key_path
                .as_ref()
                .map(|path| path.to_string_lossy().into_owned())
                .unwrap_or_default(),
            // **키 암호도 풀어서 담는다** — 비어 보이면 사용자는 저장된 적이 없다고 읽고,
            // 그대로 등록하면 있던 암호가 지워진다(비밀번호와 같은 이유)
            key_passphrase: store.key_passphrase(id).unwrap_or_default(),
            transfer_mode: record.transfer_mode,
            limit_on: record.connection_limit.is_some(),
            // 제한이 꺼져 있으면 스피너는 최솟값에서 시작한다
            limit: record
                .connection_limit
                .unwrap_or(*CONNECTION_LIMIT_RANGE.start()),
            charset_custom: matches!(record.charset, Charset::Named(_)),
            encoding: match &record.charset {
                Charset::Utf8 => String::new(),
                Charset::Named(name) => name.clone(),
            },
        })
    }

    /// 프로토콜을 바꾼다 — 포트를 손대지 않았으면 새 기본값이 따라온다 (Acceptance ③)
    fn set_protocol(&mut self, protocol: Protocol) {
        self.protocol = protocol;
        if !self.port_edited {
            self.port = protocol.default_port().to_string();
        }
        // 키 파일은 SFTP에만 있다 (D7) — FTP로 옮기면 고를 수 없는 값이 남으므로 되돌린다
        if !protocol.is_ssh() && self.logon == LogonType::KeyFile {
            self.logon = LogonType::Normal;
        }
    }

    /// 암호화 설정이 뜻을 갖는가 — SSH는 전송 계층이 이미 암호화돼 고를 것이 없다 (인벤토리 #72)
    fn encryption_enabled(&self) -> bool {
        !self.protocol.is_ssh()
    }

    /// 사용자 이름을 입력할 수 있는가 — 익명만 서버가 정한 계정을 쓴다 (인벤토리 #74).
    ///
    /// **키 파일에서도 사용자 이름은 필요하다** — 갈리는 것은 무엇으로 증명하느냐뿐이다
    fn user_enabled(&self) -> bool {
        self.logon != LogonType::Anonymous
    }

    /// 비밀번호를 입력할 수 있는가 (인벤토리 #75).
    ///
    /// **저장 경로도 이 판정을 쓴다** — 여기가 거짓이면 저장된 비밀번호를 지운다(D9):
    /// 인증 수단을 바꿔 놓고 쓰지도 않는 비밀이 봉인된 채 남지 않게 한다
    fn password_enabled(&self) -> bool {
        self.logon == LogonType::Normal
    }

    /// 키 파일 경로·키 암호를 입력할 수 있는가 (FR-66).
    /// 저장 경로도 이 판정을 쓴다 — 거짓이면 담아 둔 키 암호를 지운다
    fn key_enabled(&self) -> bool {
        self.logon == LogonType::KeyFile
    }

    /// `최대 동시 연결 수(M)`를 조작할 수 있는가 — 제한 체크가 켜졌을 때만이다 (인벤토리 #81)
    fn limit_enabled(&self) -> bool {
        self.limit_on
    }

    /// `인코딩(E):`를 조작할 수 있는가 — 직접 설정을 골랐을 때만이다 (인벤토리 #86)
    fn encoding_enabled(&self) -> bool {
        self.charset_custom
    }

    /// 초안이 정한 문자셋 — 직접 설정이 아니면 UTF-8이다 (D23)
    fn charset(&self) -> Charset {
        if self.charset_custom {
            Charset::Named(self.encoding.trim().to_owned())
        } else {
            Charset::Utf8
        }
    }

    /// 초안이 정한 동시 연결 상한 — 체크가 꺼져 있으면 제한 없음이다 (FR-45·D4)
    fn connection_limit(&self) -> Option<u8> {
        self.limit_on.then(|| {
            self.limit.clamp(
                *CONNECTION_LIMIT_RANGE.start(),
                *CONNECTION_LIMIT_RANGE.end(),
            )
        })
    }
}

/// 적어 넣은 포트 — 비었거나 숫자가 아니면 프로토콜 기본값, 범위를 벗어나면 클램프한다.
///
/// 조용히 버리고 기본 포트로 붙지 않는 이유는 T13의 주소 파서와 같다: 사용자가 적은 것과
/// 다른 곳에 연결되면 안 된다. 다만 여기서는 **적는 도중**의 값(`""`·`2`)도 지나가므로
/// 실패를 오류로 올리지 않고 기본값으로 되돌린다
fn parse_port(text: &str, protocol: Protocol) -> u16 {
    match text.trim().parse::<u32>() {
        Ok(value) => value.clamp(*PORT_RANGE.start(), *PORT_RANGE.end()) as u16,
        Err(_) => protocol.default_port(),
    }
}

/// 사이트 관리자 대화 (FR-27).
#[derive(Debug, Default)]
pub struct SiteManager {
    open: bool,
    tab: ManagerTab,
    /// 편집 중인 사이트 — `None`이면 새로 등록하는 초안이다
    selected: Option<SiteId>,
    draft: Draft,
    /// 이름 바꾸는 중인 글자 — 목록 행이 편집기로 바뀐다
    renaming: Option<String>,
    /// 편집기가 처음 뜨는 프레임인가 — 그때 한 번만 포커스를 준다
    rename_focus: bool,
    /// 방금 실패한 까닭 — 바닥에 그대로 보인다
    error: Option<String>,
    /// 삭제를 묻는 중인 사이트 — 확인 대화가 떠 있는 동안만 값이 있다.
    /// 되돌릴 수 없는 일이라 곧바로 지우지 않는다 (2026-08-16 검토)
    pending_delete: Option<SiteId>,
    /// 내보내기·가져오기가 지나는 단계 (FR-59)
    exchange: Exchange,
    /// 앱에 청해 둔 파일 고르기 — 앱이 한 번 꺼내 가면 비워진다
    pending_file: Option<FileRequest>,
    /// 앱이 알림으로 띄울 결과 문구 — 마찬가지로 한 번만 꺼내 간다
    notice: Option<String>,
}

impl SiteManager {
    pub fn new() -> SiteManager {
        SiteManager::default()
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// 설정을 고치러 대화를 연다.
    ///
    /// `select`가 없으면 목록의 **첫 사이트**를 고른 채 뜬다 (인벤토리 #62 기본값) — 등록된
    /// 사이트가 하나도 없으면 새 초안이다. 실패 화면의 `설정 열기`(인벤토리 #19)는 방금 실패한
    /// 사이트를 지정해 부른다: 고치러 온 사용자가 목록에서 그것을 다시 찾게 하지 않는다
    pub fn open(&mut self, store: &SiteStore, select: Option<SiteId>) {
        self.open_new();
        let target =
            existing_site(select, store).or_else(|| store.sites().first().map(|record| record.id));
        if let Some(id) = target {
            self.select(store, id);
        }
    }

    /// 연결 메뉴의 `사이트 관리자`(인벤토리 #8) — **빈 초안**으로 연다.
    ///
    /// 이 진입점만 첫 항목을 고르지 않는다. 여기서 기존 사이트를 골라 두면 `확인(O)`이
    /// 그것을 덮어쓰게 되어, 이 경로로는 사이트를 새로 만들 수 없게 된다.
    ///
    /// **추가 경로는 둘이다** — 이 진입점과 좌측 아랫줄의 `새 사이트` 버튼(FR-27).
    /// 둘은 하는 일이 다르다: 여기는 목록을 건드리지 않고 빈 초안만 띄우고(주소를 적어
    /// `확인(O)`을 눌러야 기록이 생긴다), 그 버튼은 **기록을 먼저 만들고** 그것을 고른다
    pub fn open_new(&mut self) {
        self.open = true;
        self.tab = ManagerTab::default();
        self.selected = None;
        self.draft = Draft::default();
        self.renaming = None;
        self.rename_focus = false;
        self.error = None;
    }

    /// 대화를 닫는다 — **고치던 이름을 먼저 확정한다**.
    ///
    /// 이름 편집은 목록 행에서 이뤄지고 `SiteStore`에 곧바로 반영되는데(모듈 주석), Enter를
    /// 누르지 않고 `확인(O)`·`연결(C)`·`X`로 대화를 끝내는 길이 더 흔하다. 여기서 확정하지
    /// 않으면 그 이름은 조용히 사라진다 (사용자 보고)
    fn close(&mut self, store: &mut SiteStore) {
        self.finish_rename(store);
        self.open = false;
        // 묻던 것도 함께 접는다 — 남겨 두면 다음에 열 때 확인 대화부터 뜬다
        self.pending_delete = None;
        // 내보내기·가져오기도 접는다 — **적어 둔 암호가 여기서 함께 사라진다** (FR-59).
        // 아직 띄우지 못한 파일 대화 요청도 함께 버린다: 대화를 닫았다는 것은 그 흐름을
        // 그만두겠다는 뜻이라, 닫은 뒤에 파일 창이 뒤늦게 뜨는 편이 오히려 놀랍다
        self.exchange = Exchange::Idle;
        self.pending_file = None;
        self.renaming = None;
        self.rename_focus = false;
        self.error = None;
        // 초안을 버린다 — 평문 비밀번호도 여기서 함께 사라진다
        self.draft = Draft::default();
    }

    /// 목록에서 사이트를 고른다 — 그 설정이 우측 폼으로 들어온다.
    ///
    /// **이미 고른 줄이면 아무것도 하지 않는다** — 여기서 초안을 다시 실으면 오른쪽 폼에
    /// 고치던 것(비밀번호·포트 등)이 저장값으로 조용히 되돌아간다. 고른 줄을 다시 누르는
    /// 길이 셋이다: 그냥 클릭, 더블클릭 이름 바꾸기의 첫 클릭, 우클릭 메뉴 (FR-27)
    fn select(&mut self, store: &SiteStore, id: SiteId) {
        if self.selected == Some(id) {
            return;
        }
        if let Some(draft) = Draft::load(store, id) {
            self.selected = Some(id);
            self.draft = draft;
            self.renaming = None;
            self.rename_focus = false;
            self.error = None;
        }
    }

    /// 초안을 목록에 반영한다 — 고른 사이트가 있으면 갱신하고, 없으면 새로 만든다.
    /// 등록하지 못하면 까닭을 남기고 `None`이다 (plan Edge Case: 호스트가 빈 값)
    fn commit(&mut self, store: &mut SiteStore) -> Option<SiteId> {
        if self.draft.host.trim().is_empty() {
            self.error = Some(crate::i18n::site_error_no_host().to_owned());
            return None;
        }
        let id = match existing_site(self.selected, store) {
            Some(id) => id,
            // 이름은 호스트로 잡는다 — 겹치면 `SiteStore`가 `(2)`를 붙인다
            None => store.add(self.draft.host.trim()),
        };
        let port = parse_port(&self.draft.port, self.draft.protocol);
        if let Some(record) = store.get_mut(id) {
            record.protocol = self.draft.protocol;
            record.host = self.draft.host.trim().to_owned();
            record.port = port;
            record.encryption = self.draft.encryption;
            record.logon = self.draft.logon;
            record.user = self.draft.user.clone();
            // 키 파일이 아니면 담아 둘 경로가 없다 — 비밀번호와 같은 규칙으로 지운다
            record.key_path = self
                .draft
                .key_enabled()
                .then(|| self.draft.key_path.trim())
                .filter(|path| !path.is_empty())
                .map(std::path::PathBuf::from);
            // 전송 설정·문자셋 탭의 값 — `최대 동시 연결 수(M)`는 여기서 기록에 담겨야
            // 연결 관리자의 채널 배정에 그대로 닿는다 (FR-45·D4)
            record.transfer_mode = self.draft.transfer_mode;
            record.connection_limit = self.draft.connection_limit();
            record.charset = self.draft.charset();
        }
        // 그 인증 수단을 쓰지 않으면 담아 둔 비밀을 지운다 (D9) — 익명으로 바꿀 때와 같은
        // 규칙이며, 쓰지도 않는 비밀이 봉인된 채 남지 않게 한다
        let password = if self.draft.password_enabled() {
            self.draft.password.as_str()
        } else {
            ""
        };
        let key_passphrase = if self.draft.key_enabled() {
            self.draft.key_passphrase.as_str()
        } else {
            ""
        };
        // **둘 다 반드시 부른다** — `||`로 이으면 앞이 실패했을 때 뒤가 아예 실행되지 않아,
        // 비밀번호 봉인이 실패한 사이트의 키 암호가 담기지도 지워지지도 않은 채 남는다
        let password_stored = store.set_password(id, password);
        let key_stored = store.set_key_passphrase(id, key_passphrase);
        // 어느 쪽이 실패했는지 가려 알린다 — 키로 접속하는 사용자에게 「비밀번호」라고
        // 알리면 고칠 필요가 없는 칸을 고치게 된다
        if !password_stored {
            self.error = Some(crate::i18n::site_error_password().to_owned());
        } else if !key_stored {
            self.error = Some(crate::i18n::site_error_key_passphrase().to_owned());
        }
        // 등록한 사이트는 사이드바에도 보여야 한다 — 주소창으로 한 번 열어 숨겨 둔 것을
        // 관리자에서 등록하면 그때부터는 사용자가 목록에 두겠다는 뜻이다
        store.unhide(id);
        self.selected = Some(id);
        self.draft.port = port.to_string();
        Some(id)
    }

    /// 좌측 버튼들을 목록에 반영한다 (Acceptance ⑤)
    fn apply_list_action(&mut self, action: ListAction, store: &mut SiteStore) {
        // 아래 둘은 고른 것이 없어도 할 일이 있어 선택 가드보다 앞에서 갈린다
        match action {
            // 호스트가 빈 채로 만들어지므로 사이드바·연결 메뉴·새 탭 메뉴에는 서지 않고
            // (`SiteStore::visible`), 사용자가 주소를 적어 `확인(O)`을 눌러야 등록이 끝난다
            ListAction::New => {
                let id = store.add(crate::i18n::site_default_name());
                self.select(store, id);
                return;
            }
            // 끄는 줄과 고른 줄이 다를 수 있다. **고른 사이트는 그대로다** —
            // `selected`가 `SiteId`라 자리가 바뀌어도 가리키는 곳이 흔들리지 않는다
            ListAction::Reorder(from, to) => {
                store.reorder(from, to);
                return;
            }
            _ => {}
        }
        let Some(id) = self.selected else {
            // 고른 사이트가 없으면 할 것이 없다 (plan Edge Case: 사이트 0개에서 `삭제(D)`)
            return;
        };
        match action {
            ListAction::StartRename => {
                self.renaming = store.get(id).map(|record| record.name.clone());
                self.rename_focus = self.renaming.is_some();
            }
            // 곧바로 지우지 않고 한 번 묻는다 — 주소·로그인 정보가 함께 사라지고 되돌릴 수 없다
            ListAction::Delete => self.pending_delete = Some(id),
            ListAction::Duplicate => {
                if let Some(copy) = store.duplicate(id) {
                    self.select(store, copy);
                }
            }
            // 위에서 이미 갈라져 여기 닿지 않는다
            ListAction::New | ListAction::Reorder(..) => {}
        }
    }

    /// 이름 바꾸기를 마친다 — 빈 이름이면 `SiteStore`가 기본 이름을 붙인다
    fn finish_rename(&mut self, store: &mut SiteStore) {
        self.rename_focus = false;
        let (Some(id), Some(name)) = (self.selected, self.renaming.take()) else {
            return;
        };
        store.rename(id, &name);
    }

    /// 삭제를 확정한다 — 지운 뒤에는 **고른 사이트가 없고 초안도 비운다**.
    ///
    /// 지운 사이트의 설정이 오른쪽 폼에 남아 있으면 다음에 `확인(O)`을 누를 때 그것이
    /// 되살아난다. 그리기와 나눠 두어 화면 없이 시험한다
    fn confirm_delete(&mut self, id: SiteId, store: &mut SiteStore) {
        store.remove(id);
        self.pending_delete = None;
        self.selected = None;
        self.draft = Draft::default();
        self.renaming = None;
        self.rename_focus = false;
    }

    /// 다룰 사이트도 초안도 없는 상태인가 — 고른 사이트가 없고 초안도 손대지 않았다.
    ///
    /// **`selected == None`이 두 뜻을 겸하기 때문에 필요한 판정이다** — 「새 초안을 적는 중」
    /// (`open_new`)과 「방금 지워 고른 것이 없다」(`confirm_delete`)가 같은 값으로 나타난다.
    /// 그 둘을 가르지 않으면 사이트를 지운 직후의 `확인(O)`이 빈 초안을 등록하려 들어
    /// 「호스트 주소를 입력해야…」 오류를 낸다(사용자 보고 2026-09-02).
    ///
    /// **바닥 버튼 둘이 이 판정을 나눠 쓰되 하는 일이 다르다** — 고칠 때 둘을 함께 본다:
    /// `확인(O)`은 등록할 것이 없으니 그냥 닫고(`SiteManagerOutcome::Close`),
    /// `연결(C)`은 붙을 대상이 없다고 알린다(`i18n::site_error_no_selection`, 대화는 열어 둔다).
    ///
    /// 초안을 **조금이라도 손댔으면** 등록 의도가 있는 것이라 이 판정에서 빠진다 — 그때는
    /// 두 버튼 모두 종전대로 `commit`으로 가고 그것이 호스트를 요구한다
    fn nothing_to_register(&self, store: &SiteStore) -> bool {
        existing_site(self.selected, store).is_none() && self.draft == Draft::default()
    }

    pub(crate) fn view(&self, store: &SiteStore, connected: &[SiteId]) -> SiteManagerView {
        let rows = store
            .sites()
            .iter()
            .map(|record| SiteRowView {
                id: record.id,
                name: record.name.clone(),
                connected: connected.contains(&record.id),
                selected: self.selected == Some(record.id),
            })
            .collect();
        let transfer_hint = self.selected.is_some_and(|id| {
            connected.contains(&id)
                && store
                    .get(id)
                    .is_some_and(|record| record.transfer_mode != self.draft.transfer_mode)
        });
        let dialog = match &self.exchange {
            Exchange::ImportAsk { error, .. } => Some(SiteSubDialog::ImportAsk {
                error: error.clone(),
            }),
            Exchange::ImportConflict { plan } => Some(SiteSubDialog::ImportConflict {
                names: plan.conflict_names(),
            }),
            _ => self
                .pending_delete
                .and_then(|id| store.get(id))
                .map(|record| SiteSubDialog::Delete {
                    name: record.name.clone(),
                }),
        };
        SiteManagerView {
            rows,
            renaming: self.renaming.is_some(),
            tab: self.tab,
            has_selection: self.selected.is_some(),
            well: well_menu_items(store),
            protocol: self.draft.protocol,
            encryption: self.draft.encryption,
            logon: self.draft.logon,
            transfer_mode: self.draft.transfer_mode,
            limit_on: self.draft.limit_enabled(),
            limit: self.draft.limit,
            charset_custom: self.draft.charset_custom,
            encryption_enabled: self.draft.encryption_enabled(),
            user_enabled: self.draft.user_enabled(),
            password_enabled: self.draft.password_enabled(),
            key_enabled: self.draft.key_enabled(),
            transfer_hint,
            charset_unknown: self.draft.encoding_enabled()
                && !crate::remote::charset::is_known(&self.draft.charset()),
            error: self.error.clone(),
            dialog,
        }
    }

    pub(crate) fn field_text(&self, field: SiteField) -> &str {
        match field {
            SiteField::Host => &self.draft.host,
            SiteField::Port => &self.draft.port,
            SiteField::User => &self.draft.user,
            SiteField::Password => &self.draft.password,
            SiteField::KeyPath => &self.draft.key_path,
            SiteField::KeyPassphrase => &self.draft.key_passphrase,
            SiteField::Encoding => &self.draft.encoding,
            SiteField::Rename => self.renaming.as_deref().unwrap_or_default(),
            SiteField::ImportPass => match &self.exchange {
                Exchange::ImportAsk { pass, .. } => pass,
                _ => "",
            },
        }
    }

    pub(crate) fn take_rename_focus(&mut self) -> bool {
        std::mem::take(&mut self.rename_focus)
    }

    pub(crate) fn handle(
        &mut self,
        event: SiteManagerEvent,
        store: &mut SiteStore,
    ) -> SiteManagerOutcome {
        let asking = self.pending_delete.is_some()
            || matches!(
                self.exchange,
                Exchange::ImportAsk { .. } | Exchange::ImportConflict { .. }
            );
        let outcome = match event {
            SiteManagerEvent::Pick(id) => {
                self.finish_rename(store);
                self.select(store, id);
                SiteManagerOutcome::None
            }
            SiteManagerEvent::List(action) => {
                if action != ListAction::StartRename {
                    self.finish_rename(store);
                }
                self.apply_list_action(action, store);
                SiteManagerOutcome::None
            }
            SiteManagerEvent::Bottom(bottom) => {
                self.finish_rename(store);
                if let Some(action) = bottom.list {
                    self.apply_list_action(action, store);
                }
                if let Some(action) = bottom.exchange {
                    self.apply_exchange_action(action);
                }
                SiteManagerOutcome::None
            }
            SiteManagerEvent::Choice(choice) => {
                self.choose(choice);
                SiteManagerOutcome::None
            }
            SiteManagerEvent::Field(field, text) => {
                self.set_field(field, text);
                SiteManagerOutcome::None
            }
            SiteManagerEvent::FinishRename => {
                self.finish_rename(store);
                SiteManagerOutcome::None
            }
            SiteManagerEvent::Browse => {
                self.request_key_file();
                SiteManagerOutcome::None
            }
            SiteManagerEvent::Button(_) | SiteManagerEvent::Dismiss if asking => {
                SiteManagerOutcome::None
            }
            SiteManagerEvent::Button(CONFIRM_BUTTON) if self.nothing_to_register(store) => {
                SiteManagerOutcome::Close
            }
            SiteManagerEvent::Button(CONNECT_BUTTON) if self.nothing_to_register(store) => {
                self.error = Some(crate::i18n::site_error_no_selection().to_owned());
                SiteManagerOutcome::None
            }
            SiteManagerEvent::Button(index @ (CONNECT_BUTTON | CONFIRM_BUTTON)) => {
                self.finish_rename(store);
                match self.commit(store) {
                    Some(id) if index == CONNECT_BUTTON => {
                        SiteManagerOutcome::RegisterAndConnect(id)
                    }
                    Some(id) => SiteManagerOutcome::Register(id),
                    None => SiteManagerOutcome::None,
                }
            }
            SiteManagerEvent::Button(_) | SiteManagerEvent::Dismiss => SiteManagerOutcome::Close,
            SiteManagerEvent::Delete(confirm) => {
                match self.pending_delete {
                    Some(id) if confirm => self.confirm_delete(id, store),
                    _ => self.pending_delete = None,
                }
                SiteManagerOutcome::None
            }
            SiteManagerEvent::ImportPass(open) => {
                self.answer_import_pass(open, store);
                SiteManagerOutcome::None
            }
            SiteManagerEvent::ImportConflict(overwrite) => {
                self.answer_import_conflict(overwrite, store);
                SiteManagerOutcome::None
            }
        };
        if !matches!(outcome, SiteManagerOutcome::None) {
            self.close(store);
        }
        outcome
    }

    fn choose(&mut self, choice: SiteChoice) {
        match choice {
            SiteChoice::Tab(tab) => self.tab = tab,
            SiteChoice::Protocol(protocol) => self.draft.set_protocol(protocol),
            SiteChoice::Encryption(encryption) => self.draft.encryption = encryption,
            SiteChoice::Logon(logon) => self.draft.logon = logon,
            SiteChoice::TransferMode(mode) => self.draft.transfer_mode = mode,
            SiteChoice::LimitOn(on) => self.draft.limit_on = on,
            SiteChoice::Limit(limit) => {
                self.draft.limit = limit.clamp(
                    *CONNECTION_LIMIT_RANGE.start(),
                    *CONNECTION_LIMIT_RANGE.end(),
                )
            }
            SiteChoice::CharsetCustom(custom) => self.draft.charset_custom = custom,
        }
    }

    fn set_field(&mut self, field: SiteField, text: String) {
        let slot = match field {
            SiteField::Host => &mut self.draft.host,
            SiteField::Port => {
                if self.draft.port != text {
                    self.draft.port_edited = true;
                }
                &mut self.draft.port
            }
            SiteField::User => &mut self.draft.user,
            SiteField::Password => &mut self.draft.password,
            SiteField::KeyPath => &mut self.draft.key_path,
            SiteField::KeyPassphrase => &mut self.draft.key_passphrase,
            SiteField::Encoding => &mut self.draft.encoding,
            SiteField::Rename => match self.renaming.as_mut() {
                Some(name) => name,
                None => return,
            },
            SiteField::ImportPass => match &mut self.exchange {
                Exchange::ImportAsk { pass, .. } => pass,
                _ => return,
            },
        };
        *slot = text;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum SiteField {
    Host,
    Port,
    User,
    Password,
    KeyPath,
    KeyPassphrase,
    Encoding,
    Rename,
    ImportPass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SiteChoice {
    Tab(ManagerTab),
    Protocol(Protocol),
    Encryption(Encryption),
    Logon(LogonType),
    TransferMode(TransferMode),
    LimitOn(bool),
    Limit(u8),
    CharsetCustom(bool),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SiteManagerEvent {
    Pick(SiteId),
    List(ListAction),
    Bottom(BottomOutcome),
    Choice(SiteChoice),
    Field(SiteField, String),
    FinishRename,
    Browse,
    Button(usize),
    Dismiss,
    Delete(bool),
    ImportPass(bool),
    ImportConflict(Option<bool>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SiteRowView {
    pub(crate) id: SiteId,
    pub(crate) name: String,
    pub(crate) connected: bool,
    pub(crate) selected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SiteSubDialog {
    Delete { name: String },
    ImportAsk { error: Option<String> },
    ImportConflict { names: Vec<String> },
}

#[derive(Debug, Clone)]
pub(crate) struct SiteManagerView {
    pub(crate) rows: Vec<SiteRowView>,
    pub(crate) renaming: bool,
    pub(crate) tab: ManagerTab,
    pub(crate) has_selection: bool,
    pub(crate) well: [(&'static str, BottomOutcome, bool); 3],
    pub(crate) protocol: Protocol,
    pub(crate) encryption: Encryption,
    pub(crate) logon: LogonType,
    pub(crate) transfer_mode: TransferMode,
    pub(crate) limit_on: bool,
    pub(crate) limit: u8,
    pub(crate) charset_custom: bool,
    pub(crate) encryption_enabled: bool,
    pub(crate) user_enabled: bool,
    pub(crate) password_enabled: bool,
    pub(crate) key_enabled: bool,
    pub(crate) transfer_hint: bool,
    pub(crate) charset_unknown: bool,
    pub(crate) error: Option<String>,
    pub(crate) dialog: Option<SiteSubDialog>,
}

/// 그 사이트가 아직 목록에 살아 있으면 그대로, 지워졌으면 `None`.
///
/// **세 자리가 같은 거르기를 한다** — 대화를 열 때(`open`), 등록할 대상을 정할
/// 때(`commit`), 확정할 초안이 있는지 볼 때(`nothing_to_register`). 3회째라 AGENTS
/// 「실제 중복 3회」 문턱이 찼다
fn existing_site(id: Option<SiteId>, store: &SiteStore) -> Option<SiteId> {
    id.filter(|id| store.get(*id).is_some())
}

/// 줄 우클릭 메뉴에 설 항목 — **윗줄 버튼 세 칸과 같은 조작**이다 (FR-27).
///
/// 그리기와 나눠 두어 화면 없이 시험한다(`queue_panel::row_menu_items`와 같은 형태).
/// 문구에 `(R)`·`(D)`·`(I)` 같은 표기를 붙이지 않는다 — 그 표기는 **그 버튼**을 가리키는
/// 것이라 메뉴에서는 가리킬 대상이 없다(2026-09-02 사용자 결정)
pub(crate) fn row_menu_items() -> [(&'static str, ListAction); 3] {
    [
        (crate::i18n::rename(), ListAction::StartRename),
        (crate::i18n::delete(), ListAction::Delete),
        // `복사`는 윗줄의 `복제(I)`와 같은 일이다 — 사이트를 하나 더 만든다.
        // 클립보드로 설정을 꺼내는 새 기능이 아니다(2026-09-02 사용자 결정 — 그 통로를
        // 열면 비밀번호를 평문으로 내보내는 자리가 하나 더 생긴다)
        (crate::i18n::menu_copy(), ListAction::Duplicate),
    ]
}

/// 목록 웰의 빈 자리 우클릭 메뉴에 설 항목 — **아랫줄 버튼 세 칸과 같은 조작**이다
/// (FR-27·FR-59).
///
/// 활성 조건이 칸마다 다르다 — `새 사이트`·`가져오기`는 늘 누를 수 있고,
/// **`내보내기`는 등록된 사이트가 없으면 잠긴다**(내보낼 것이 없다). 그 판정을 새로 적지
/// 않고 `show_bottom_buttons`와 같은 `store.is_empty()`를 쓴다.
///
/// **그 함수와 항목 목록을 공용 함수로 묶지는 않았다** — 그쪽은 칸 폭 계산과 비활성 글자색까지
/// 얽힌 그리기 코드라, 목록만 떼어 내려면 그 그리기를 함께 끌고 와야 한다. 지금은 2회째라
/// AGENTS 「실제 중복 3회」 문턱에도 못 미친다
fn well_menu_items(store: &SiteStore) -> [(&'static str, BottomOutcome, bool); 3] {
    [
        (
            crate::i18n::site_new(),
            BottomOutcome {
                list: Some(ListAction::New),
                exchange: None,
            },
            true,
        ),
        (
            crate::i18n::site_export(),
            BottomOutcome {
                list: None,
                exchange: Some(ExchangeAction::Export),
            },
            !store.is_empty(),
        ),
        (
            crate::i18n::site_import(),
            BottomOutcome {
                list: None,
                exchange: Some(ExchangeAction::Import),
            },
            true,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remote::manager::ConnectionManager;
    use crate::ui::{dialog, widgets};

    #[test]
    fn 문구는_인벤토리_원문_그대로다() {
        let _guard =
            crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
        // 인벤토리 #60~75·#88~90 — 여기서 한 글자라도 다듬으면 화면과 명세가 갈린다
        assert_eq!(crate::i18n::site_title(), "사이트 관리자");
        assert_eq!(crate::i18n::site_list_label(), "사이트(S):");
        assert_eq!(crate::i18n::site_rename(), "이름 바꾸기(R)");
        assert_eq!(crate::i18n::site_delete(), "삭제(D)");
        assert_eq!(crate::i18n::site_duplicate(), "복제(I)");
        // 아래 셋은 **원본 인벤토리에 없는 항목**이다 — 앞 둘은 사용자 요청(2026-08-20)으로
        // 더한 내보내기·가져오기 버튼이고(FR-59), `새 사이트`는 원본이 **뺐던** 버튼을
        // 사용자 요청(2026-09-01)으로 되살린 것이다(FR-27). 원본과 갈린 사실을 여기 적어 둔다
        assert_eq!(crate::i18n::site_export(), "내보내기");
        assert_eq!(crate::i18n::site_import(), "가져오기");
        assert_eq!(crate::i18n::site_new(), "새 사이트");
        // 우클릭 메뉴 두 벌의 문구도 **원본 인벤토리에 없는 항목**이다 — 사용자 요청
        // (2026-09-02)으로 더한 것이며, 버튼과 달리 `(R)`·`(D)`·`(I)` 표기를 붙이지 않는다
        // (그 표기는 그 버튼을 가리키는 것이라 메뉴에서는 가리킬 대상이 없다)
        assert_eq!(crate::i18n::rename(), "이름 바꾸기");
        assert_eq!(crate::i18n::delete(), "삭제");
        assert_eq!(crate::i18n::menu_copy(), "복사");
        assert_eq!(crate::i18n::site_tab_general(), "일반");
        assert_eq!(crate::i18n::site_tab_transfer(), "전송 설정");
        assert_eq!(crate::i18n::site_tab_charset(), "문자셋");
        assert_eq!(crate::i18n::site_label_protocol(), "프로토콜(T):");
        assert_eq!(crate::i18n::site_label_host(), "호스트(H):");
        assert_eq!(crate::i18n::site_label_port(), "포트(P):");
        assert_eq!(crate::i18n::site_label_encryption(), "암호화(E):");
        assert_eq!(crate::i18n::site_label_logon(), "로그온 유형(L):");
        assert_eq!(crate::i18n::site_label_user(), "사용자(U):");
        assert_eq!(crate::i18n::site_label_password(), "비밀번호(W):");
        assert_eq!(crate::i18n::site_connect(), "연결(C)");
        assert_eq!(crate::i18n::site_ok(), "확인(O)");
        assert_eq!(crate::i18n::cancel(), "취소");
        // 드롭다운의 기본값 문구도 원본에 적힌 그대로다 (`:1011`·`:1013`·`:1014`)
        assert_eq!(protocol_options()[0].1, "FTP - 파일 전송 프로토콜");
        assert_eq!(
            encryption_options()[1].1,
            "TLS를 통한 명시적 FTP가 가능한 경우 사용"
        );
        assert_eq!(logon_options(Protocol::Ftp)[0].1, "일반");
        assert_eq!(logon_options(Protocol::Ftp)[1].1, "익명");
        assert_eq!(logon_options(Protocol::Sftp)[2].1, "키 파일");
    }

    #[test]
    fn 대화_치수는_원본과_같다() {
        // Acceptance ② — 1080×680 · 좌측 400px · 라벨 96px · 필드 28px.
        // 바닥은 원본의 58px 자리를 오류 줄 22px + 공통 셸의 버튼 줄 44px이 대신한다
        assert_eq!(DIALOG_WIDTH, 1080.0);
        assert_eq!(DIALOG_HEIGHT, 680.0);
        assert_eq!(LEFT_WIDTH, 400.0);
        assert_eq!(widgets::FORM_LABEL_WIDTH, 96.0);
        assert_eq!(widgets::FORM_FIELD_HEIGHT, 28.0);
        // 바닥은 오류 문구 줄과 공통 셸의 버튼 줄로 나뉜다 — 종전 58px 자리를 대신하며
        // 버튼이 커진 만큼(30 → 44) 8px 늘었다
        assert_eq!(ERROR_ROW_HEIGHT + dialog::FOOTER_HEIGHT, 66.0);
        // 헤더·목록 행·탭·버튼 3열도 원본 값이다
        assert_eq!(HEADER_HEIGHT, 40.0);
        assert_eq!(LIST_ROW_HEIGHT, 24.0);
        assert_eq!(TAB_HEIGHT, 28.0);
        assert_eq!(GRID_BUTTON_HEIGHT, 28.0);
    }

    #[test]
    fn 프로토콜을_바꾸면_포트가_따라간다() {
        // Acceptance ③ — FTP/FTPS 21, SFTP 22
        let mut draft = Draft::default();
        assert_eq!(draft.port, "21");
        draft.set_protocol(Protocol::Sftp);
        assert_eq!(draft.port, "22");
        draft.set_protocol(Protocol::Ftps);
        assert_eq!(draft.port, "21");
    }

    #[test]
    fn 사용자가_고친_포트는_프로토콜을_바꿔도_지켜진다() {
        // Acceptance ③ 뒷문장 — 적어 둔 값이 사라지면 엉뚱한 곳에 연결된다
        let mut draft = Draft {
            port: "2121".to_owned(),
            port_edited: true,
            ..Draft::default()
        };
        draft.set_protocol(Protocol::Sftp);
        assert_eq!(draft.port, "2121");
    }

    #[test]
    fn 포트는_범위로_클램프된다() {
        // plan Edge Case — 0·65536 초과는 실제 포트가 아니다
        assert_eq!(parse_port("0", Protocol::Ftp), 1);
        assert_eq!(parse_port("70000", Protocol::Ftp), 65535);
        assert_eq!(parse_port("2222", Protocol::Sftp), 2222);
        // 적는 도중의 빈 값·문자는 프로토콜 기본값으로 되돌린다
        assert_eq!(parse_port("", Protocol::Sftp), 22);
        assert_eq!(parse_port("포트", Protocol::Ftp), 21);
        assert_eq!(parse_port(" 21 ", Protocol::Ftp), 21);
    }

    #[test]
    fn 로그온_유형이_세_필드의_활성을_각자_정한다() {
        // Acceptance 진리표 (인벤토리 #74·#75 + FR-66) — 종전의 `credentials_enabled` 하나로는
        // 「키 파일 → 사용자 활성 · 비밀번호 잠김」을 만들 수 없어 셋으로 갈랐다 (D9)
        let mut draft = Draft {
            protocol: Protocol::Sftp,
            ..Draft::default()
        };

        // 일반 — 사용자·비밀번호만
        assert!(draft.user_enabled(), "기본값은 `일반`이다");
        assert!(draft.password_enabled());
        assert!(!draft.key_enabled());

        // 키 파일 — 사용자는 그대로 열리고 비밀번호가 잠기며 키 두 칸이 열린다
        draft.logon = LogonType::KeyFile;
        assert!(draft.user_enabled(), "키 파일도 사용자 이름은 직접 준다");
        assert!(!draft.password_enabled());
        assert!(draft.key_enabled());

        // 익명 — 셋 다 잠긴다
        draft.logon = LogonType::Anonymous;
        assert!(!draft.user_enabled());
        assert!(!draft.password_enabled());
        assert!(!draft.key_enabled());
    }

    #[test]
    fn 키_파일은_sftp에서만_고를_수_있다() {
        // D7 — FTP 계열에 없는 개념이라 세워 두면 「고를 수 있는데 반드시 실패하는 값」이 된다
        assert_eq!(logon_options(Protocol::Ftp).len(), 2);
        assert_eq!(logon_options(Protocol::Ftps).len(), 2);
        let ssh = logon_options(Protocol::Sftp);
        assert_eq!(ssh.len(), 3);
        assert_eq!(ssh[2].0, LogonType::KeyFile);
    }

    #[test]
    fn 프로토콜을_ftp로_바꾸면_키_파일_유형이_되돌려진다() {
        // D7 — 고를 수 없는 값이 초안에 남으면 목록에 없는 것이 골라진 상태가 된다
        let mut draft = Draft::default();
        draft.set_protocol(Protocol::Sftp);
        draft.logon = LogonType::KeyFile;
        draft.set_protocol(Protocol::Ftp);
        assert_eq!(draft.logon, LogonType::Normal);
    }

    #[test]
    fn ssh는_암호화를_고를_것이_없다() {
        // 인벤토리 #72 — 암호화 항목은 FTP 계열일 때만 뜻이 있다
        let mut draft = Draft::default();
        assert!(draft.encryption_enabled());
        draft.protocol = Protocol::Sftp;
        assert!(!draft.encryption_enabled());
    }

    /// 사이트 하나가 든 저장소와 그것을 고른 관리자
    fn manager_with_site() -> (SiteManager, SiteStore, SiteId) {
        let mut store = SiteStore::new();
        let id = store.add("배포 서버");
        let mut manager = SiteManager::new();
        manager.open_new();
        manager.select(&store, id);
        (manager, store, id)
    }

    #[test]
    fn 설정을_고치러_열면_첫_사이트가_골라져_있다() {
        // 인벤토리 #62 기본값 — 원본도 `selectedSite: 0`으로 뜬다
        let mut store = SiteStore::new();
        let first = store.add("배포 서버");
        let second = store.add("스테이징");
        if let Some(record) = store.get_mut(second) {
            record.host = "staging.test".to_owned();
        }
        let mut manager = SiteManager::new();

        manager.open(&store, None);
        assert_eq!(manager.selected, Some(first));

        // 지정한 사이트가 있으면 그것을 고른다 (실패 화면의 `설정 열기` — 인벤토리 #19)
        manager.open(&store, Some(second));
        assert_eq!(manager.selected, Some(second));
        assert_eq!(manager.draft.host, "staging.test");

        // 그 사이 지워진 사이트를 지정하면 첫 항목으로 물러선다
        manager.open(&store, Some(SiteId(99)));
        assert_eq!(manager.selected, Some(first));

        // 등록된 사이트가 없으면 새 초안이다
        manager.open(&SiteStore::new(), None);
        assert_eq!(manager.selected, None);
        assert_eq!(manager.draft, Draft::default());
    }

    #[test]
    fn 새_사이트_추가는_아무것도_고르지_않고_연다() {
        // 인벤토리 #8 — 여기서 기존 사이트를 골라 두면 `확인(O)`이 그것을 덮어쓴다
        let mut store = SiteStore::new();
        store.add("배포 서버");
        let mut manager = SiteManager::new();
        manager.open_new();
        assert!(manager.is_open());
        assert_eq!(manager.selected, None);
    }

    #[test]
    fn 이름_바꾸기_삭제_복제가_저장소에_반영된다() {
        // Acceptance ⑤
        let (mut manager, mut store, id) = manager_with_site();

        manager.apply_list_action(ListAction::StartRename, &mut store);
        assert_eq!(manager.renaming.as_deref(), Some("배포 서버"));
        manager.renaming = Some("스테이징".to_owned());
        manager.finish_rename(&mut store);
        assert_eq!(store.get(id).expect("사이트").name, "스테이징");

        manager.apply_list_action(ListAction::Duplicate, &mut store);
        assert_eq!(store.sites().len(), 2);
        let copy = manager.selected.expect("복제본이 선택된다");
        assert_ne!(copy, id);
        assert_eq!(store.get(copy).expect("사본").name, "스테이징 (2)");

        // 삭제는 곧바로 지우지 않고 **묻는 상태로만** 들어간다 (2026-08-16 검토)
        manager.apply_list_action(ListAction::Delete, &mut store);
        assert_eq!(manager.pending_delete, Some(copy));
        assert!(store.get(copy).is_some(), "묻기도 전에 지워졌다");
    }

    #[test]
    fn 이름_편집은_방금_고른_줄을_따라간다() {
        // FR-27 더블클릭 — 첫 클릭이 `picked`를 세우고 그 뒤 `StartRename`이 온다.
        // `show`가 `picked`(→`select`) → `action`(→`apply_list_action`) 차례로 적용하는
        // 전제를 값으로 고정한다: 고르지 않았던 줄을 더블클릭해도 그 줄이 편집기가 된다
        let mut store = SiteStore::new();
        let 첫째 = store.add("첫째");
        let 둘째 = store.add("둘째");
        let mut manager = SiteManager::new();
        manager.open(&store, Some(첫째));
        assert_eq!(manager.selected, Some(첫째));

        manager.select(&store, 둘째);
        manager.apply_list_action(ListAction::StartRename, &mut store);
        assert_eq!(manager.selected, Some(둘째));
        assert_eq!(manager.renaming.as_deref(), Some("둘째"));
    }

    #[test]
    fn 고른_줄을_다시_눌러도_고치던_초안이_남는다() {
        // FR-27 — 고른 줄을 다시 누르는 길이 셋이다(클릭·더블클릭 첫 클릭·우클릭 메뉴).
        // 그때마다 초안을 다시 실으면 오른쪽 폼에 적던 것이 저장값으로 되돌아간다
        let (mut manager, mut store, id) = manager_with_site();
        manager.draft.host = "deploy.test".to_owned();
        manager.draft.password = "아직안누른비밀번호".to_owned();

        manager.select(&store, id);

        assert_eq!(manager.draft.host, "deploy.test");
        assert_eq!(manager.draft.password, "아직안누른비밀번호");

        // 다른 줄을 고르는 것은 종전대로 — 그 사이트의 설정이 새로 실린다
        let 둘째 = store.add("스테이징");
        manager.select(&store, 둘째);
        assert_eq!(manager.selected, Some(둘째));
        assert_eq!(manager.draft.host, "");
        assert_eq!(manager.draft.password, "");
    }

    #[test]
    fn 이름을_고치다_대화를_닫아도_저장된다() {
        // Enter를 누르지 않고 `확인(O)`·`연결(C)`·`X`로 끝내는 길 — 편집 중이던 이름이
        // 버려지면 사용자가 보기에는 "이름을 바꿔도 저장되지 않는" 것이 된다
        let (mut manager, mut store, id) = manager_with_site();

        manager.apply_list_action(ListAction::StartRename, &mut store);
        manager.renaming = Some("스테이징".to_owned());
        manager.close(&mut store);

        assert_eq!(store.get(id).expect("사이트").name, "스테이징");
        assert_eq!(manager.renaming, None, "닫은 뒤에는 편집이 남지 않는다");
    }

    #[test]
    fn 고른_사이트가_없으면_세_버튼이_아무_일도_하지_않는다() {
        // plan Edge Case — 사이트 0개에서 `삭제(D)`
        let mut store = SiteStore::new();
        let mut manager = SiteManager::new();
        manager.open_new();
        for action in [
            ListAction::StartRename,
            ListAction::Delete,
            ListAction::Duplicate,
        ] {
            manager.apply_list_action(action, &mut store);
        }
        assert!(store.is_empty());
        assert_eq!(manager.renaming, None);
    }

    #[test]
    fn 새_사이트는_고른_것이_없어도_목록에_항목을_더한다() {
        // FR-27 — 세 버튼과 달리 `새 사이트`만은 선택 가드보다 앞에서 갈린다.
        // 이름이 겹치면 `SiteStore`가 `(2)`를 붙인다
        let _guard =
            crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
        let mut store = SiteStore::new();
        let mut manager = SiteManager::new();
        manager.open_new();
        assert_eq!(manager.selected, None, "빈 초안으로 열린다");

        manager.apply_list_action(ListAction::New, &mut store);
        assert_eq!(store.sites().len(), 1);
        assert_eq!(store.sites()[0].name, "새 사이트");
        assert_eq!(
            manager.selected,
            Some(store.sites()[0].id),
            "그것이 골라진다"
        );

        manager.apply_list_action(ListAction::New, &mut store);
        assert_eq!(store.sites().len(), 2);
        assert_eq!(store.sites()[1].name, "새 사이트 (2)");
        assert_eq!(
            manager.selected,
            Some(store.sites()[1].id),
            "나중 것이 골라진다"
        );

        // **그 경로가 실제로 빈 호스트를 낳는다** — 주소를 적어야 등록이 끝난다.
        // 고르는 자리(사이드바·연결 메뉴·새 탭 메뉴)에도 서지 않는다
        assert!(manager.draft.host.is_empty());
        assert_eq!(manager.commit(&mut store), None, "호스트가 비어 거부된다");
        assert_eq!(
            manager.error.as_deref(),
            Some(crate::i18n::site_error_no_host())
        );
        assert_eq!(store.visible().count(), 0);
    }

    #[test]
    fn 항목_메뉴_세_줄은_윗줄_버튼과_같은_조작이다() {
        // FR-27 — 메뉴는 같은 조작에 이르는 두 번째 길이지 새 조작이 아니다.
        // 윗줄 버튼(`show_list_buttons`)이 내는 셋과 같은 `ListAction`이어야 한다
        let _guard =
            crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
        let items = row_menu_items();
        assert_eq!(
            items.map(|(label, _)| label),
            ["이름 바꾸기", "삭제", "복사"],
            "문구에 단축키 표기를 붙이지 않는다"
        );
        assert_eq!(
            items.map(|(_, action)| action),
            [
                ListAction::StartRename,
                ListAction::Delete,
                ListAction::Duplicate
            ],
            "윗줄 버튼 세 칸과 같은 조작이다"
        );
    }

    #[test]
    fn 빈_자리_메뉴_세_줄은_아랫줄_버튼과_같은_조작이다() {
        // FR-27·FR-59 — 빈 자리 메뉴도 아랫줄 버튼 세 칸과 같은 조작을 낸다
        let _guard =
            crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
        let mut store = SiteStore::new();
        store.add("배포 서버");
        let items = well_menu_items(&store);
        assert_eq!(
            items.each_ref().map(|(label, ..)| *label),
            ["새 사이트", "내보내기", "가져오기"]
        );
        assert_eq!(
            items.each_ref().map(|(_, outcome, _)| *outcome),
            [
                BottomOutcome {
                    list: Some(ListAction::New),
                    exchange: None
                },
                BottomOutcome {
                    list: None,
                    exchange: Some(ExchangeAction::Export)
                },
                BottomOutcome {
                    list: None,
                    exchange: Some(ExchangeAction::Import)
                },
            ]
        );
    }

    #[test]
    fn 등록된_사이트가_없으면_내보내기_줄이_잠긴다() {
        // 아랫줄 버튼과 같은 판정이다 — 내보낼 것이 없으면 눌러도 할 일이 없다
        let mut store = SiteStore::new();
        assert_eq!(
            well_menu_items(&store).each_ref().map(|(_, _, on)| *on),
            [true, false, true],
            "사이트가 없으면 `내보내기`만 잠긴다"
        );
        store.add("배포 서버");
        assert_eq!(
            well_menu_items(&store).each_ref().map(|(_, _, on)| *on),
            [true, true, true],
            "사이트가 있으면 셋 다 열린다"
        );
    }

    #[test]
    fn 끌어_놓으면_차례가_바뀌고_고른_사이트는_그대로다() {
        // FR-27 — 자리가 바뀌어도 `selected`는 `SiteId`라 가리키는 곳이 흔들리지 않는다
        let mut store = SiteStore::new();
        let ids: Vec<SiteId> = ["첫째", "둘째", "셋째"]
            .into_iter()
            .map(|name| {
                let id = store.add(name);
                if let Some(site) = store.get_mut(id) {
                    site.host = "example.test".to_owned();
                }
                id
            })
            .collect();
        let mut manager = SiteManager::new();
        manager.open(&store, Some(ids[0]));
        assert_eq!(manager.selected, Some(ids[0]));

        // 첫째를 맨 끝으로 끈다 — 삽입 자리 3 → 목적지 2
        let to = widgets::reorder_target(0, 3).expect("자리가 바뀐다");
        manager.apply_list_action(ListAction::Reorder(0, to), &mut store);
        let names: Vec<&str> = store.sites().iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, vec!["둘째", "셋째", "첫째"]);
        assert_eq!(manager.selected, Some(ids[0]), "고른 사이트는 그대로다");
        // 그 차례가 곧 고르는 자리에 서는 차례다
        let visible: Vec<&str> = store.visible().map(|s| s.name.as_str()).collect();
        assert_eq!(visible, vec!["둘째", "셋째", "첫째"]);
    }

    #[test]
    fn 제자리에_놓거나_사이트가_하나뿐이면_차례가_그대로다() {
        // 자기 앞·자기 뒤로 놓는 것은 바꿀 것이 없다
        assert_eq!(widgets::reorder_target(1, 1), None, "자기 앞");
        assert_eq!(widgets::reorder_target(1, 2), None, "자기 뒤");
        // 사이트가 하나면 어디에 놓아도 제자리다
        assert_eq!(widgets::reorder_target(0, 0), None);
        assert_eq!(widgets::reorder_target(0, 1), None);
    }

    #[test]
    fn 사이트를_지운_직후에는_확인이_등록할_것이_없다() {
        // 사용자 보고(2026-09-02): `새 사이트`로 만든 항목을 지운 뒤 `확인(O)`을 누르면
        // 「호스트 주소를 입력해야 등록할 수 있습니다.」가 뜨고 대화가 닫히지 않았다.
        // 지운 직후 상태(`selected` 없음 + 초안 기본값)가 「새 초안을 적는 중」과
        // 구분되지 않아 `commit`으로 넘어갔던 것이 원인이다
        let _guard =
            crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
        let mut store = SiteStore::new();
        let 남길 = store.add("LG");
        if let Some(site) = store.get_mut(남길) {
            site.host = "example.test".to_owned();
        }
        let mut manager = SiteManager::new();
        manager.open(&store, Some(남길));

        // `새 사이트` → 그 항목을 지운다 (버튼과 우클릭 메뉴가 같은 길이다)
        manager.apply_list_action(ListAction::New, &mut store);
        let 지울 = manager.selected.expect("새 사이트가 골라진다");
        manager.apply_list_action(ListAction::Delete, &mut store);
        assert_eq!(
            manager.pending_delete,
            Some(지울),
            "곧바로 지우지 않고 묻는다"
        );
        manager.confirm_delete(지울, &mut store);

        assert_eq!(manager.selected, None, "지운 뒤에는 고른 사이트가 없다");
        assert!(
            manager.nothing_to_register(&store),
            "지운 직후에는 `확인(O)`이 등록할 것이 없다 — 그냥 닫혀야 한다"
        );
        assert_eq!(manager.error, None, "지우기만 했는데 오류가 남았다");
        // 남은 사이트는 그대로다
        assert_eq!(store.sites().len(), 1);
        assert_eq!(store.sites()[0].id, 남길);

        // **왜 `확인(O)`이 `commit` 앞에서 갈라져야 하는가** — 이 상태를 그대로 넘기면
        // 종전 그대로 오류가 난다. 이 단언이 그 기전을 고정한다
        assert_eq!(manager.commit(&mut store), None);
        assert_eq!(
            manager.error.as_deref(),
            Some("호스트 주소를 입력해야 등록할 수 있습니다.")
        );
    }

    #[test]
    fn 고를_것이_없는데_연결을_누르면_까닭을_정확히_알린다() {
        // spec 리뷰 M1 — `확인(O)`만 고치면 같은 상태에서 `연결(C)`이 「호스트 주소를
        // 입력해야 등록할 수 있습니다」를 낸다. 그 문구는 원인을 잘못 알린다:
        // 등록할 값이 모자란 것이 아니라 **붙을 사이트가 없는** 것이다
        let _guard =
            crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
        assert_eq!(
            crate::i18n::site_error_no_selection(),
            "연결할 사이트를 목록에서 고르세요."
        );
        let mut store = SiteStore::new();
        let mut manager = SiteManager::new();
        manager.open_new();
        assert!(manager.nothing_to_register(&store));
        assert_ne!(
            crate::i18n::site_error_no_selection(),
            crate::i18n::site_error_no_host(),
            "두 상황은 원인이 달라 문구도 달라야 한다"
        );
        // **왜 `연결(C)`도 `commit` 앞에서 갈라져야 하는가** — 가드 없이 그대로 넘기면
        // 원인과 어긋난 문구(등록에 호스트가 필요하다)가 뜬다. 이 단언이 그 기전을 고정한다
        assert_eq!(manager.commit(&mut store), None);
        assert_eq!(
            manager.error.as_deref(),
            Some(crate::i18n::site_error_no_host()),
            "가드가 없으면 「고를 사이트가 없다」가 아니라 「호스트가 없다」로 알린다"
        );
    }

    #[test]
    fn 살아_있는_사이트만_고른_것으로_본다() {
        // quality 리뷰 m2 — 같은 거르기가 세 자리에 있어 공용 함수로 묶었다
        let mut store = SiteStore::new();
        let id = store.add("배포 서버");
        assert_eq!(existing_site(Some(id), &store), Some(id));
        assert_eq!(existing_site(None, &store), None);
        store.remove(id);
        assert_eq!(
            existing_site(Some(id), &store),
            None,
            "지워진 id는 걸러진다"
        );
    }

    #[test]
    fn 고를_것이_있거나_초안을_손댔으면_확인이_등록한다() {
        // 위 판정이 너무 넓으면 정상 등록까지 삼킨다 — 두 경우 모두 `commit`으로 가야 한다
        let mut store = SiteStore::new();
        let id = store.add("배포 서버");
        let mut manager = SiteManager::new();

        manager.open(&store, Some(id));
        assert!(
            !manager.nothing_to_register(&store),
            "고른 사이트가 있으면 그것을 갱신한다"
        );

        manager.open_new();
        assert!(
            manager.nothing_to_register(&store),
            "빈 초안은 등록할 것이 없다"
        );
        manager.draft.host = "example.test".to_owned();
        assert!(
            !manager.nothing_to_register(&store),
            "초안을 손댔으면 등록 의도가 있다"
        );
    }

    #[test]
    fn 호스트가_비면_등록을_거부하고_까닭을_남긴다() {
        let _guard =
            crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
        // plan Edge Case — 조용히 실패하면 사용자는 등록된 줄 안다
        let mut store = SiteStore::new();
        let mut manager = SiteManager::new();
        manager.open_new();
        manager.draft.host = "   ".to_owned();
        assert_eq!(manager.commit(&mut store), None);
        assert_eq!(
            manager.error.as_deref(),
            Some("호스트 주소를 입력해야 등록할 수 있습니다.")
        );
        assert!(store.is_empty(), "거부했는데 사이트가 생겼다");
    }

    #[test]
    fn 등록하면_초안이_사이트가_되고_비밀번호는_봉인된다() {
        // Acceptance ⑤·⑥의 저장 쪽 — 이름은 호스트로 잡고 평문은 남지 않는다 (FR-28)
        let mut store = SiteStore::new();
        let mut manager = SiteManager::new();
        manager.open_new();
        manager.draft.host = "example.test".to_owned();
        manager.draft.port = "2222".to_owned();
        manager.draft.protocol = Protocol::Sftp;
        manager.draft.user = "deploy".to_owned();
        manager.draft.password = "초안비밀번호".to_owned();

        let id = manager.commit(&mut store).expect("등록");
        let record = store.get(id).expect("사이트");
        assert_eq!(record.name, "example.test");
        assert_eq!(record.host, "example.test");
        assert_eq!(record.port, 2222);
        assert_eq!(record.protocol, Protocol::Sftp);
        assert_eq!(record.user, "deploy");
        let json = serde_json::to_string(&store).expect("직렬화");
        assert!(!json.contains("초안비밀번호"), "평문이 남았다");
        assert_eq!(store.password(id).as_deref(), Some("초안비밀번호"));
        // 등록한 사이트는 사이드바에도 보인다
        assert!(!store.is_hidden(id));
    }

    #[test]
    fn 키_파일로_등록하면_경로와_암호가_담긴다() {
        // Acceptance ⓓ (FR-66)
        let mut store = SiteStore::new();
        let mut manager = SiteManager::new();
        manager.open_new();
        manager.draft.set_protocol(Protocol::Sftp);
        manager.draft.host = "key.test".to_owned();
        manager.draft.user = "deploy".to_owned();
        manager.draft.logon = LogonType::KeyFile;
        manager.draft.key_path = r"C:\keys\id_ed25519".to_owned();
        manager.draft.key_passphrase = "키암호".to_owned();

        let id = manager.commit(&mut store).expect("등록");
        assert_eq!(
            store.get(id).expect("사이트").key_path,
            Some(std::path::PathBuf::from(r"C:\keys\id_ed25519"))
        );
        assert_eq!(store.key_passphrase(id).as_deref(), Some("키암호"));
    }

    #[test]
    fn 저장된_키_암호와_경로는_편집_상태로_따라온다() {
        // Acceptance ⓔ — 되싣지 않으면 편집만 하고 저장해도 담아 둔 암호가 지워진다
        let mut store = SiteStore::new();
        let id = store.add("키 서버");
        if let Some(record) = store.get_mut(id) {
            record.protocol = Protocol::Sftp;
            record.logon = LogonType::KeyFile;
            record.key_path = Some(std::path::PathBuf::from(r"C:\keys\id_ed25519"));
        }
        assert!(store.set_key_passphrase(id, "담아둔키암호"));

        let mut manager = SiteManager::new();
        manager.open_new();
        manager.select(&store, id);
        assert_eq!(manager.draft.key_path, r"C:\keys\id_ed25519");
        assert_eq!(manager.draft.key_passphrase, "담아둔키암호");

        // 키 값은 그대로 두고 등록에 필요한 주소만 채운다 — 그래도 값이 살아 있어야 한다
        manager.draft.host = "key.test".to_owned();
        let same = manager.commit(&mut store).expect("등록");
        assert_eq!(store.key_passphrase(same).as_deref(), Some("담아둔키암호"));
    }

    #[test]
    fn 키_파일로_바꿔_저장하면_담아_둔_비밀번호가_지워진다() {
        // Acceptance ⓕ (D9) — 익명으로 바꿀 때와 같은 규칙. 쓰지도 않는 비밀을 남기지 않는다
        let mut store = SiteStore::new();
        let id = store.add("배포 서버");
        if let Some(record) = store.get_mut(id) {
            record.protocol = Protocol::Sftp;
            record.logon = LogonType::Normal;
        }
        assert!(store.set_password(id, "쓰지않게될비밀번호"));

        let mut manager = SiteManager::new();
        manager.open_new();
        manager.select(&store, id);
        manager.draft.host = "key.test".to_owned();
        manager.draft.logon = LogonType::KeyFile;
        manager.draft.key_path = r"C:\keys\id_ed25519".to_owned();

        let same = manager.commit(&mut store).expect("등록");
        assert_eq!(store.password(same), None, "쓰지 않는 비밀번호가 남았다");
    }

    #[test]
    fn 키_파일이_아니면_담아_둔_키_값이_지워진다() {
        // 위 규칙의 거울상 — 비밀번호 인증으로 되돌리면 키 경로·암호가 남지 않는다
        let mut store = SiteStore::new();
        let id = store.add("키 서버");
        if let Some(record) = store.get_mut(id) {
            record.protocol = Protocol::Sftp;
            record.logon = LogonType::KeyFile;
            record.key_path = Some(std::path::PathBuf::from(r"C:\keys\id_ed25519"));
        }
        assert!(store.set_key_passphrase(id, "지워질키암호"));

        let mut manager = SiteManager::new();
        manager.open_new();
        manager.select(&store, id);
        manager.draft.host = "key.test".to_owned();
        manager.draft.logon = LogonType::Normal;

        let same = manager.commit(&mut store).expect("등록");
        assert_eq!(store.get(same).expect("사이트").key_path, None);
        assert_eq!(store.key_passphrase(same), None);
    }

    #[test]
    fn 익명으로_등록하면_비밀번호를_담지_않는다() {
        let mut store = SiteStore::new();
        let mut manager = SiteManager::new();
        manager.open_new();
        manager.draft.host = "example.test".to_owned();
        manager.draft.password = "쓰지않을값".to_owned();
        manager.draft.logon = LogonType::Anonymous;

        let id = manager.commit(&mut store).expect("등록");
        assert_eq!(store.password(id), None);
    }

    #[test]
    fn 고른_사이트를_다시_등록하면_새로_만들지_않는다() {
        let (mut manager, mut store, id) = manager_with_site();
        manager.draft.host = "example.test".to_owned();
        assert_eq!(manager.commit(&mut store), Some(id));
        assert_eq!(store.sites().len(), 1, "같은 사이트가 둘이 됐다");
        assert_eq!(
            store.get(id).expect("사이트").name,
            "배포 서버",
            "이름은 목록이 정한다 — 등록이 호스트로 덮어쓰지 않는다"
        );
    }

    #[test]
    fn 저장된_비밀번호는_편집_상태로_따라온다() {
        // 빈칸으로 보이면 사용자는 저장된 적이 없다고 읽고, 그대로 등록하면 지워진다
        let mut store = SiteStore::new();
        let id = store.add("배포 서버");
        assert!(store.set_password(id, "저장된비밀번호"));
        let draft = Draft::load(&store, id).expect("초안");
        assert_eq!(draft.password, "저장된비밀번호");
    }

    #[test]
    fn 대화를_닫으면_초안이_사라진다() {
        // plan Edge Case — `Esc`로 닫으면 초안 폐기. 평문 비밀번호도 여기서 함께 버려진다
        let mut manager = SiteManager::new();
        manager.open_new();
        manager.draft.host = "example.test".to_owned();
        manager.draft.password = "버려질값".to_owned();
        manager.close(&mut SiteStore::new());
        assert!(!manager.is_open());
        assert_eq!(manager.draft, Draft::default());
    }

    #[test]
    fn 두_번째_세_번째_탭_문구도_인벤토리_원문_그대로다() {
        let _guard =
            crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
        // 인벤토리 #76~87 (원본 `:442`·`:852`·`:454`·`:457`·`:471-472`·`:867`·`:481`·`:484`)
        assert_eq!(crate::i18n::site_label_transfer_mode(), "전송 모드(T):");
        assert_eq!(transfer_options()[0].1, "기본(E)");
        assert_eq!(transfer_options()[1].1, "능동형(A)");
        assert_eq!(transfer_options()[2].1, "수동형(P)");
        assert_eq!(crate::i18n::site_label_limit(), "동시 연결 수 제한(L)");
        assert_eq!(
            crate::i18n::site_label_limit_value(),
            "최대 동시 연결 수(M):"
        );
        assert_eq!(
            crate::i18n::site_charset_heading(),
            "서버에서 파일명에 사용하는 문자셋"
        );
        assert_eq!(crate::i18n::site_charset_label(), "인코딩:");
        assert_eq!(charset_options()[0], "UTF-8(U)");
        assert_eq!(charset_options()[1], "문자셋 직접 설정(C)");
        assert_eq!(crate::i18n::site_label_encoding(), "인코딩(E):");
        assert_eq!(
            crate::i18n::site_charset_warning(),
            "문자셋을 잘못 지정하면 파일 이름이 깨져 보일 수 있습니다."
        );
        assert_eq!(ENCODING_WIDTH, 210.0);
    }

    #[test]
    fn 제한을_켜야_최대_연결_수를_고칠_수_있다() {
        // Acceptance ② (인벤토리 #81) — 꺼져 있으면 흐림 + 조작 불가
        let mut draft = Draft::default();
        assert!(!draft.limit_enabled());
        assert_eq!(draft.connection_limit(), None, "꺼져 있으면 제한 없음이다");
        draft.limit_on = true;
        draft.limit = 4;
        assert!(draft.limit_enabled());
        assert_eq!(draft.connection_limit(), Some(4));
    }

    #[test]
    fn 직접_설정을_골라야_인코딩을_적을_수_있다() {
        // Acceptance ③ (인벤토리 #86)
        let mut draft = Draft::default();
        assert!(!draft.encoding_enabled());
        assert_eq!(draft.charset(), Charset::Utf8);
        draft.charset_custom = true;
        draft.encoding = "  CP949  ".to_owned();
        assert!(draft.encoding_enabled());
        // 앞뒤 공백은 떼고 담는다 — 이름 대조에 걸리면 알아듣지 못한다
        assert_eq!(draft.charset(), Charset::Named("CP949".to_owned()));
    }

    #[test]
    fn 스피너_값은_범위를_벗어나지_않는다() {
        // Acceptance ④ — 1~10
        let mut draft = Draft {
            limit_on: true,
            limit: 200,
            ..Draft::default()
        };
        assert_eq!(draft.connection_limit(), Some(10));
        draft.limit = 0;
        assert_eq!(draft.connection_limit(), Some(1));
    }

    #[test]
    fn 설정한_최대_연결_수가_채널_배정에_그대로_닿는다() {
        // Acceptance ⑤ (FR-45) — 화면 값이 `SiteRecord`를 거쳐 연결 관리자에 닿는 경로를 고정한다.
        // 이 사슬이 끊기면 UI만 있고 동작은 예전 그대로가 된다
        let mut store = SiteStore::new();
        let mut manager = SiteManager::new();
        manager.open_new();
        manager.draft.host = "example.test".to_owned();
        manager.draft.limit_on = true;
        manager.draft.limit = 2;
        manager.draft.transfer_mode = TransferMode::Passive;
        manager.draft.charset_custom = true;
        manager.draft.encoding = "CP949".to_owned();

        let id = manager.commit(&mut store).expect("등록");
        let record = store.get(id).expect("사이트").clone();
        assert_eq!(record.connection_limit, Some(2));
        assert_eq!(record.transfer_mode, TransferMode::Passive);
        assert_eq!(record.charset, Charset::Named("CP949".to_owned()));

        // 상한 2 = 탐색 1 + 전송 1 (D4)
        let connections = ConnectionManager::new(std::sync::Arc::new(|| {}));
        assert_eq!(connections.transfer_slots(&record), 1);
    }

    #[test]
    fn 편집_상태로_불러오면_두_탭_값도_따라온다() {
        let mut store = SiteStore::new();
        let id = store.add("배포 서버");
        if let Some(record) = store.get_mut(id) {
            record.host = "example.test".to_owned();
            record.connection_limit = Some(5);
            record.transfer_mode = TransferMode::Active;
            record.charset = Charset::Named("EUC-KR".to_owned());
        }
        let draft = Draft::load(&store, id).expect("초안");
        assert!(draft.limit_enabled());
        assert_eq!(draft.limit, 5);
        assert_eq!(draft.transfer_mode, TransferMode::Active);
        assert!(draft.encoding_enabled());
        assert_eq!(draft.encoding, "EUC-KR");
    }
}
