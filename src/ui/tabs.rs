//! 탭 스트립 — 패널별 독립 탭 (FR-3)과 분할 버튼 (FR-1 진입점).
//!
//! 상태는 `panel::tabs::TabsModel`(순수 모델)이 갖고, 이 파일은 그리기와 입력만 한다.
//!
//! 탭 하나는 **한 덩어리 위젯**이다 — 제목과 닫기 버튼을 각각 `Button`으로 두면
//! 저마다 프레임·여백을 그려 두 개의 사각형으로 보인다(Windows 11 탐색기는 한 탭 안에
//! 아이콘·제목·닫기가 들어 있다). 그래서 영역만 잡고 내용은 직접 그린다.
use crate::panel::tabs::TabId;
use crate::remote::types::SiteId;
use crate::ui::menu::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabMark {
    Plain,
    Download,
    Upload,
}

pub fn tab_mark(id: TabId, targets: TransferTargets) -> TabMark {
    if targets.download == Some(id) {
        TabMark::Download
    } else if targets.upload == Some(id) {
        TabMark::Upload
    } else {
        TabMark::Plain
    }
}

pub fn mark_dimmed(phase: Option<&crate::panel::tabs::TabPhase>) -> bool {
    phase.is_some_and(|phase| *phase != crate::panel::tabs::TabPhase::Ok)
}

// ── 새 탭 메뉴 (FR-33) ──

/// 전송 대상 탭과 지금 할 수 있는 일 — 앱이 정해 패널·탭 스트립으로 내려보낸다 (FR-54).
///
/// 화면에 보이는 것과 실제로 가는 곳이 **같은 값에서 나와야** 하므로, 아이콘을 그리는 쪽과
/// 메뉴를 여닫는 쪽과 전송을 만드는 쪽이 모두 이 한 값을 본다.
///
/// 값을 정하는 곳은 `ui::app`인데 **정의는 여기 둔다** — 이 파일이 그리기에 쓰므로 `ui::app`에
/// 두면 `ui::tabs` → `ui::app`이라는 상향 의존이 생긴다. 아래로 흐르는 값은 아래에 둔다
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TransferTargets {
    /// 받기 아이콘을 그릴 로컬 탭
    pub download: Option<TabId>,
    /// 올리기 아이콘을 그릴 원격 탭
    pub upload: Option<TabId>,
    /// 받기가 지금 뜻이 있는가 — 받을 곳이 정해져 있다
    pub can_download: bool,
    /// 올리기가 지금 뜻이 있는가 — 올릴 곳이 연결돼 있고 올릴 것도 골라져 있다
    pub can_upload: bool,
}

/// 탭 스트립이 상위(패널)에 돌려주는 조작.
/// 탭 조작과 메뉴 명령은 서로 독립이라 한 프레임에 함께 나올 수 있다
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct TabStripOutcome {
    pub tab: Option<TabAction>,
    /// 드롭다운에서 고르거나 사이드바에서 끌어다 놓은 사이트 — 새 원격 탭으로 연다 (FR-33·FR-38)
    pub open_site: Option<SiteId>,
    /// 패널 메뉴에서 고른 명령 — 대상은 **이 스트립이 속한 패널**이다 (plan D16)
    pub command: Option<Command>,
}

/// 탭 하나에 대한 조작 — 스트립 전체 결과는 `TabStripOutcome`이 담는다
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TabAction {
    Switch(usize),
    Close(usize),
    New,
    OpenSite(crate::remote::types::SiteId),
}

/// 탭 제목 말줄임 — 긴 폴더명이 스트립을 다 차지하지 않게 한다
pub(crate) fn elide(title: &str) -> String {
    // 문자 수 기준 — 한글은 폭이 넓어 대략 절반으로 잡는다
    const MAX_CHARS: usize = 16;
    let count = title.chars().count();
    if count <= MAX_CHARS {
        return title.to_owned();
    }
    let kept: String = title.chars().take(MAX_CHARS - 1).collect();
    format!("{kept}…")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 짧은_제목은_그대로_둔다() {
        assert_eq!(elide("문서"), "문서");
        assert_eq!(elide("Downloads"), "Downloads");
    }

    #[test]
    fn 긴_제목은_말줄임한다() {
        let long = "아주아주아주아주아주아주긴폴더이름입니다";
        let out = elide(long);
        assert!(out.ends_with('…'));
        assert_eq!(out.chars().count(), 16);
    }

    #[test]
    fn 경계_길이는_자르지_않는다() {
        let exact: String = "가".repeat(16);
        assert_eq!(elide(&exact), exact);
    }

    fn ids() -> (TabId, TabId, TabId) {
        use crate::panel::tabs::{TabState, TabsModel};
        let mut model = TabsModel::new(TabState::new(std::path::PathBuf::from(r"C:\")));
        model.add(TabState::new(std::path::PathBuf::from(r"C:\a")));
        model.add(TabState::new(std::path::PathBuf::from(r"C:\b")));
        let ids: Vec<TabId> = model.tabs().iter().map(|tab| tab.id).collect();
        (ids[0], ids[1], ids[2])
    }

    #[test]
    fn 받기_대상_탭은_받기_화살표를_단다() {
        let (down, up, plain) = ids();
        let targets = TransferTargets {
            download: Some(down),
            upload: Some(up),
            can_download: true,
            can_upload: true,
        };
        assert_eq!(tab_mark(down, targets), TabMark::Download);
        assert_eq!(tab_mark(up, targets), TabMark::Upload);
        assert_eq!(tab_mark(plain, targets), TabMark::Plain);
    }

    #[test]
    fn 대상이_없으면_모든_탭이_폴더다() {
        let (a, b, _) = ids();
        assert_eq!(tab_mark(a, TransferTargets::default()), TabMark::Plain);
        assert_eq!(tab_mark(b, TransferTargets::default()), TabMark::Plain);
    }

    #[test]
    fn 끊긴_원격_탭은_대상이어도_아이콘이_흐리다() {
        use crate::panel::tabs::TabPhase;
        assert!(!mark_dimmed(None), "로컬 탭은 늘 또렷하다");
        assert!(!mark_dimmed(Some(&TabPhase::Ok)));
        assert!(mark_dimmed(Some(&TabPhase::Connecting)));
        assert!(mark_dimmed(Some(&TabPhase::New)));
    }
}
