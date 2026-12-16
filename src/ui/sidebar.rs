//! 좌측 사이드바 — 워크스페이스 2줄 카드 목록(FR-15~FR-19)과 그 아래 **연결 섹션**(FR-28·FR-33)을
//! 한 스크롤에 잇는다. 원본 디자인도 사이드바 전체가 한 컬럼이라, 워크스페이스가 많으면
//! 연결 섹션이 아래로 밀리며 함께 스크롤된다.
//!
//! 아래 시각 상수·색은 초기 Win32 판에서 **그대로 옮겨 온 값**이다
//! (part2 D3 — 사용자가 승인한 화면이라 이식에서 임의로 바꾸지 않는다).
//! 폭 토큰만 `app::settings`가 소유한다(세션 저장값 검증이 같은 범위를 쓰기 때문).
//!
//! 이 위젯은 워크스페이스를 **소유하지 않는다** — 목록을 받아 그리고,
//! 사용자 조작은 `SidebarAction` 값으로 돌려준다. 실제 변경은 `ui::app`이 한다.
use crate::remote::types::SiteId;

pub(crate) const CONNECT_HEADER_TOP: f32 = 14.0;
pub(crate) const SITE_ROW_HEIGHT: f32 = 36.0;
pub(crate) const SITE_EDGE_WIDTH: f32 = 2.0;
pub(crate) const SITE_DOT: f32 = 7.0;
pub(crate) const DELETE_SITE_SHORTCUT: &str = "Del";

/// 사이드바에서 올라온 사용자 조작. 목록을 바꾸는 일은 전부 호출부의 몫이다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SidebarAction {
    Select(usize),
    Add,
    Rename(usize, String),
    Remove(usize),
    /// `from` 항목을 목록의 `to` 자리로 옮긴다 (`WorkspaceList::reorder`와 같은 계약)
    Reorder(usize, usize),
    ToggleFold(usize),

    // ── 연결 섹션 (FR-28·FR-33, 인벤토리 #1~10) ──
    /// 사이트 행 클릭 — 고르기만 한다
    SelectSite(SiteId),
    /// 사이트 행 더블클릭·연결 메뉴 선택 — 이 사이트로 연결한다 (인벤토리 #4·#7)
    ConnectSite(SiteId),
    /// **목록에서 지운다** — 그 사이트의 연결·원격 탭·전송 큐 항목을 함께 걷어낸다 (FR-29).
    /// 사이트 기록만은 사이트 관리자에 남아 되돌릴 수 있다 (인벤토리 #10)
    RemoveSite(SiteId),
    /// 헤더 `⟳` (인벤토리 #2)
    RefreshSites,
    /// 헤더 `+` (인벤토리 #3) — 연결 메뉴는 사이드바가 직접 띄우므로 이 조작은
    /// 메뉴가 열렸다는 사실만 알린다(호출부가 상태 줄 등에 쓸 수 있다)
    OpenConnectMenu,
    /// `사이트 관리자` (인벤토리 #8 — 문구는 2026-08-20에 원본과 갈렸다) — 관리자를 연다
    OpenSiteManager,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 연결_섹션_문구는_인벤토리_원문_그대로다() {
        // 인벤토리 #1·#6·#8·#10 — 다듬으면 화면과 명세가 갈린다.
        // **카탈로그를 거쳐도 한국어 값은 원문이어야 한다** — 그것을 여기서 잡는다
        let _guard =
            crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
        assert_eq!(crate::i18n::connect(), "연결");
        assert_eq!(crate::i18n::sidebar_saved_sites(), "등록된 사이트");
        // 이 항목만 **원본과 갈린다** — 사용자 요청(2026-08-20)으로 문구를 바꿨다 (FR-59)
        assert_eq!(crate::i18n::sidebar_site_manager(), "사이트 관리자");
        assert_eq!(crate::i18n::delete(), "삭제");
        assert_eq!(DELETE_SITE_SHORTCUT, "Del");
    }

    #[test]
    fn 연결_섹션_치수는_원본과_같다() {
        // 인벤토리 #4·#5·#6·#9 · 시각 속성 표
        assert_eq!(SITE_ROW_HEIGHT, 36.0);
        assert_eq!(SITE_DOT, 7.0);
        assert_eq!(SITE_EDGE_WIDTH, 2.0);
        assert_eq!(CONNECT_HEADER_TOP, 14.0);
    }

    #[test]
    fn 사이드바_기본_폭은_260이다() {
        // Acceptance ⑤ · D24 — 저장된 폭이 있으면 그것이 이긴다(세션 복원이 덮어쓴다)
        assert_eq!(crate::app::settings::SIDEBAR_DEFAULT_WIDTH, 260);
    }
}
