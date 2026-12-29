//! 앱 모델 — 창 상태·COM·셸 호스트와 전역 공유 자원을 보유한다(그리기는 `ui::window`).
//!
//! 실제 탐색은 `ui::panel::PanelState`가 담당하고, 그 패널들을 담은 분할 화면 한 벌이
//! `WorkspaceView`다. 이 구조체는 워크스페이스 목록(사이드바)과 뷰들을 잇는 그릇이다.
use crate::app::drives::DriveList;
use crate::app::favorites::FavoriteStore;
use crate::app::layout::TreeShape;
use crate::app::layout::{LayoutTree, PanelId, Rect as LayoutRect, SplitDir, SplitPlace};
use crate::app::recent::RecentPaths;
use crate::app::settings::{
    AppSettings, SIDEBAR_DEFAULT_WIDTH, Session, SidebarSession, WindowState, remote_refresh_secs,
};
use crate::app::workspace::{WorkspaceId, WorkspaceList};
use crate::fs::icons::IconCache;
use crate::panel::dir_cache::DirCache;
use crate::panel::tabs::{TabId, TabSource};
use crate::remote::connection::{ConnectionId, TransferDirection};
use crate::remote::manager::ConnectionManager;
use crate::remote::queue::TransferQueue;
use crate::remote::sites::SiteStore;
use crate::remote::transfer::TransferRunner;
use crate::remote::tree_cache::TreeCache;
use crate::remote::types::{RemotePath, SiteId};
use crate::ui::app_icon;
use crate::ui::dock::{DockAction, DockState};
use crate::ui::font_scan::FontScan;
use crate::ui::license_dialog::LicenseDialog;
use crate::ui::list_common;
use crate::ui::menu::{self, Command};
use crate::ui::panel::PanelState;
use crate::ui::queue_panel::{self, QueueAction};
use crate::ui::remote_states::HostKeyGate;
use crate::ui::session::{self, PanelTabs, RemoteSnapshot, TabSpec, WorkspaceState};
use crate::ui::settings_dialog::SettingsDialog;
use crate::ui::shell_host::ShellHost;
use crate::ui::sidebar::SidebarAction;
use crate::ui::site_manager::SiteManager;
use crate::ui::tabs::TransferTargets;
use crate::ui::theme;
use crate::ui::toast::Toast;
use crate::ui::tray::{Tray, TrayEvent};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};

mod autosave;
mod compare;
mod dock;
#[cfg(any(test, debug_assertions))]
mod fake_remote;
mod remote;
pub(crate) mod shell_menu;
mod transfer_conflict;
mod update;

pub use dock::{AppStatus, DockEvent, DockStrip, QueueCell, QueueMenuRow, QueueRowView};
#[cfg(debug_assertions)]
pub use fake_remote::fake_remote_requested;
pub use remote::RemoteDialogView;
use remote::{RelistPending, RemoteOps};
use transfer_conflict::ConflictCheck;
pub use update::UPDATE_DIALOG_WIDTH;

/// 세션이 없을 때의 창 크기·위치 (첫 실행)
const DEFAULT_WINDOW: WindowState = WindowState {
    x: 0,
    y: 0,
    w: 1100,
    h: 700,
    maximized: false,
};

/// 모델이 창에 청하는 일 — 창을 쥔 GPUI 쪽이 받아 실행한다
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowRequest {
    Hide,
    Show,
    Quit,
}

/// UI 스레드의 COM 아파트먼트 상태.
/// 셸 컨텍스트 메뉴(`IContextMenu`)는 STA를 요구하므로 셸 연동 가용 여부가 여기서 갈린다
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ComStatus {
    /// STA 확보 — 이 프로세스가 초기화했거나(S_OK) 이미 초기화돼 있었다(S_FALSE)
    Sta { owned: bool },
    /// 다른 아파트먼트로 이미 초기화됨 — 셸 메뉴 사용 불가
    WrongApartment,
    /// 그 외 실패
    Failed,
}

impl ComStatus {
    /// 셸 메뉴를 띄울 수 있는 상태인가.
    /// 실패 원인(`WrongApartment`/`Failed`)은 사용자가 취할 행동이 같아 화면에서는 구분하지 않는다
    pub fn is_available(self) -> bool {
        matches!(self, ComStatus::Sta { .. })
    }
}

/// COM을 STA로 초기화한다. 반환을 세 갈래로 처리한다 —
/// `S_OK`(이번에 초기화)·`S_FALSE`(이미 초기화됨) 모두 STA 확보로 보고 진행한다.
pub fn init_com() -> ComStatus {
    // 안전성: UI 스레드에서 1회 호출. 인자는 정적 상수이며 반환 HRESULT로만 분기한다
    let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    if hr.is_ok() {
        // S_FALSE면 이미 초기화된 상태라 이 프로세스가 해제 책임을 지지 않는다
        ComStatus::Sta {
            owned: hr == windows::Win32::Foundation::S_OK,
        }
    } else if hr == RPC_E_CHANGED_MODE {
        ComStatus::WrongApartment
    } else {
        ComStatus::Failed
    }
}

/// 이 프로세스가 초기화한 경우에만 COM을 해제한다.
///
/// # Safety
///
/// `init_com`이 `S_OK`를 받은 **같은 스레드에서 1회만** 호출해야 한다.
/// 다른 스레드에서 부르거나 중복 호출하면 COM 참조 계수가 어긋난다.
pub unsafe fn uninit_com(com: ComStatus) {
    if let ComStatus::Sta { owned: true } = com {
        unsafe { CoUninitialize() };
    }
}

/// 닫기 요청을 창 숨김으로 바꿔야 하는가 (FR-50).
///
/// 셋 다 참일 때만 숨긴다:
/// - 사용자가 `종료` 토글을 켰다
/// - 트레이 아이콘이 **실제로** 올라가 있다 — 없는데 숨기면 창을 되부를 방법이 사라진다
/// - 트레이 메뉴 `종료`로 끝내는 중이 아니다 (그건 진짜 종료다)
fn should_hide_on_close(tray_on_close: bool, tray_present: bool, quitting: bool) -> bool {
    tray_on_close && tray_present && !quitting
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabTarget {
    Split(PanelId, menu::SplitTo),
    Into(PanelId),
    At(PanelId, usize),
}

/// 워크스페이스 한 벌의 탐색 상태 — 분할 트리와 그 패널들 (FR-17).
///
/// 워크스페이스마다 이것을 하나씩 갖고, **처음 선택될 때 비로소 만들어진다**(D1 지연 생성).
/// 한 번도 열지 않은 워크스페이스는 패널도 열거 스레드도 없다
pub struct WorkspaceView {
    /// 분할 트리 — 어느 패널이 화면 어디를 차지하는지 (FR-1)
    layout: LayoutTree,
    /// 패널 실체. 트리는 `PanelId`만 알고 상태는 여기에 있다
    panels: HashMap<PanelId, PanelState>,
    active: PanelId,
    /// 마지막으로 누른 패널의 활성 탭이 로컬이었을 때 그 탭 — **받기 목적지**다 (FR-54).
    ///
    /// 패널이 아니라 **탭**을 기억한다: 한 패널에 로컬 탭과 원격 탭이 섞여 있을 때
    /// (원격 탭을 나눌 자리가 없어 같은 패널에 열린 경우) 패널만 기억하면 원격 탭을 보는
    /// 순간 받기 대상이 사라져 받기가 영영 비활성이 된다.
    /// 세션에는 담지 않는다 — 다시 켜면 아래 폴백 규칙이 곧바로 합리적인 값을 준다
    last_local_tab: Option<TabId>,
    /// 같은 규칙의 원격 쪽 — **올리기 목적지**다 (FR-54)
    last_remote_tab: Option<TabId>,
    /// 두 패널 비교 짝 (FR-79) — 세션에 담지 않는다(다시 켜면 꺼진 채 시작한다)
    compare: Option<compare::ComparePair>,
}

impl WorkspaceView {
    pub(crate) fn layout(&self) -> &LayoutTree {
        &self.layout
    }

    pub(crate) fn set_ratio(&mut self, path: crate::app::layout::NodePath, ratio: f32, axis: i32) {
        let _ = self.layout.set_ratio(path, ratio, axis);
    }

    pub(crate) fn active(&self) -> PanelId {
        self.active
    }

    pub(crate) fn set_active(&mut self, id: PanelId) {
        if self.panels.contains_key(&id) {
            self.active = id;
        }
    }

    pub(crate) fn panel(&self, id: PanelId) -> Option<&PanelState> {
        self.panels.get(&id)
    }

    pub(crate) fn panel_mut(&mut self, id: PanelId) -> Option<&mut PanelState> {
        self.panels.get_mut(&id)
    }

    /// 그 패널을 활성으로 하고 그 자리의 탭으로 바꾼다 (FR-75 — 팔레트에서 고른 탭).
    /// 그 패널이나 자리가 없으면(닫혔다) 아무것도 하지 않고 거짓이다
    fn focus_tab(
        &mut self,
        panel: PanelId,
        index: usize,
        repaint: &crate::ui::repaint::Repaint,
    ) -> bool {
        let Some(state) = self.panels.get_mut(&panel) else {
            return false;
        };
        if index >= state.tabs().len() {
            return false;
        }
        self.active = panel;
        state.switch_tab(index, repaint);
        true
    }

    /// 활성 패널에서 그 로컬 폴더로 간다 (FR-75 — 팔레트에서 고른 경로).
    /// 활성 탭이 로컬이면 그 탭에서 옮기고, 원격이면 원격 탭을 덮지 않고 새 로컬 탭을 연다
    fn open_path(&mut self, path: PathBuf, repaint: &crate::ui::repaint::Repaint) {
        let Some(state) = self.panels.get_mut(&self.active) else {
            return;
        };
        if state.is_remote() {
            state.open_local_tab(path, repaint);
        } else {
            state.navigate_to(path, repaint);
        }
    }

    fn new(start: PathBuf) -> WorkspaceView {
        let (layout, first) = LayoutTree::new();
        let mut panels = HashMap::new();
        panels.insert(first, PanelState::new(start));
        WorkspaceView {
            layout,
            panels,
            active: first,
            // 전송 대상은 첫 조회에서 폴백 규칙이 정한다 (FR-54)
            last_local_tab: None,
            last_remote_tab: None,
            compare: None,
        }
    }

    /// 지정한 패널을 나눈다. 새 패널은 원래 패널과 같은 폴더에서 시작한다.
    ///
    /// 패널마다 있는 분할 버튼은 **자기 패널**을 대상으로 하므로 활성 패널과 다를 수 있다 (D3)
    /// 나뉘었으면 새 패널의 id — **공간이 부족하면 `None`**이다.
    ///
    /// 반환하는 이유: 연결 시 좌우 분할(FR-35)은 분할이 서지 못했을 때 현재 패널의 새 탭으로
    /// 물러서야 하는데, 성공 여부를 알 수 없으면 그 판단을 할 수 없다 (T14 Acceptance ④)
    fn split_panel(
        &mut self,
        target: PanelId,
        dir: SplitDir,
        place: SplitPlace,
        area: LayoutRect,
    ) -> Option<PanelId> {
        // 원격 탭을 보고 있는 패널은 로컬 자리가 없다 — `dir()`이 빈 경로다.
        // 그대로 물려주면 새 패널이 열거할 수 없는 곳을 가리켜 목록이 빈 채로 선다
        // (사용자 보고) — 그때는 시작 폴더에서 시작한다
        let start = self
            .panels
            .get(&target)
            .and_then(|p| p.local_dir().map(Path::to_path_buf))
            .unwrap_or_else(start_dir);
        // 공간이 부족하면 나눌 수 없다 (사용자는 창을 키우면 된다)
        let new_id = self.layout.split(target, dir, place, area).ok()?;
        self.panels.insert(new_id, PanelState::new(start));
        self.active = new_id;
        Some(new_id)
    }

    /// 지정한 패널을 닫는다. 마지막 하나는 닫히지 않는다 (FR-2).
    ///
    /// 닫은 **자리를 흡수한 패널**을 다음 활성으로 삼는다 — 트리 순서상 첫 패널을 고르면
    /// 포커스가 화면 반대편으로 튀어 방금 조작한 위치와 멀어진다.
    ///
    /// 대상이 활성 패널과 다를 수 있다 — 패널 메뉴는 자기 패널을 가리키기 때문이다 (plan D16)
    fn close_panel(&mut self, target: PanelId, area: LayoutRect) {
        let closed = self
            .layout
            .compute_rects(area)
            .panes
            .iter()
            .find(|(id, _)| *id == target)
            .map(|(_, rect)| *rect);
        if self.layout.close(target).is_err() {
            return;
        }
        self.panels.remove(&target);
        let next = closed
            .and_then(|closed| {
                self.layout
                    .compute_rects(area)
                    .panes
                    .into_iter()
                    .max_by_key(|(_, rect)| overlap_area(*rect, closed))
                    .map(|(id, _)| id)
            })
            .or_else(|| self.layout.panel_ids().first().copied());
        if let Some(next) = next {
            self.active = next;
        }
    }

    pub fn move_tab(
        &mut self,
        from: PanelId,
        index: usize,
        target: TabTarget,
        area: LayoutRect,
        repaint: &crate::ui::repaint::Repaint,
    ) -> bool {
        let in_range = self
            .panels
            .get(&from)
            .is_some_and(|panel| index < panel.tabs().len());
        if !in_range || !self.can_move_tab(from, target, area) {
            return false;
        }
        if let TabTarget::At(to, at) = target
            && to == from
        {
            if let Some(panel) = self.panels.get_mut(&from) {
                panel.reorder_tab(index, at);
            }
            self.active = from;
            return true;
        }
        self.split_off_tab(from, index, target, area, repaint)
    }

    pub fn can_move_tab(&self, from: PanelId, target: TabTarget, area: LayoutRect) -> bool {
        let Some(count) = self.panels.get(&from).map(|panel| panel.tabs().len()) else {
            return false;
        };
        let last = count == 1;
        let to = match target {
            TabTarget::Split(panel, _) | TabTarget::Into(panel) | TabTarget::At(panel, _) => panel,
        };
        if !self.panels.contains_key(&to) {
            return false;
        }
        match target {
            TabTarget::At(..) if to == from => true,
            TabTarget::Into(_) if to == from => false,
            _ if last && (to == from || self.layout.panel_count() < 2) => false,
            TabTarget::Split(panel, side) => self.layout.can_split(panel, side.to_layout().0, area),
            TabTarget::Into(_) | TabTarget::At(..) => true,
        }
    }

    fn split_off_tab(
        &mut self,
        from: PanelId,
        index: usize,
        target: TabTarget,
        area: LayoutRect,
        repaint: &crate::ui::repaint::Repaint,
    ) -> bool {
        let opened = match target {
            TabTarget::Split(panel, side) => {
                let (dir, place) = side.to_layout();
                match self.layout.split(panel, dir, place, area) {
                    Ok(id) => Some(id),
                    Err(_) => return false,
                }
            }
            TabTarget::Into(_) | TabTarget::At(..) => None,
        };
        let detached = match self.panels.get(&from).map(|panel| panel.tabs().len()) {
            Some(1) => {
                let tab = self.panels.remove(&from).and_then(PanelState::into_tab);
                self.close_panel(from, area);
                tab
            }
            _ => self
                .panels
                .get_mut(&from)
                .and_then(|panel| panel.detach_tab(index, repaint)),
        };
        let Some((tab, mode)) = detached else {
            if let Some(id) = opened {
                let _ = self.layout.close(id);
            }
            return false;
        };
        let (panel, at) = match (target, opened) {
            (_, Some(id)) => {
                self.panels
                    .insert(id, PanelState::from_tab(tab, mode, repaint));
                self.active = id;
                return true;
            }
            (TabTarget::At(panel, at), None) => (panel, at),
            (TabTarget::Into(panel) | TabTarget::Split(panel, _), None) => (panel, usize::MAX),
        };
        if let Some(state) = self.panels.get_mut(&panel) {
            state.adopt_tab(at, tab, mode, repaint);
        }
        self.active = panel;
        true
    }

    /// 저장된 상태로 워크스페이스를 되살린다 (FR-11·FR-20).
    /// 패널은 분할 트리 리프의 walk 순서로 짝지어진다(`settings` 스키마 계약)
    fn from_state(state: &WorkspaceState) -> WorkspaceView {
        let (layout, ids) = LayoutTree::from_shape(&state.shape);
        let Some(&first) = ids.first() else {
            return WorkspaceView::new(start_dir());
        };
        let mut panels = HashMap::new();
        for (&id, tabs) in ids.iter().zip(&state.panels) {
            let panel = PanelState::from_tabs(tabs).unwrap_or_else(|| PanelState::new(start_dir()));
            panels.insert(id, panel);
        }
        WorkspaceView {
            layout,
            panels,
            active: ids.get(state.active_panel).copied().unwrap_or(first),
            // 세션에 담지 않는 값이라 되살릴 것이 없다 — 첫 조회의 폴백이 정한다 (FR-54)
            last_local_tab: None,
            last_remote_tab: None,
            compare: None,
        }
    }

    /// 세션 저장용 스냅숏 — 분할 구조와 패널별 탭을 리프 walk 순서로 담는다
    fn to_state(&self, name: String, collapsed: bool) -> WorkspaceState {
        let ids = self.layout.panel_ids();
        let panels = ids
            .iter()
            .map(|id| match self.panels.get(id) {
                Some(panel) => panel.to_tabs(),
                // 트리에는 있는데 상태가 없는 리프 — 분할 직후가 아니면 생기지 않는다
                None => PanelTabs {
                    tabs: vec![TabSpec::Local(start_dir())],
                    active_tab: 0,
                    ..Default::default()
                },
            })
            .collect();
        WorkspaceState {
            name,
            shape: self.layout.shape(),
            panels,
            active_panel: ids.iter().position(|id| *id == self.active).unwrap_or(0),
            collapsed,
        }
    }

    fn panel_tab_specs(&self) -> Vec<Vec<TabSpec>> {
        self.layout
            .panel_ids()
            .iter()
            .map(|id| {
                self.panels
                    .get(id)
                    .map(PanelState::tab_specs)
                    .unwrap_or_default()
            })
            .collect()
    }

    fn panel_at(&self, walk_index: usize) -> Option<PanelId> {
        self.layout.panel_ids().get(walk_index).copied()
    }

    /// 사이드바 부제에 쓸 현재 폴더 — 활성 패널의 활성 탭 경로
    fn active_dir(&self) -> Option<PathBuf> {
        self.panels.get(&self.active).map(|p| p.dir().to_path_buf())
    }

    /// 내용이 직접 눌린 패널을 전송 대상으로 삼는다 (FR-54).
    ///
    /// 부르는 쪽이 `LayoutOutcome::pressed_panel`로 걸러 주므로 **팝업에 가린 클릭은 오지
    /// 않는다** — 그 판정을 여기서 다시 하지 않는 이유는 가림 여부를 아는 것이 그리기 쪽뿐이기
    /// 때문이다. 종류가 다른 쪽(로컬을 눌렀을 때의 원격 대상)은 그대로 둔다
    fn note_pressed(&mut self, panel: PanelId) {
        let Some(state) = self.panels.get(&panel) else {
            return;
        };
        let id = state.active_tab_id();
        if state.is_remote() {
            self.last_remote_tab = Some(id);
        } else if state.local_dir().is_some() {
            // zip 탭은 받기 대상이 아니다 — 받은 파일을 놓을 로컬 폴더가 없다 (FR-78)
            self.last_local_tab = Some(id);
        }
    }

    /// 탐색기에서 끌어온 것을 그 패널에 놓으면 어디로 가는가 (FR-61) — 받지 않는 자리면 `None`
    fn os_drop_landing(&self, panel: PanelId) -> Option<OsDropTarget> {
        let panel = self.panels.get(&panel)?;
        match (panel.active_site(), panel.remote_dir()) {
            (Some(site), Some(dir)) => Some(OsDropTarget::Remote { site, dir }),
            // zip 탭은 받지 않는다 — 로컬 폴더가 없다 (FR-78)
            _ => panel
                .local_dir()
                .map(|dir| OsDropTarget::Local(dir.to_path_buf())),
        }
    }

    /// 지금의 전송 대상 — 사라진 탭을 가리키고 있으면 먼저 되돌린다 (FR-54)
    fn transfer_targets(&mut self) -> TransferTargets {
        self.last_local_tab = self.resolve_target(self.last_local_tab, false);
        self.last_remote_tab = self.resolve_target(self.last_remote_tab, true);
        TransferTargets {
            download: self.last_local_tab,
            upload: self.last_remote_tab,
            can_download: self.download_dir().is_some(),
            can_upload: self.upload_dir().is_some() && !self.upload_source().is_empty(),
        }
    }

    /// 기억해 둔 대상이 아직 살아 있으면 그대로, 아니면 **활성 탭이 그 종류인 첫 패널**로.
    ///
    /// 폴백이 활성 탭만 보는 이유: 아무 배경 탭이나 집으면 화면에서 아이콘을 찾기 어렵고,
    /// 올리기 원본도 활성 탭의 선택에서만 나온다
    fn resolve_target(&self, current: Option<TabId>, remote: bool) -> Option<TabId> {
        // 그 탭이 아직 그 종류인가 — 받기 대상 탭이 zip 에 들어가면 로컬 폴더가 없다 (FR-78)
        let still_fits = |source: &TabSource| {
            if remote {
                source.is_remote()
            } else {
                source.local_path().is_some()
            }
        };
        if let Some(id) = current
            && self.tab_source(id).is_some_and(still_fits)
        {
            return Some(id);
        }
        self.layout
            .panel_ids()
            .into_iter()
            .filter_map(|id| self.panels.get(&id))
            .find(|panel| {
                if remote {
                    panel.is_remote()
                } else {
                    panel.local_dir().is_some()
                }
            })
            .map(PanelState::active_tab_id)
    }

    /// 그 신원의 탭이 가리키는 곳 — 어느 패널에 있든 찾는다 (배경 탭 포함)
    fn tab_source(&self, id: TabId) -> Option<&TabSource> {
        self.panels.values().find_map(|panel| panel.tab_source(id))
    }

    /// 받기 목적지 — 받기 아이콘이 붙은 탭의 폴더 (FR-54)
    fn download_dir(&self) -> Option<PathBuf> {
        let source = self.tab_source(self.last_local_tab?)?;
        source.local_path().map(Path::to_path_buf)
    }

    /// 올리기 목적지 — 올리기 아이콘이 붙은 탭의 사이트와 원격 폴더 (FR-54).
    ///
    /// **연결된 탭만** 대상이 된다: 연결이 없으면 목록을 조회할 수도 파일을 보낼 수도 없다
    fn upload_dir(&self) -> Option<(SiteId, RemotePath)> {
        match self.tab_source(self.last_remote_tab?)? {
            TabSource::Remote {
                site,
                conn: Some(_),
                path,
                ..
            } => Some((*site, path.clone())),
            _ => None,
        }
    }

    /// 업로드 하위 메뉴에 세울 원격 탭들 (FR-8·FR-39).
    ///
    /// **워크스페이스 안 모든 패널의 모든 탭**을 훑는다 — 배경 탭도 대상이다(2026-08-28
    /// 사용자 결정). 화면에 보이는 것만 세면 배경으로 밀어 둔 원격에는 보낼 길이 없다.
    ///
    /// **연결된 탭만** 담는다(`conn: Some(_)`) — 연결이 없으면 파일을 보낼 수 없다
    /// (`upload_dir`의 기존 판정과 같은 기준). 사이트가 사라진 탭도 뺀다(보낼 곳을 모른다).
    ///
    /// `sites`를 인자로 받는 이유: 탭 순회에 필요한 `panels`는 여기(`WorkspaceView`)에 있고
    /// 사이트 이름은 `ExplorerApp`이 든다 — 한 쪽만으로는 라벨을 만들 수 없다
    fn upload_menu_targets(&self, sites: &SiteStore) -> Vec<UploadTarget> {
        self.layout
            .panel_ids()
            .into_iter()
            .filter_map(|id| self.panels.get(&id))
            .flat_map(|panel| panel.tabs().iter())
            .filter_map(|tab| upload_target_of(&tab.source, sites))
            .collect()
    }

    /// 올릴 것 — **받기 대상 탭이 활성인 패널**의 로컬 선택 (FR-54).
    ///
    /// 그 탭이 배경으로 밀려 있으면 빈 벡터다 — 목록 선택은 패널마다 하나뿐이라 배경 탭의
    /// 선택은 화면에 남아 있지 않다
    fn upload_source(&self) -> Vec<(PathBuf, bool)> {
        let Some(id) = self.last_local_tab else {
            return Vec::new();
        };
        self.panels
            .values()
            .find(|panel| panel.is_active_tab(id))
            .map(PanelState::selected_local)
            .unwrap_or_default()
    }
}

/// 업로드 하위 메뉴의 한 줄 — 어느 원격 탭의 어느 폴더로 보낼 것인가 (FR-8·FR-39)
#[derive(Debug, Clone, PartialEq)]
pub(super) struct UploadTarget {
    pub site: SiteId,
    pub dir: RemotePath,
    /// 화면에 적을 문구 — `upload_menu_label`이 만든다
    pub label: String,
}

/// 탭 하나를 업로드 대상으로 바꾼다 — 대상이 아니면 `None` (FR-8·FR-39).
///
/// **순회에서 떼어 둔 순수 판정**이라 탭을 직접 만들어 시험할 수 있다(패널을 세우지 않고).
///
/// 빠지는 것 셋: 로컬 탭 · **연결이 없는 원격 탭**(보낼 수 없다 — `upload_dir`의 기존 기준) ·
/// 사이트가 사라진 탭(보낼 곳을 모른다)
fn upload_target_of(source: &TabSource, sites: &SiteStore) -> Option<UploadTarget> {
    let &TabSource::Remote {
        site,
        conn: Some(_),
        ref path,
        ..
    } = source
    else {
        return None;
    };
    // 이름은 그때그때 읽는다 — `이름 바꾸기`로 바뀌는데 사본을 들면 옛 이름이 남는다
    let name = sites.get(site)?.name.clone();
    Some(UploadTarget {
        site,
        dir: path.clone(),
        label: upload_menu_label(&name, path),
    })
}

/// 업로드 하위 메뉴 한 줄의 문구 (2026-08-28 사용자 결정).
///
/// **루트를 보고 있으면 사이트 이름만**, 하위 폴더면 사이트 이름과 **마지막 폴더 이름만**
/// 적는다 — 경로 전체를 적으면 깊은 곳에서 줄이 길어져 어느 서버인지가 묻힌다.
///
/// 클립보드·전송에 쓰이는 값이 아니라 **보여 주는 글자**라 여기서 만든다
pub(super) fn upload_menu_label(site_name: &str, path: &RemotePath) -> String {
    match path.file_name() {
        Some(folder) => format!("{site_name} › {folder}"),
        // 루트(`/`)이거나 이름을 뽑을 수 없는 경로 — 사이트 이름만으로 충분하다
        None => site_name.to_owned(),
    }
}

/// 탐색기 앱 상태.
pub struct ExplorerApp {
    com: ComStatus,
    /// 셸 메뉴용 창 핸들 — HWND를 얻지 못하면 `None`(셸 메뉴 비활성)
    shell: Option<ShellHost>,
    /// 아이콘 캐시 — 앱 전역 공유 (패널마다 두면 같은 아이콘을 중복 보관하게 된다)
    icons: IconCache,
    /// 폴더 목록 캐시 — 앱 전역 1벌 (FR-68).
    ///
    /// 패널마다 두면 메모리가 패널·워크스페이스 수만큼 곱해지고, 탭·패널을 옮겨 다닐 때
    /// 적중하지 않는다. 전달 방식은 `icons`와 같다 — 프레임마다 `poll`에 빌려준다
    dir_cache: DirCache,
    /// 워크스페이스 목록(이름·부제·활성) — 표시 데이터의 정본 (FR-15)
    workspaces: WorkspaceList,
    /// 워크스페이스별 탐색 상태 — **방문한 것만** 들어 있다 (D1).
    /// 목록의 인덱스가 아니라 `WorkspaceId`로 잡는다: 순서 변경·삭제로 인덱스는 흔들린다
    views: HashMap<WorkspaceId, WorkspaceView>,
    /// 세션에서 불러왔지만 **아직 열지 않은** 워크스페이스의 저장 상태 (D1 지연 생성).
    /// 처음 선택될 때 이것으로 뷰를 만들고, 그 전에는 저장할 때 그대로 다시 내보낸다
    restored: HashMap<WorkspaceId, WorkspaceState>,
    selected_site: Option<SiteId>,
    /// 마지막으로 관측한 사이드바 폭 — 세션 저장용
    sidebar_width: f32,
    sidebar_collapsed: bool,
    /// 무수식 키(`F2`·`Delete`)를 받는 영역 (FR-12) — 마지막으로 누른 쪽이 갖는다.
    ///
    /// 세션에 담지 않는다: 앱을 다시 띄우면 아무것도 누르지 않은 상태이므로 기본값이 옳다
    key_owner: menu::KeyOwner,
    /// 마지막으로 관측한 창 위치·크기 (최대화가 아닐 때만 갱신 — 최대화 상태를 저장하면
    /// 다음 실행에서 창을 되돌릴 "일반 크기"가 사라진다)
    window: WindowState,
    /// 삭제 확인을 기다리는 워크스페이스 (FR-18).
    /// 인덱스가 아니라 id로 잡는다 — 확인 대화는 프레임을 넘겨 살아 있는데,
    /// 그 사이 순서가 바뀌면 인덱스는 다른 워크스페이스를 가리킨다 (D12 ①과 같은 이유)
    pending_remove: Option<WorkspaceId>,
    /// 사이드바에서 지우기를 기다리는 사이트 (FR-29) — 진행·대기 중인 전송이 있을 때만
    /// 확인을 받는다. 인덱스가 아니라 식별자로 잡는 이유는 위 `pending_remove`와 같다
    pending_site_remove: Option<SiteId>,
    /// 방금 걷어낸 사이트들 (FR-29) — **늦게 도착하는 워커 결과를 버리는 표시**다.
    ///
    /// 폴더 펼치기(`expand_rx`)와 OS 드롭 스캔(`os_drop_rx`)은 다음 프레임에 큐로 들어가므로,
    /// 지운 뒤에 답이 오면 비운 큐가 되살아나 연결별 탭이 다시 선다. 그 사이트를 다시
    /// 연결하면(`connect_site`) 표시를 지운다 — 그때부터는 종전대로 큐에 들어가야 한다
    detached_sites: HashSet<SiteId>,
    /// 앱 전역 설정 (FR-47) — 설정 대화가 바꾸고 각 기능이 읽는다
    settings: AppSettings,
    /// 앱 설정 대화 (FR-47) — 타이틀바 설정 메뉴의 `설정`이 연다
    settings_dialog: SettingsDialog,
    /// 오픈소스 라이선스 대화 (FR-57) — 같은 메뉴의 `오픈소스 라이선스`가 연다
    license_dialog: LicenseDialog,
    /// 일괄 이름 바꾸기 대화 (FR-73) — 둘 이상 고르고 `F2`·우클릭 메뉴 줄이 연다
    bulk_rename: crate::ui::bulk_rename_dialog::BulkRenameDialog,
    /// 빠른 이동 팔레트 (FR-75) — `Ctrl+P`가 연다
    quick_open: crate::ui::palette::QuickOpen,
    /// 고를 수 있는 글꼴 목록 (FR-48) — 워커가 만든다. 앱이 시작할 때 한 번만 읽는다
    font_scan: FontScan,
    /// 알림 영역 아이콘 (FR-50) — `종료` 토글이 켜져 있을 때만 있다. 없애면 아이콘이 사라진다
    tray: Option<Tray>,
    /// 트레이 조작이 오는 통로 — 창 프로시저가 보낸다
    tray_rx: std::sync::mpsc::Receiver<TrayEvent>,
    /// 창을 숨긴 상태인가 (FR-50) — 닫기를 눌렀지만 앱은 살아 있다.
    ///
    hidden: bool,
    /// 트레이 메뉴 `종료`로 끝내는 중인가 — 그때는 닫기를 가로채지 않는다
    quitting: bool,
    hide_on_start: bool,
    /// 열린 원격 연결 전부 — 워크스페이스가 아니라 앱이 쥔다.
    /// 연결은 탭보다 오래 살고 워크스페이스를 넘나들 수 있다 (FR-45·NFR-11)
    manager: ConnectionManager,
    /// 등록된 사이트 (FR-27). 탭·사이드바가 이름·프로토콜을 여기서 읽는다
    sites: SiteStore,
    /// 폴더 트리 즐겨찾기 (FR-56) — 앱에 하나뿐이라 모든 패널·탭이 같은 목록을 본다
    favorites: FavoriteStore,
    /// 최근에 가 본 로컬 폴더 (FR-75) — 빠른 이동 팔레트의 한 출처이며 세션에 담긴다
    recent: RecentPaths,
    /// 트리의 드라이브 줄과 그 연결 상태 (T4) — 즐겨찾기와 같은 이유로 앱에 하나뿐이다.
    /// 값은 시작할 때 띄운 워커가 채우고, 사용자가 드라이브를 열어 볼 때 갱신된다
    drives: DriveList,
    /// 그 워커의 결과를 받는 통로 — 목록과 접근 판정이 따로 도착한다
    drive_scan: Option<std::sync::mpsc::Receiver<crate::fs::drives::DriveScan>>,
    /// 드라이브가 꽂히거나 빠진 것을 알려 오는 통로 (2026-09-09 사용자 요청).
    ///
    /// **`Option`이 아니다** — 위 `drive_scan`은 한 벌의 확인이 끝나면 통로를 놓지만,
    /// 이쪽 워커는 앱이 사는 동안 계속 지켜보므로 놓을 시점이 없다.
    /// 오는 것은 목록뿐이라 접근 판정은 종전대로 주기 확인(FR-67)이 채운다
    drive_watch: std::sync::mpsc::Receiver<Vec<crate::fs::drives::DriveRow>>,
    /// 패널마다 마지막으로 **자동** 재조회한 시각 (FR-67) — 손으로 누른 새로 고침은 세지 않는다.
    /// 세션에 담지 않는다: 앱을 다시 켜면 첫 주기부터 새로 세는 것이 자연스럽다
    auto_refresh_at: HashMap<PanelId, f64>,
    /// 마지막으로 **로컬 재확인**(끊긴 드라이브·즐겨찾기 실재)을 띄운 시각 (FR-67).
    ///
    /// 원격 자동 갱신 설정과 무관하게 기본 틱 위에서 돈다 — 서버 부담이 없는 로컬 일이다
    last_rescan_at: f64,
    /// SFTP 지문 확인 대화와 연결 워커를 잇는 통로 (D15)
    hostkey: HostKeyGate,
    sessions: remote::RemoteSessions,
    /// 사이트 관리자 대화 (FR-27) — 연결 메뉴의 `사이트 관리자`와 실패 화면의 `설정 열기`가 연다
    site_manager: SiteManager,
    /// 짧게 떴다 사라지는 알림 (FR-43) — 창 전역이라 워크스페이스를 넘나든다
    toast: Toast,
    /// 전송 큐 (FR-36) — 연결과 같은 이유로 앱이 쥔다(워크스페이스를 넘나든다)
    queue: TransferQueue,
    /// 큐를 실제 전송으로 옮기는 실행기 (FR-37)
    runner: TransferRunner,
    /// 하단 도크의 화면 상태 (FR-36·FR-40)
    dock: DockState,
    /// 클립보드로 내보낼 것 — 그리기 도중에는 `ctx`를 빌릴 수 없어 프레임 끝에 보낸다
    pending_clipboard: Option<String>,
    /// 서버 로그의 우클릭 메뉴 상태 (FR-40) — 메뉴가 떠 있는 동안 고른 글자를 지킨다
    /// 훑어 달라고 청한 원격 폴더들 — 답이 오면 그 아래 파일을 큐에 넣는다 (FR-38)
    pending_trees: HashMap<u64, (SiteId, RemotePath, PathBuf)>,
    /// 훑기 요청 번호 — 목록 조회의 세대 번호와 섞이지 않게 따로 센다
    next_tree: u64,
    /// 원격 파일 작업 대화의 상태 (FR-39)
    remote_ops: RemoteOps,
    /// 전송이 끝나 다시 읽어야 할 원격 폴더들 (FR-37) — `pump_relist`가 프레임마다 거둔다
    relist: RelistPending,
    /// 상태 줄에 잠깐 띄울 사유와 그 만료 시각 — 원격 파일 작업의 실패(FR-39)와
    /// 로컬 복사의 실패·취소(FR-60)가 같은 자리를 쓴다
    notice: Option<(String, f64)>,
    now: f64,
    /// 지금 펼치고 있는 로컬 폴더 수 (T22 Edge Case) — 상태 줄이 이것을 알린다.
    /// 펼치기는 별도 스레드에서 돌아 화면이 멈추지는 않지만, 아무 표시가 없으면
    /// 사용자는 아무 일도 안 일어난 줄 안다 (F-7 리뷰 M1)
    expanding: usize,
    /// 원격 트리가 읽어 둔 하위 폴더들 (T24)
    tree_cache: TreeCache,
    /// 트리가 청한 조회의 답을 기다리는 자리 — 세대 → (연결, 경로, 캐시 세대)
    pending_tree_lists: HashMap<u64, (ConnectionId, RemotePath, u64)>,
    /// 트리 조회의 세대 번호
    next_tree_list: u64,
    /// 로컬 폴더를 펼친 결과가 오는 통로 (FR-38) — 펼치기는 워커 스레드가 한다
    expand_tx: std::sync::mpsc::Sender<ExpandResult>,
    expand_rx: std::sync::mpsc::Receiver<ExpandResult>,
    /// 같은 이름 확인을 기다리는 전송들 (FR-55) — 답이 온 순서대로 처리한다
    pending_conflicts: Vec<ConflictCheck>,
    /// 확인 번호 발급기
    next_conflict: u64,
    /// 받는 곳의 존재 확인 결과가 오는 통로 — `(확인 번호, 겹친 이름들)`
    conflict_tx: std::sync::mpsc::Sender<(u64, Vec<String>)>,
    conflict_rx: std::sync::mpsc::Receiver<(u64, Vec<String>)>,
    /// 셸 메뉴 워커 (FR-8) — 우리가 그리는 메뉴의 셸 조회를 전부 맡는다. 창 핸들을 얻지
    /// 못했거나 워커를 띄우지 못했으면 `None`이고 그때는 메뉴를 열지 않는다
    menu_worker: Option<crate::fs::shell_menu_worker::ShellMenuWorker>,
    /// 메뉴 한 판마다 새로 매기는 번호 — 늦게 온 옛 판의 응답을 가려낸다
    menu_ticket: u64,
    shell_menu: Option<shell_menu::OpenShellMenu>,
    pending_show_more: Option<shell_menu::PendingShowMore>,
    pending_export: Option<Vec<PathBuf>>,
    modal_open: Option<shell_menu::ModalKind>,
    #[cfg(test)]
    export_log: Vec<Vec<PathBuf>>,
    #[cfg(test)]
    pub(crate) site_file_log: Vec<crate::ui::site_manager::FileRequest>,
    #[cfg(test)]
    pub(crate) palette_log: Vec<crate::app::palette::Target>,
    #[cfg(test)]
    pub(crate) delete_log: Option<Vec<(Vec<PathBuf>, bool)>>,
    #[cfg(test)]
    pub(crate) installer_log: Vec<PathBuf>,
    #[cfg(test)]
    pub(crate) autostart_fake: Option<std::rc::Rc<std::cell::Cell<bool>>>,
    about_dialog: crate::ui::about_dialog::AboutDialog,
    quit_pending: bool,
    open_urls: Vec<&'static str>,
    preview: crate::ui::preview::PreviewPane,
    /// 이름 바꾸기·삭제의 결과를 받는 자리 (FR-64) — 복사와 같은 방식이다
    file_op_tx: std::sync::mpsc::Sender<crate::fs::file_op::FileOpOutcome>,
    file_op_rx: std::sync::mpsc::Receiver<crate::fs::file_op::FileOpOutcome>,
    /// 앱 자체 되돌리기 기록 (FR-74) — 메모리에만, 앱 전체 하나, 최근 50건(사용자 답 Q3)
    undo_log: crate::fs::undo::UndoLog,
    /// 되돌리기 결과를 받는 자리 — `pump_undo`가 거둔다
    undo_tx: std::sync::mpsc::Sender<crate::fs::file_op::UndoOutcome>,
    undo_rx: std::sync::mpsc::Receiver<crate::fs::file_op::UndoOutcome>,
    /// 되돌리기가 돌고 있는가 — 한 번에 하나만 돈다(plan D5)
    undo_running: bool,
    /// 셸 복사의 결과를 받는 자리 (FR-60) — `pump_local_copy`가 프레임마다 거둔다.
    /// 워커가 여럿 돌 수 있어 채널 하나를 나눠 쓴다
    copy_tx: std::sync::mpsc::Sender<crate::fs::file_op::CopyOutcome>,
    copy_rx: std::sync::mpsc::Receiver<crate::fs::file_op::CopyOutcome>,
    /// zip 풀기의 결과를 받는 자리 (FR-78) — `pump_zip_extract`가 프레임마다 거둔다
    zip_extract_tx: std::sync::mpsc::Sender<crate::fs::zip_archive::ExtractOutcome>,
    zip_extract_rx: std::sync::mpsc::Receiver<crate::fs::zip_archive::ExtractOutcome>,
    /// OS에서 끌어온 경로의 폴더 여부를 워커가 재 보낸 결과 (FR-61) —
    /// `(사이트, 놓인 원격 폴더, 항목들)`. 로컬 대상은 재 볼 것이 없어 이 통로를 쓰지 않는다
    os_drop_tx: std::sync::mpsc::Sender<(
        crate::remote::types::SiteId,
        crate::remote::types::RemotePath,
        Vec<list_common::DragItem>,
    )>,
    os_drop_rx: std::sync::mpsc::Receiver<(
        crate::remote::types::SiteId,
        crate::remote::types::RemotePath,
        Vec<list_common::DragItem>,
    )>,
    /// 올리기 확인이 서버에 물어 둔 것 — `조회 세대 → (물어본 연결, 올릴 최상위 이름들)`.
    ///
    /// 키가 확인 번호가 아니라 **보낸 조회 세대**다 — 답에는 세대만 실려 오므로 그것으로
    /// 찾을 수 있어야 한다(`pending_tree_lists`와 같은 규칙).
    ///
    /// 답이 오면 이 이름들을 원격 목록과 대조한다. **사이트가 아니라 연결을** 함께 드는 이유:
    /// 한 사이트는 연결을 여럿 쓰므로(FR-37 — 탐색 1 + 전송 2), 사이트로 거두면 끊긴 것과
    /// 무관한 연결에 물어 둔 확인까지 함께 포기돼 그 전송이 묻지 않고 나간다
    conflict_lists: HashMap<u64, (ConnectionId, Vec<String>)>,
    /// 확인이 끝나 **물어보기를 기다리는** 전송들 — 온 순서대로 하나씩 대화로 올린다
    conflict_queue: Vec<(ConflictCheck, Vec<String>)>,
    /// 지금 떠 있는 확인 대화가 다루는 전송 — 대화는 한 번에 하나만 뜬다
    conflict_dialog: Option<(ConflictCheck, Vec<String>)>,
    /// 워커가 일을 마쳤을 때 화면을 깨우는 통로 — 연결 관리자에 준 것과 같다
    repaint: Arc<dyn Fn() + Send + Sync>,
    /// 자동 업데이트 상태와 워커 (FR-62)
    update: crate::app::update::UpdateService,
    /// 이번 확인이 **손으로 누른 것**인가 — 그때만 결과를 알린다.
    /// 앱이 뜰 때 도는 확인까지 알리면 켤 때마다 알림이 뜬다
    update_asked_by_hand: bool,
    /// 전송이 도는 중에 업데이트를 누르면 뜨는 확인 대화 — 그 시점의 건수를 담는다.
    ///
    /// 건수를 **대화를 띄운 시점의 값으로 굳힌다** — 대화가 떠 있는 동안 전송이 끝나면
    /// 문장이 저 혼자 바뀌어 읽던 사람이 무엇에 동의하는지 흔들린다
    update_confirm: Option<usize>,
    /// 세션이 바뀌었는지 지켜보다 곧 적는 관측기 (`app::autosave`)
    autosave: autosave::AutoSave<Session>,
    /// 세션을 디스크에 적는 워커 (`app::session_saver`) — 저장이 UI 스레드를 기다리게 하지 않는다
    saver: crate::app::session_saver::SessionSaver,
}

impl ExplorerApp {
    /// 창을 만들기 전에 상태를 세운다 — `session`이 있으면 지난 실행의 워크스페이스·사이드바·창 상태를 되살린다 (FR-11·FR-20)
    pub fn new(
        com: ComStatus,
        session: Option<Session>,
        start_hidden: bool,
        repaint: &crate::ui::repaint::Repaint,
    ) -> ExplorerApp {
        let (expand_tx, expand_rx) = std::sync::mpsc::channel();
        let (conflict_tx, conflict_rx) = std::sync::mpsc::channel();
        let (copy_tx, copy_rx) = std::sync::mpsc::channel();
        let (zip_extract_tx, zip_extract_rx) = std::sync::mpsc::channel();
        let (file_op_tx, file_op_rx) = std::sync::mpsc::channel();
        let (undo_tx, undo_rx) = std::sync::mpsc::channel();
        let (os_drop_tx, os_drop_rx) = std::sync::mpsc::channel();
        let wake = repaint.wake();
        let (tray_tx, tray_rx) = std::sync::mpsc::channel();
        crate::ui::tray::install_channel(tray_tx, wake.clone());

        let mut icons = IconCache::new();
        let default_favorites = crate::fs::known_folders::default_favorites(&mut icons);
        let first_watched: Vec<PathBuf> = default_favorites
            .iter()
            .map(|(path, _)| path.clone())
            .collect();

        let mut app = ExplorerApp {
            auto_refresh_at: HashMap::new(),
            com,
            shell: None,
            icons,
            dir_cache: DirCache::new(),
            workspaces: WorkspaceList::new(),
            views: HashMap::new(),
            restored: HashMap::new(),
            selected_site: None,
            sidebar_width: SIDEBAR_DEFAULT_WIDTH as f32,
            sidebar_collapsed: false,
            key_owner: menu::KeyOwner::default(),
            window: DEFAULT_WINDOW,
            pending_remove: None,
            pending_site_remove: None,
            detached_sites: HashSet::new(),
            manager: ConnectionManager::new(wake.clone()),
            sites: SiteStore::new(),
            favorites: FavoriteStore::with_defaults(default_favorites, []),
            recent: RecentPaths::new(),
            drives: DriveList::default(),
            drive_scan: Some(crate::fs::drives::spawn_scan(wake.clone(), first_watched)),
            drive_watch: crate::fs::drives::spawn_watch(wake.clone()),
            last_rescan_at: 0.0,
            hostkey: HostKeyGate::new(),
            sessions: remote::RemoteSessions::Real,
            site_manager: SiteManager::new(),
            toast: Toast::new(),
            queue: TransferQueue::new(),
            runner: TransferRunner::new(),
            dock: DockState::default(),
            settings: AppSettings::default(),
            settings_dialog: SettingsDialog::new(),
            license_dialog: LicenseDialog::new(),
            bulk_rename: crate::ui::bulk_rename_dialog::BulkRenameDialog::new(),
            quick_open: crate::ui::palette::QuickOpen::new(),
            font_scan: FontScan::new(),
            tray: None,
            tray_rx,
            hidden: false,
            quitting: false,
            hide_on_start: start_hidden,
            pending_clipboard: None,
            pending_trees: HashMap::new(),
            next_tree: 0,
            remote_ops: RemoteOps::default(),
            relist: RelistPending::default(),
            notice: None,
            now: 0.0,
            expanding: 0,
            tree_cache: TreeCache::new(),
            pending_tree_lists: HashMap::new(),
            next_tree_list: 0,
            expand_tx,
            expand_rx,
            pending_conflicts: Vec::new(),
            next_conflict: 0,
            menu_worker: None,
            menu_ticket: 0,
            shell_menu: None,
            pending_show_more: None,
            pending_export: None,
            modal_open: None,
            #[cfg(test)]
            export_log: Vec::new(),
            #[cfg(test)]
            site_file_log: Vec::new(),
            #[cfg(test)]
            palette_log: Vec::new(),
            #[cfg(test)]
            delete_log: None,
            #[cfg(test)]
            installer_log: Vec::new(),
            #[cfg(test)]
            autostart_fake: None,
            about_dialog: crate::ui::about_dialog::AboutDialog::default(),
            quit_pending: false,
            open_urls: Vec::new(),
            preview: crate::ui::preview::PreviewPane::new(),
            file_op_tx,
            file_op_rx,
            undo_log: crate::fs::undo::UndoLog::default(),
            undo_tx,
            undo_rx,
            undo_running: false,
            copy_tx,
            copy_rx,
            zip_extract_tx,
            zip_extract_rx,
            os_drop_tx,
            os_drop_rx,
            conflict_tx,
            conflict_rx,
            conflict_lists: HashMap::new(),
            conflict_queue: Vec::new(),
            conflict_dialog: None,
            repaint: wake,
            update: crate::app::update::UpdateService::new(
                crate::app::update::install::is_installed_build(),
            ),
            update_asked_by_hand: false,
            update_confirm: None,
            autosave: autosave::AutoSave::default(),
            saver: crate::app::session_saver::SessionSaver::spawn(
                crate::app::settings::write_session_file,
            ),
        };
        if let Some(session) = session {
            app.apply_session(session);
        }
        crate::app::update::install::clear_update_dir();
        app.update.start_check(app.repaint.clone());
        app
    }

    /// 창이 만들어진 뒤 그 핸들을 넘긴다 — 셸 메뉴 워커·창 전환 효과·창 아이콘이 이 시점에만 가능하다
    pub fn attach_window(&mut self, shell: Option<ShellHost>) {
        if let Some(shell) = &shell {
            crate::app::theme::disable_window_transitions(shell.hwnd());
            crate::app::theme::paint_unpainted_as_window_bg(shell.hwnd());
            app_icon::apply_to_window(shell.hwnd());
        }
        self.menu_worker = shell.as_ref().and_then(ShellHost::spawn_menu_worker);
        self.shell = shell;
    }

    /// 저장된 창 상태 — 창을 띄울 위치·크기·최대화를 정한다
    pub fn window_state(&self) -> &WindowState {
        &self.window
    }

    /// 창이 옮겨지거나 크기가 바뀌었을 때 — 최대화가 아닐 때만 일반 크기를 갱신하고, 창을 숨긴 동안은 아무것도 적지 않는다
    pub fn observe_window(
        &mut self,
        rect: Option<crate::ui::window_start::StartRect>,
        maximized: bool,
    ) {
        if self.hidden {
            return;
        }
        self.window.maximized = maximized;
        if let Some(rect) = rect
            && !maximized
        {
            self.window.x = rect.x;
            self.window.y = rect.y;
            self.window.w = rect.w;
            self.window.h = rect.h;
        }
    }

    /// 프레임마다 그리기 전에 돈다 — 워커 결과를 거두고 저장·재조회 주기를 민다
    pub fn logic(&mut self, now: f64, repaint: &crate::ui::repaint::Repaint) {
        self.now = now;
        self.queue.set_wall_now(system_time_now());
        self.runner
            .set_retry_limit(crate::app::settings::transfer_retry_count(
                self.settings.transfer_retry_count,
            ));
        self.poll_remote(now);
        self.pump_update(now);
        self.pump_relist(now);
        self.poll_drives();
        while let Ok((site, files, empty_folders, skipped)) = self.expand_rx.try_recv() {
            self.expanding = self.expanding.saturating_sub(1);
            if self.detached_sites.contains(&site) {
                continue;
            }
            for (local, remote, size) in files {
                self.queue
                    .enqueue(site, TransferDirection::Upload, local, remote, size);
            }
            self.make_remote_folders(site, empty_folders, now);
            if skipped > 0 {
                self.toast
                    .show(crate::i18n::dynamic::skipped_folders(skipped), now);
            }
        }
        self.drain_conflict_checks();
        self.pump_local_copy(now);
        self.pump_zip_extract(now);
        self.pump_file_op(now);
        self.pump_undo(now);
        self.pump_os_drop_scan();
        self.pump_shell_menu(repaint);
        if self.bulk_rename.poll() {
            repaint.request_after(std::time::Duration::from_millis(100));
        }
        self.runner
            .start_ready(&mut self.queue, &self.manager, &self.sites, now);
        self.ensure_active_view();
        self.icons.expire_unasked_paths();
        self.icons.pump_path_icons();
        if self.icons.has_pending_paths() {
            repaint.request_after(std::time::Duration::from_millis(30));
        }
        let id = self.workspaces.active().id;
        if let Some(view) = self.views.get_mut(&id) {
            let display = crate::ui::panel::DisplayRules {
                show_extensions: self.settings.show_extensions,
                show_hidden: self.settings.show_hidden,
                show_system: self.settings.show_system,
            };
            for panel in view.panels.values_mut() {
                panel.apply_display_rules(display, repaint);
                panel.poll(repaint, &mut self.icons, &mut self.dir_cache);
                if let Some(dir) = panel.take_visited() {
                    self.recent.visit(&dir);
                }
                if let Some((path, stamp)) = panel.take_created() {
                    self.undo_log
                        .push(crate::fs::undo::entry_for_created(&path, stamp));
                }
            }
            view.sync_compare(repaint);
        }
        if self.preview.is_open() {
            let target = self
                .views
                .get(&self.workspaces.active().id)
                .and_then(|view| view.panels.get(&view.active))
                .map_or(crate::ui::preview::PreviewTarget::Nothing, |panel| {
                    panel.preview_target()
                });
            if self.preview.update(target) {
                repaint.request_after(std::time::Duration::from_millis(50));
            }
        }
        self.sync_tab_lines();
        self.pump_auto_refresh(repaint, now);
        self.pump_rescan(now);
        self.pump_autosave(repaint, now);
    }

    /// 트레이·자동 실행 숨김 처리 — 창에 청할 일을 돌려준다 (FR-49·FR-50)
    pub fn window_chores(&mut self, now: f64) -> Vec<WindowRequest> {
        let mut requests = Vec::new();
        self.sync_tray(now);
        while let Ok(event) = self.tray_rx.try_recv() {
            match event {
                TrayEvent::Shown => {
                    if self.hidden {
                        self.hidden = false;
                        requests.push(WindowRequest::Show);
                    }
                }
                TrayEvent::Recreated => self.tray = None,
                TrayEvent::Quit => {
                    self.quitting = true;
                    self.hidden = false;
                    requests.push(WindowRequest::Quit);
                }
            }
        }
        if std::mem::take(&mut self.quit_pending) {
            requests.push(WindowRequest::Quit);
        }
        if self.hide_on_start {
            self.hide_on_start = false;
            if self.settings.tray_on_close && self.tray.is_some() {
                self.persist_session();
                self.hidden = true;
                requests.push(WindowRequest::Hide);
            }
        }
        requests
    }

    /// 닫기 요청 — 트레이로 보낼 상황이면 세션을 저장하고 숨긴 뒤 `false`(닫지 않음)를 준다 (FR-50)
    pub fn close_requested(&mut self) -> bool {
        if !should_hide_on_close(
            self.settings.tray_on_close,
            self.tray.is_some(),
            self.quitting,
        ) {
            return true;
        }
        self.persist_session();
        self.hidden = true;
        if let Some(shell) = &self.shell {
            shell.set_visible(false);
        }
        false
    }

    /// 종료 직전 — 진행 중이던 전송을 대기로 되돌리고 세션을 디스크에 닿을 때까지 저장한다 (FR-11·NFR-7)
    pub fn shutdown(&mut self) {
        self.runner.shutdown(&mut self.queue);
        self.saver.save(&self.collect_session());
        self.saver.finish();
    }

    #[cfg(test)]
    pub(crate) fn use_saver(&mut self, saver: crate::app::session_saver::SessionSaver) {
        self.saver = saver;
    }

    #[cfg(test)]
    pub(crate) fn favorites_mut_for_test(&mut self) -> &mut FavoriteStore {
        &mut self.favorites
    }

    #[cfg(test)]
    pub(crate) fn replace_drives_for_test(&mut self, rows: Vec<crate::fs::drives::DriveRow>) {
        self.drive_scan = None;
        self.drive_watch = std::sync::mpsc::channel().1;
        self.drives.replace(rows);
    }

    #[cfg(test)]
    pub(crate) fn undo_depth(&self) -> usize {
        self.undo_log.len()
    }

    #[cfg(test)]
    pub(crate) fn use_fast_retry(&mut self) {
        let fast = crate::remote::connection::RetryPolicy {
            base: std::time::Duration::from_millis(1),
            max: std::time::Duration::from_millis(1),
            attempts: 1,
        };
        self.manager = ConnectionManager::with_retry(self.repaint.clone(), fast);
    }

    #[cfg(test)]
    pub(crate) fn shell_menu_requested(&self) -> bool {
        self.shell_menu.is_some()
    }

    #[cfg(test)]
    pub(crate) fn queue_len(&self) -> usize {
        self.queue.len()
    }

    #[cfg(test)]
    pub(crate) fn sites_mut(&mut self) -> &mut SiteStore {
        &mut self.sites
    }

    #[cfg(test)]
    pub(crate) fn queue_pending_for_test(&mut self, site: SiteId) {
        self.queue.enqueue(
            site,
            crate::remote::connection::TransferDirection::Download,
            std::env::temp_dir().join("moa-pending.bin"),
            RemotePath::root(),
            1,
        );
    }

    pub(crate) fn notify(&mut self, text: String, now: f64) {
        self.notice = Some((text, now + NOTICE_SECS));
    }

    pub fn notice(&mut self, now: f64) -> Option<(&str, f64)> {
        if self.notice.as_ref().is_some_and(|(_, until)| now >= *until) {
            self.notice = None;
        }
        self.notice
            .as_ref()
            .map(|(text, until)| (text.as_str(), until - now))
    }

    /// 셸 연동 창 핸들 — 창을 얻지 못했으면 `None`
    pub fn shell(&self) -> Option<&ShellHost> {
        self.shell.as_ref()
    }

    /// 사이드바를 접거나 편다 (FR-22 타이틀바 토글)
    pub fn toggle_sidebar(&mut self) {
        self.sidebar_collapsed = !self.sidebar_collapsed;
    }

    pub fn sidebar_collapsed(&self) -> bool {
        self.sidebar_collapsed
    }

    pub fn sidebar_width(&self) -> f32 {
        self.sidebar_width
    }

    /// 활성 워크스페이스 이름 — 타이틀바 가운데에 보인다
    pub fn active_workspace_name(&self) -> &str {
        &self.workspaces.active().name
    }

    /// 화면 글꼴 이름 (FR-48)
    pub fn font_family(&self, text: &gpui::TextSystem) -> String {
        theme::ui_font_family(text, self.settings.selected_font())
    }

    #[cfg(test)]
    pub(crate) fn now_for_test(&self) -> f64 {
        self.now
    }

    #[cfg(test)]
    pub(crate) fn show_toast_for_test(&mut self, text: &str) {
        self.toast.show(text, self.now);
    }

    pub fn toast(&self, now: f64) -> Option<(&str, f64)> {
        self.toast.shown(now)
    }

    pub fn take_open_urls(&mut self) -> Vec<&'static str> {
        std::mem::take(&mut self.open_urls)
    }

    pub fn settings_dialog_open(&self) -> bool {
        self.settings_dialog.is_open()
    }

    pub fn settings(&self) -> &AppSettings {
        &self.settings
    }

    pub fn font_names(&mut self) -> Option<&[String]> {
        self.font_scan.poll();
        self.font_scan.names()
    }

    pub fn ensure_font_scan(
        &mut self,
        text: std::sync::Arc<gpui::TextSystem>,
        repaint: &crate::ui::repaint::Repaint,
    ) {
        self.font_scan.ensure_started(text, repaint);
    }

    #[cfg(test)]
    pub(crate) fn set_font_names_for_test(&mut self, names: Vec<String>) {
        self.font_scan.set_ready_for_test(names);
    }

    pub fn autostart_enabled(&self) -> bool {
        #[cfg(test)]
        if let Some(fake) = &self.autostart_fake {
            return fake.get();
        }
        crate::app::autostart::is_enabled()
    }

    fn set_autostart(&self, on: bool) -> std::io::Result<()> {
        #[cfg(test)]
        if let Some(fake) = &self.autostart_fake {
            fake.set(on);
            return Ok(());
        }
        crate::app::autostart::set_enabled(on)
    }

    pub fn settings_event(
        &mut self,
        event: crate::ui::settings_dialog::SettingsEvent,
    ) -> crate::ui::settings_dialog::SettingsOutcome {
        use crate::ui::settings_dialog::{SettingsEvent, SettingsOutcome, apply};
        let outcome = match event {
            SettingsEvent::Close => {
                self.settings_dialog.close();
                return SettingsOutcome::default();
            }
            SettingsEvent::AutoStart => {
                let on = !self.autostart_enabled();
                match self.set_autostart(on) {
                    Ok(()) => {
                        self.settings.auto_start = on;
                        SettingsOutcome {
                            changed: true,
                            ..SettingsOutcome::default()
                        }
                    }
                    Err(_) => SettingsOutcome {
                        notice: Some(crate::i18n::settings_auto_start_failed()),
                        ..SettingsOutcome::default()
                    },
                }
            }
            event => apply(&event, &mut self.settings),
        };
        if outcome.language_changed {
            crate::i18n::set_language(self.settings.language);
            if let Some(tray) = &self.tray {
                tray.update_tooltip();
            }
        }
        if let Some(notice) = outcome.notice {
            self.toast.show(notice.to_owned(), self.now);
        }
        if outcome.changed {
            self.persist_session();
        }
        outcome
    }

    pub fn license_dialog_open(&self) -> bool {
        self.license_dialog.is_open()
    }

    pub fn about_dialog_open(&self) -> bool {
        self.about_dialog.is_open()
    }

    pub fn about_dialog_mut(&mut self) -> &mut crate::ui::about_dialog::AboutDialog {
        &mut self.about_dialog
    }

    pub fn license_dialog_mut(&mut self) -> &mut LicenseDialog {
        &mut self.license_dialog
    }

    pub fn workspace_list(&self) -> &WorkspaceList {
        &self.workspaces
    }

    pub(crate) fn view_mut(&mut self) -> &mut WorkspaceView {
        self.ensure_active_view()
    }

    pub(crate) fn resolve_row_icon(&mut self, panel: PanelId, index: usize) -> Option<i32> {
        let id = self.workspaces.active().id;
        let ExplorerApp { views, icons, .. } = self;
        views
            .get_mut(&id)?
            .panels
            .get_mut(&panel)?
            .list_mut()
            .resolve_row_icon(index, icons)
    }

    pub(crate) fn icons_mut(&mut self) -> &mut IconCache {
        &mut self.icons
    }

    pub(crate) fn favorite_entries(&self) -> Vec<crate::app::favorites::FavoriteEntry> {
        self.favorites.entries()
    }

    #[cfg(test)]
    pub(crate) fn palette_shown(&self) -> Vec<crate::app::palette::Target> {
        self.quick_open.shown_targets()
    }

    pub(crate) fn preview(&self) -> &crate::ui::preview::PreviewPane {
        &self.preview
    }

    pub(crate) fn preview_mut(&mut self) -> &mut crate::ui::preview::PreviewPane {
        &mut self.preview
    }

    pub(crate) fn quick_open(&self) -> &crate::ui::palette::QuickOpen {
        &self.quick_open
    }

    pub(crate) fn palette_query(&mut self, query: String) {
        self.quick_open.set_query(query);
    }

    pub(crate) fn palette_event(
        &mut self,
        event: crate::ui::palette::PaletteEvent,
        repaint: &crate::ui::repaint::Repaint,
    ) {
        use crate::ui::palette::PaletteEvent;
        match event {
            PaletteEvent::Move { down } => self.quick_open.move_cursor(down),
            PaletteEvent::Dismiss => self.quick_open.close(),
            PaletteEvent::Choose(row) => {
                if let Some(target) = self.quick_open.choose(row) {
                    #[cfg(test)]
                    self.palette_log.push(target.clone());
                    self.go_to_palette_target(target, repaint);
                }
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn bulk_apply_enabled(&self) -> bool {
        self.bulk_rename.apply_enabled()
    }

    pub(crate) fn bulk_rename(&self) -> &crate::ui::bulk_rename_dialog::BulkRenameDialog {
        &self.bulk_rename
    }

    pub(crate) fn bulk_rename_mut(
        &mut self,
    ) -> &mut crate::ui::bulk_rename_dialog::BulkRenameDialog {
        &mut self.bulk_rename
    }

    pub(super) fn open_bulk_rename(&mut self, target: Option<PanelId>) {
        let wake = self.repaint.clone();
        let Some(panel) = self.command_panel_mut(target) else {
            return;
        };
        let selected = panel.selected_local();
        if selected.len() < 2 {
            panel.begin_rename_selected();
            return;
        }
        let items = selected
            .into_iter()
            .map(|(path, is_dir)| crate::app::bulk_rename::Item { path, is_dir })
            .collect();
        self.bulk_rename.open(items, wake);
    }

    pub(crate) fn bulk_event(&mut self, event: crate::ui::bulk_rename_dialog::BulkEvent) {
        if let Some(pairs) = self.bulk_rename.apply(event) {
            self.start_rename_many(pairs);
        }
    }

    pub(crate) fn pending_remove_name(&self) -> Option<String> {
        let id = self.pending_remove?;
        self.workspaces
            .items()
            .iter()
            .find(|item| item.id == id)
            .map(|item| item.name.clone())
    }

    pub(crate) fn answer_remove(&mut self, confirmed: bool) {
        let Some(id) = self.pending_remove.take() else {
            return;
        };
        let index = self
            .workspaces
            .items()
            .iter()
            .position(|item| item.id == id);
        if let (true, Some(index)) = (confirmed, index) {
            self.remove_workspace(index);
        }
    }

    pub(crate) fn begin_export(&mut self, drag: list_common::FileDrag) -> bool {
        let Some(sources) = drag
            .items
            .iter()
            .map(|item| match item {
                list_common::DragItem::Local { path, .. } => Some(path.clone()),
                list_common::DragItem::Remote { .. } | list_common::DragItem::Zip { .. } => None,
            })
            .collect::<Option<Vec<PathBuf>>>()
            .filter(|sources| !sources.is_empty())
        else {
            return false;
        };
        self.pending_export = Some(sources);
        true
    }

    pub(crate) fn os_drop(&mut self, panel: PanelId, dropped: Vec<PathBuf>) {
        if self.exporting() {
            return;
        }
        let landed = self
            .views
            .get(&self.workspaces.active().id)
            .and_then(|view| view.os_drop_landing(panel));
        match landed {
            Some(OsDropTarget::Remote { site, dir }) => self.spawn_os_drop_scan(site, dir, dropped),
            Some(OsDropTarget::Local(dest)) => {
                let sources = list_common::outside_of(dropped, &dest);
                if !sources.is_empty() {
                    self.start_local_transfer(dest, sources, crate::fs::file_op::Transfer::Copy)
                }
            }
            None => {}
        }
    }

    pub(crate) fn note_pressed(&mut self, panel: PanelId) {
        self.ensure_active_view().note_pressed(panel);
    }

    pub(crate) fn drop_files(
        &mut self,
        drag: list_common::FileDrag,
        target: list_common::DropTarget,
        shift: bool,
    ) {
        let drop = list_common::DropOutcome {
            items: drag.items,
            source_site: drag.source_site,
            target,
        };
        match list_common::local_drop(&drop, shift) {
            Some(local) => self.start_local_transfer(local.dest, local.sources, local.how),
            None => self.start_transfer(drop),
        }
    }

    pub(crate) fn is_favorite(&self, path: &Path) -> bool {
        self.favorites.contains(path)
    }

    pub(crate) fn apply_favorite(&mut self, action: crate::app::favorites::FavoriteAction) {
        self.favorites.apply(action);
    }

    pub(crate) fn drive_rows(&self) -> Vec<crate::fs::drives::DriveRow> {
        self.drives.rows().to_vec()
    }

    pub(crate) fn site_name(&self, id: SiteId) -> Option<&str> {
        self.sites.get(id).map(|record| record.name.as_str())
    }

    pub fn key_owner(&self) -> menu::KeyOwner {
        self.key_owner
    }

    pub fn set_key_owner(&mut self, owner: menu::KeyOwner) {
        self.key_owner = owner;
    }

    /// 사이드바 조작 반영 (FR-16·FR-18·FR-20) — 연결 섹션 조작은 원격 화면(plan 3)이 다시 잇는다
    pub fn handle_sidebar(&mut self, action: SidebarAction, area: LayoutRect) {
        match action {
            SidebarAction::Select(index) => {
                self.workspaces.set_active(index);
            }
            SidebarAction::Add => {
                self.workspaces.add();
            }
            SidebarAction::Rename(index, name) => {
                self.workspaces.rename(index, &name);
            }
            SidebarAction::Remove(index) => {
                self.pending_remove = self.workspaces.items().get(index).map(|item| item.id);
            }
            SidebarAction::Reorder(from, to) => {
                self.workspaces.reorder(from, to);
            }
            SidebarAction::ToggleFold(index) => self.workspaces.toggle_collapsed(index),
            SidebarAction::SelectSite(site) => self.selected_site = Some(site),
            SidebarAction::ConnectSite(site) => {
                self.selected_site = Some(site);
                self.open_site_tab(site, None, area);
            }
            SidebarAction::RemoveSite(site) => {
                if self
                    .queue
                    .site_items(site)
                    .iter()
                    .any(|item| item.state.is_pending())
                {
                    self.pending_site_remove = Some(site);
                } else {
                    self.detach_site(site, area);
                }
            }
            SidebarAction::RefreshSites | SidebarAction::OpenConnectMenu => {}
            SidebarAction::OpenSiteManager => self.site_manager.open_new(),
        }
    }

    pub fn sites(&self) -> &SiteStore {
        &self.sites
    }

    pub fn remote_screen(
        &mut self,
        panel: PanelId,
    ) -> Option<crate::ui::remote_states::RemoteScreen> {
        self.ensure_active_view();
        let view = self.views.get(&self.workspaces.active().id)?;
        view.panels.get(&panel)?.remote_screen(&self.sites)
    }

    pub fn hostkey_question(&mut self) -> Option<(String, crate::remote::hostkey::HostKeyCheck)> {
        self.hostkey.question()
    }

    pub fn answer_hostkey(&mut self, accept: bool) {
        self.hostkey.answer(if accept {
            crate::remote::hostkey::HostKeyDecision::Accept
        } else {
            crate::remote::hostkey::HostKeyDecision::Reject
        });
    }

    #[cfg(test)]
    pub(crate) fn hostkey_prompt(&self, host: &str) -> crate::remote::sftp::HostKeyPrompt {
        self.hostkey.prompt(host.to_owned())
    }

    pub fn site_protocol(&self, site: SiteId) -> Option<crate::remote::types::Protocol> {
        self.sites.get(site).map(|record| record.protocol)
    }

    pub fn selected_site(&self) -> Option<SiteId> {
        self.selected_site
    }

    pub fn site_remove_prompt(&self) -> Option<(String, usize)> {
        let site = self.pending_site_remove?;
        let name = self.sites.get(site)?.name.clone();
        let running = self
            .queue
            .site_items(site)
            .iter()
            .filter(|item| item.state.is_pending())
            .count();
        Some((name, running))
    }

    pub fn answer_site_remove(&mut self, confirmed: bool, area: LayoutRect) {
        let Some(site) = self.pending_site_remove.take() else {
            return;
        };
        if confirmed {
            self.detach_site(site, area);
        }
    }

    pub fn open_site_in_tab(&mut self, site: SiteId, panel: PanelId) {
        self.open_site_tab_here(site, Some(panel));
    }

    /// 명령 실행 — 분할·패널 닫기·탭·탐색·새로 고침·사이드바 (FR-1·FR-2·FR-12).
    /// 파일 조작·대화·원격 명령은 그 화면을 다시 짓는 회차(plan 2~4)가 잇는다
    pub fn apply_command(
        &mut self,
        command: Command,
        target: Option<PanelId>,
        area: LayoutRect,
        repaint: &crate::ui::repaint::Repaint,
    ) {
        match command {
            Command::Split(to) => {
                let (dir, place) = to.to_layout();
                let view = self.ensure_active_view();
                let panel = target.unwrap_or(view.active);
                view.split_panel(panel, dir, place, area);
            }
            Command::ClosePanel => {
                let view = self.ensure_active_view();
                let panel = target.unwrap_or(view.active);
                let conns = view
                    .panels
                    .get(&panel)
                    .map(PanelState::conns)
                    .unwrap_or_default();
                view.close_panel(panel, area);
                if !view.panels.contains_key(&panel) {
                    for conn in conns {
                        if !self.conn_in_use(conn) {
                            self.release_conn(conn);
                        }
                    }
                }
            }
            Command::ToggleSidebar => self.toggle_sidebar(),
            Command::OpenAppSettings => self.settings_dialog.open(),
            Command::OpenLicenses => self.license_dialog.open(),
            Command::OpenAbout => self.about_dialog.open(),
            Command::CheckUpdate => self.check_update_by_hand(),
            Command::StartUpdate => self.start_update(),
            Command::OpenReleaseNotes => self.open_urls.push(crate::i18n::releases_url()),
            Command::QuickOpen => self.open_quick_open(),
            Command::TogglePreview => self.preview.toggle(),
            Command::CompareWith(other) => {
                let view = self.ensure_active_view();
                let me = target.unwrap_or(view.active);
                view.start_compare(me, other);
            }
            Command::CompareOff => self.ensure_active_view().stop_compare(),
            Command::SelectCompareOnly => {
                if let Some(panel) = self.command_panel_mut(target) {
                    panel.select_compare_only();
                }
            }
            Command::MoveSelection { down, extend } => {
                if let Some(panel) = self.command_panel_mut(target) {
                    panel.move_selection(down, extend);
                }
            }
            Command::Refresh => self.refresh_panel(target, repaint),
            Command::CloseTab => self.close_tab(target, area, repaint),
            Command::Rename => {
                if self.route_to_remote(command, target) {
                    return;
                }
                self.open_bulk_rename(target);
            }
            Command::Delete { permanent } => {
                if self.route_to_remote(command, target) {
                    return;
                }
                self.delete_selected(target, permanent);
            }
            Command::ClipboardCopy => self.clipboard_put(target, false),
            Command::ClipboardCut => self.clipboard_put(target, true),
            Command::ClipboardPaste => self.clipboard_paste(target),
            Command::Undo => {
                if !self
                    .command_panel_mut(target)
                    .is_some_and(|panel| panel.is_zip())
                {
                    self.undo_last(self.now);
                }
            }
            Command::NewTab
            | Command::Back
            | Command::Forward
            | Command::Up
            | Command::NewFile
            | Command::NewFolder => {
                if self.route_to_remote(command, target) {
                    return;
                }
                let Some(panel) = self.command_panel_mut(target) else {
                    return;
                };
                match command {
                    Command::NewTab => panel.new_tab(repaint),
                    Command::Back => panel.go_back(repaint),
                    Command::Forward => panel.go_forward(repaint),
                    Command::Up => panel.go_up(repaint),
                    Command::NewFile => panel.new_file(repaint),
                    Command::NewFolder => panel.new_folder(repaint),
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

impl ExplorerApp {
    /// 불러온 세션을 상태에 반영한다. 워크스페이스 **뷰는 만들지 않는다** —
    /// 활성 워크스페이스도 첫 프레임의 `ensure_active_view`에서 비로소 만들어진다(D1).
    /// 그 확보는 프레임의 **`logic`에서** 한다 — 그리기 때 만들면 폴더 열거를 거는
    /// `panel.poll`이 이미 지나간 뒤라 목록이 한 프레임 늦게 시작된다
    fn apply_session(&mut self, session: Session) {
        let states = session::restore(&session);
        let names: Vec<String> = states.iter().map(|state| state.name.clone()).collect();
        let Some(workspaces) = WorkspaceList::from_names(names, session.active_workspace) else {
            return; // 빈 목록 — 기본 워크스페이스 1개로 시작한다
        };
        self.workspaces = workspaces;
        // `from_names`는 id를 0부터 순서대로 준다 — 그 순서가 곧 저장된 순서다
        self.restored = self
            .workspaces
            .items()
            .iter()
            .map(|item| item.id)
            .zip(states)
            .collect();
        self.adopt_salvaged(crate::app::settings::Salvaged {
            sites: session.sites.clone(),
            settings: session.settings.clone(),
            favorites: session.favorites.clone(),
            recent: session.recent.clone(),
        });
        for index in 0..self.workspaces.len() {
            let Some(id) = self.workspaces.items().get(index).map(|item| item.id) else {
                continue;
            };
            let Some(state) = self.restored.get(&id) else {
                continue;
            };
            let collapsed = state.collapsed;
            let specs: Vec<Vec<TabSpec>> = state
                .panels
                .iter()
                .map(|panel| panel.tabs.clone())
                .collect();
            let lines = tab_lines(&specs, |site| self.site_name(site).map(str::to_owned));
            self.workspaces.set_tab_lines(index, lines);
            self.workspaces.set_collapsed(index, collapsed);
        }
        self.queue = session::restore_queue(&session);
        self.dock = DockState::from_session(&session.dock);
        self.sidebar_width = session.sidebar.width as f32;
        self.sidebar_collapsed = session.sidebar.collapsed;
        self.window = session.window.clone();
    }

    pub fn adopt_salvaged(&mut self, salvaged: crate::app::settings::Salvaged) {
        self.sites = salvaged.sites;
        self.favorites = FavoriteStore::with_defaults(
            crate::fs::known_folders::default_favorites(&mut self.icons),
            salvaged.favorites.iter().map(PathBuf::from),
        );
        self.recent = RecentPaths::from_saved(&salvaged.recent);
        self.settings = salvaged.settings;
    }

    /// 지금 상태를 세션으로 모은다 (종료 시 저장)
    pub(crate) fn collect_session(&self) -> Session {
        let workspaces: Vec<WorkspaceState> = self
            .workspaces
            .items()
            .iter()
            .map(|item| match self.views.get(&item.id) {
                Some(view) => view.to_state(item.name.clone(), item.collapsed),
                // 한 번도 열지 않은 워크스페이스는 불러온 상태를 그대로 다시 내보낸다.
                // 이름만 최신값으로 — 열지 않고도 이름은 바꿀 수 있다
                None => match self.restored.get(&item.id) {
                    Some(state) => WorkspaceState {
                        name: item.name.clone(),
                        collapsed: item.collapsed,
                        ..state.clone()
                    },
                    None => WorkspaceState {
                        name: item.name.clone(),
                        shape: TreeShape::Leaf,
                        panels: vec![PanelTabs {
                            tabs: vec![TabSpec::Local(start_dir())],
                            active_tab: 0,
                            ..Default::default()
                        }],
                        active_panel: 0,
                        collapsed: item.collapsed,
                    },
                },
            })
            .collect();
        // 앱 설정과 즐겨찾기는 `to_session`이 아니라 여기서 싣는다 — `to_session`은 창·
        // 워크스페이스를 옮기는 자리라 인자를 더 받으면 그 책임이 흐려지고, 호출부(이 파일과
        // `ui::session`의 시험들)도 함께 는다.
        // 즐겨찾기만 `with_favorites`를 거치는 이유는 **이 자리가 스프레드**라는 데 있다 —
        // 필드를 빠뜨려도 컴파일이 통과하므로, 덮는 규칙을 순수 함수로 떼어 시험이 그것을
        // 직접 부르게 했다 (plan D7)
        let session = session::with_favorites(
            Session {
                settings: self.settings.clone(),
                ..session::to_session(
                    self.window.clone(),
                    SidebarSession {
                        width: self.sidebar_width as i32,
                        collapsed: self.sidebar_collapsed,
                    },
                    self.workspaces.active_index(),
                    &workspaces,
                    RemoteSnapshot {
                        sites: &self.sites,
                        queue: &self.queue,
                        dock: self.dock.to_session(),
                    },
                )
            },
            self.favorites.paths(),
        );
        // 최근 경로도 같은 이유(스프레드)로 순수 함수를 거친다 (FR-75)
        session::with_recent(session, self.recent.paths())
    }

    /// 빠른 이동 팔레트를 연다 (FR-75) — 후보는 지금 한 번 모은다.
    ///
    /// 열린 탭은 이번 실행에서 연 워크스페이스(`views`)의 **로컬 탭만**이다 — 저장 상태로만 있는
    /// 워크스페이스(`restored`)는 탭이 아직 없다. `views`는 해시라 사이드바·패널·탭 차례로 세운다
    fn open_quick_open(&mut self) {
        let mut tabs = Vec::new();
        for workspace in self.workspaces.items() {
            let Some(view) = self.views.get(&workspace.id) else {
                continue;
            };
            let mut panels: Vec<(&PanelId, &PanelState)> = view.panels.iter().collect();
            panels.sort_by_key(|(id, _)| id.0);
            for (panel, state) in panels {
                for (index, tab) in state.tabs().iter().enumerate() {
                    if let Some(path) = tab.source.local_path() {
                        tabs.push(crate::app::palette::TabInfo {
                            workspace: workspace.id,
                            workspace_name: workspace.name.clone(),
                            panel: *panel,
                            index,
                            path: path.to_path_buf(),
                        });
                    }
                }
            }
        }
        let favorites: Vec<(PathBuf, Option<String>)> = self
            .favorites
            .entries()
            .into_iter()
            .map(|entry| (entry.path, entry.label))
            .collect();
        let workspaces: Vec<(WorkspaceId, String)> = self
            .workspaces
            .items()
            .iter()
            .map(|workspace| (workspace.id, workspace.name.clone()))
            .collect();
        self.quick_open.open(crate::app::palette::collect(
            self.recent.paths(),
            &favorites,
            &tabs,
            &workspaces,
        ));
    }

    /// 팔레트에서 고른 곳으로 간다 (FR-75).
    ///
    /// **이 갈래 배선은 리뷰가 지키는 자리다** — `ExplorerApp`은 시험에서 만들 수 없다. 갈래 안의
    /// 판정(없는 패널·로컬/원격)은 `WorkspaceView::focus_tab`·`open_path`로 내려 시험이 덮는다
    fn go_to_palette_target(
        &mut self,
        target: crate::app::palette::Target,
        repaint: &crate::ui::repaint::Repaint,
    ) {
        use crate::app::palette::Target;
        match target {
            Target::Path(path) => self.ensure_active_view().open_path(path, repaint),
            Target::Tab {
                workspace,
                panel,
                index,
            } => {
                let Some(position) = self.workspace_index(workspace) else {
                    return;
                };
                self.workspaces.set_active(position);
                self.ensure_active_view().focus_tab(panel, index, repaint);
            }
            Target::Workspace(workspace) => {
                if let Some(position) = self.workspace_index(workspace) {
                    self.workspaces.set_active(position);
                }
            }
        }
    }

    /// 그 워크스페이스의 사이드바 자리
    fn workspace_index(&self, id: WorkspaceId) -> Option<usize> {
        self.workspaces
            .items()
            .iter()
            .position(|item| item.id == id)
    }

    /// 셸 메뉴를 쓸 수 있는가 — COM STA와 창 핸들이 모두 있어야 한다
    pub(crate) fn shell_available(&self) -> bool {
        self.com.is_available() && self.shell.is_some()
    }

    /// 활성 워크스페이스의 탐색 상태를 확보한다 — 처음 열리는 워크스페이스면 여기서 만들어진다(D1).
    /// 세션에서 불러온 것이면 저장된 분할·탭으로 되살린다
    fn ensure_active_view(&mut self) -> &mut WorkspaceView {
        let id = self.workspaces.active().id;
        // 뷰가 이미 있으면 저장 상태를 꺼내지 않는다 — 꺼내 놓고 쓰지 않으면 그대로 버려진다
        let restored = if self.views.contains_key(&id) {
            None
        } else {
            self.restored.remove(&id)
        };
        self.views.entry(id).or_insert_with(|| match restored {
            Some(state) => WorkspaceView::from_state(&state),
            None => WorkspaceView::new(start_dir()),
        })
    }

    /// 지금 워크스페이스의 받기 목적지 (FR-54) — 판정은 `WorkspaceView`가 한다
    fn download_dir(&self) -> Option<PathBuf> {
        self.views.get(&self.workspaces.active().id)?.download_dir()
    }

    /// 지금 워크스페이스의 올리기 목적지 (FR-54)
    fn upload_dir(&self) -> Option<(SiteId, RemotePath)> {
        self.views.get(&self.workspaces.active().id)?.upload_dir()
    }

    /// 지금 워크스페이스의 업로드 하위 메뉴 대상들 (FR-8·FR-39).
    ///
    /// 사이트 이름이 `ExplorerApp`에 있어(`self.sites`) 여기서 뷰에 넘긴다
    pub(super) fn upload_menu_targets(&self) -> Vec<UploadTarget> {
        self.views
            .get(&self.workspaces.active().id)
            .map(|view| view.upload_menu_targets(&self.sites))
            .unwrap_or_default()
    }

    /// 지금 워크스페이스에서 올릴 것 (FR-54)
    fn upload_source(&self) -> Vec<(PathBuf, bool)> {
        self.views
            .get(&self.workspaces.active().id)
            .map(WorkspaceView::upload_source)
            .unwrap_or_default()
    }

    /// 도크 탭 스트립의 조작 (인벤토리 #33·#34)
    fn apply_dock_action(&mut self, action: DockAction) {
        match action {
            DockAction::TogglePause => {
                if self.queue.is_paused() {
                    self.runner.resume(&mut self.queue);
                } else {
                    self.runner.pause(&mut self.queue, &self.manager);
                }
            }
            DockAction::ClearDone => self.queue.clear_done(),
            DockAction::CopyLog => self.copy_log(),
        }
    }

    /// `⧉` — 지금 보고 있는 연결의 로그를 클립보드로 (Acceptance ③).
    ///
    /// **복사본에도 비밀번호는 없다** — 가리기는 로그가 버퍼에 들어가기 전에 이미 끝났다
    /// (D14·T5). 여기서 다시 가리지 않는 것은 두 벌이 되면 한쪽만 고쳐질 수 있어서다
    fn copy_log(&mut self) {
        let Some(text) = self
            .log_connection()
            .and_then(|conn| self.manager.get(conn))
            .map(|connection| connection.log().to_text())
        else {
            return;
        };
        if text.is_empty() {
            return;
        }
        self.pending_clipboard = Some(text);
    }

    /// 큐 행에서 고른 조작 (T19 우클릭 메뉴).
    ///
    /// **대상은 고른 것 전부다** — 화면이 `effective_selection`으로 골라 실어 보낸다
    /// (선택 밖의 행을 우클릭했으면 그 행 하나다).
    ///
    /// `…All`의 대상은 **지금 보고 있는 목록**이다 — 화면이 그린 범위가 아니라 거른 목록
    /// 전량이며, 그 계산을 여기서 하는 이유는 `ui::queue_panel`이 큐를 고치지 않기 때문이다
    fn apply_queue_action(&mut self, action: QueueAction) {
        match action {
            // 실패·취소를 대기로 되돌리면 다음 `start_ready`가 다시 건다.
            // **`전체 다시 시도`와 같은 길을 쓴다** — 종전에는 여기서 상태만 바꿔
            // 자동 재시도 횟수가 0으로 돌아가지 않았다(README가 돌아간다고 적은 것과 어긋났다)
            QueueAction::Retry(ids) => self.queue.retry(&ids),
            QueueAction::RetryAll => {
                let ids = self.visible_transfer_ids();
                self.queue.retry(&ids);
            }
            // **`전송 취소`와 `삭제`는 이제 하는 일이 다르다** — 취소는 `취소됨`으로 남기고
            // 삭제는 목록에서 지운다. 둘 다 워커를 먼저 멈춰야 `.part`가 정리된다.
            // **대상이 아닌 상태가 섞여 있어도 안전하다** — 큐가 그 번호를 그 자리에서 무시한다
            QueueAction::Cancel(ids) => {
                for id in &ids {
                    self.runner.cancel(&self.manager, *id);
                    self.queue.cancel(*id);
                }
            }
            QueueAction::Remove(ids) => {
                for id in &ids {
                    self.runner.cancel(&self.manager, *id);
                }
                self.queue.remove(&ids);
            }
            QueueAction::RemoveAll => {
                let ids = self.visible_transfer_ids();
                // 진행 중인 것은 워커를 먼저 멈춰야 `.part`가 정리된다.
                // 배정되지 않은 번호에 불러도 `cancel`이 그 자리에서 돌아온다
                for id in &ids {
                    self.runner.cancel(&self.manager, *id);
                }
                self.queue.remove(&ids);
            }
        }
    }

    /// 지금 도크에 보이는 목록의 전송 번호들 — `전체 …` 조작의 대상이다 (plan D4).
    ///
    /// 화면과 **같은 함수**로 거른다 — 다른 식으로 다시 세면 눈에 보이는 것과 지워지는 것이
    /// 어긋난다
    fn visible_transfer_ids(&self) -> Vec<crate::remote::connection::TransferId> {
        queue_panel::visible_items(&self.queue, self.dock.filter, self.dock.site)
            .into_iter()
            .map(|item| item.id)
            .collect()
    }

    /// `종료` 토글에 맞춰 트레이 아이콘을 올리거나 내린다 (FR-50).
    ///
    /// 매 프레임 확인하는 이유: 토글이 바뀌는 자리가 설정 대화 한 곳이지만, 그 값과
    /// 실제 아이콘 유무가 어긋나면 화면에서 그것을 알 길이 없다
    fn sync_tray(&mut self, now: f64) {
        let want = self.settings.tray_on_close;
        if want == self.tray.is_some() {
            return;
        }
        if !want {
            // `Drop`이 아이콘을 거둔다
            self.tray = None;
            return;
        }
        // 창 핸들이 없으면(다른 백엔드·headless) 아이콘을 올릴 수 없다 —
        // 조용히 넘기면 토글은 켜져 있는데 아이콘이 영영 뜨지 않는다
        self.tray = self
            .shell
            .as_ref()
            .and_then(|shell| Tray::add(shell.hwnd()));
        if self.tray.is_none() {
            // 아이콘을 못 올렸으면 토글을 되돌린다 — 켜져 있다고 보이는데 아이콘이
            // 없으면 닫기를 눌렀을 때 앱을 되살릴 방법이 사라진다
            self.settings.tray_on_close = false;
            self.notify(crate::i18n::app_tray_failed().to_owned(), now);
        }
    }

    /// 드라이브 줄 워커의 결과를 거둔다 (T4 · FR-67).
    ///
    /// **세 번 온다** — 목록이 먼저, 네트워크 드라이브가 있으면 그 접근 판정이 뒤이어,
    /// 즐겨찾기 실재가 **언제나 마지막**이다. 마지막 소식을 받으면 통로를 놓는다.
    ///
    /// **한 번뿐인 조회가 아니다** — `pump_rescan`이 기본 틱마다 워커를 다시 띄운다(FR-67).
    /// 그 사이의 상태 갱신은 사용자가 그 드라이브를 열어 볼 때 `DriveList::observe`가 한다.
    ///
    /// **통로가 둘이다** — 위의 것과 별개로 `drive_watch`가 드라이브의 꽂힘·빠짐을 알려 온다
    /// (2026-09-09). 그쪽은 목록만 보내고 끝나지 않으므로 반영도 갈래도 다르다
    fn poll_drives(&mut self) {
        // 꽂히고 빠지는 것을 지켜보는 워커가 보낸 목록 — **`refresh`로 반영한다**.
        // `replace`를 쓰면 그 순간 끊긴 네트워크 드라이브의 X 배지가 사라졌다가
        // 다음 주기 확인(30초)에야 돌아온다(`DriveList::refresh` doc)
        while let Ok(rows) = self.drive_watch.try_recv() {
            self.drives.refresh(rows);
        }
        for view in self.views.values_mut() {
            for panel in view.panels.values_mut() {
                if let Some((path, reachable)) = panel.take_observed_drive() {
                    self.drives.observe(&path, reachable);
                }
            }
        }
        let Some(rx) = &self.drive_scan else {
            return;
        };
        let mut done = false;
        loop {
            match rx.try_recv() {
                Ok(crate::fs::drives::DriveScan::Listed(rows)) => self.drives.replace(rows),
                Ok(crate::fs::drives::DriveScan::Reachability(judged)) => {
                    self.drives.apply_reachable(&judged);
                }
                Ok(crate::fs::drives::DriveScan::Missing(missing)) => {
                    // 즐겨찾기 실재가 **마지막 소식**이다 (FR-67) — 네트워크 드라이브가
                    // 하나도 없어 판정이 오지 않는 PC에서도 이것은 온다
                    self.favorites.set_missing(&missing);
                    done = true;
                }
                // 워커가 보낼 것을 다 보내고 끝났다(네트워크 드라이브가 없으면 판정도 없다)
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    done = true;
                    break;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
            }
        }
        if done {
            self.drive_scan = None;
        }
    }

    /// 워크스페이스와 그 탐색 상태(패널·탭·열거 스레드)를 함께 버린다
    fn remove_workspace(&mut self, index: usize) {
        let removed_id = self.workspaces.items().get(index).map(|item| item.id);
        if self.workspaces.remove(index).is_ok()
            && let Some(id) = removed_id
        {
            self.views.remove(&id);
            // 한 번도 열지 않은 워크스페이스였다면 불러온 상태가 여기 남아 있다
            self.restored.remove(&id);
        }
    }

    fn sync_tab_lines(&mut self) {
        let index = self.workspaces.active_index();
        let id = self.workspaces.active().id;
        let Some(specs) = self.views.get(&id).map(WorkspaceView::panel_tab_specs) else {
            return;
        };
        let lines = tab_lines(&specs, |site| self.site_name(site).map(str::to_owned));
        self.workspaces.set_tab_lines(index, lines);
    }

    /// 사이드바 경로 줄을 눌렀다 — 그 워크스페이스로 가서 그 탭을 활성으로 한다
    pub fn focus_workspace_tab(
        &mut self,
        workspace: usize,
        panel: usize,
        tab: usize,
        repaint: &crate::ui::repaint::Repaint,
    ) {
        self.workspaces.set_active(workspace);
        let view = self.ensure_active_view();
        if let Some(id) = view.panel_at(panel) {
            view.focus_tab(id, tab, repaint);
        }
    }

    /// 명령이 향하는 패널 — 대상이 지정되면 그 패널, 아니면 활성 패널
    fn command_panel_mut(&mut self, target: Option<PanelId>) -> Option<&mut PanelState> {
        let view = self.ensure_active_view();
        let id = target.unwrap_or(view.active);
        view.panels.get_mut(&id)
    }

    /// 보고 있는 위치를 다시 읽는다 — 원격 탭은 서버에 다시 묻고, 로컬 탭은 폴더를 다시 연다.
    ///
    /// `apply_command`의 다른 명령들과 갈라 둔 이유: 원격 요청은 연결(`manager`)이 필요한데
    /// `command_panel_mut`이 `self`를 통째로 빌려 그 안에서는 연결에 닿을 수 없다
    fn refresh_panel(&mut self, target: Option<PanelId>, repaint: &crate::ui::repaint::Repaint) {
        self.ensure_active_view();
        let id = self.workspaces.active().id;
        let ExplorerApp { views, manager, .. } = self;
        let Some(view) = views.get_mut(&id) else {
            return;
        };
        let panel_id = target.unwrap_or(view.active);
        let Some(panel) = view.panels.get_mut(&panel_id) else {
            return;
        };
        if panel.is_remote() {
            panel.request_remote_list(id, panel_id, manager);
        } else {
            panel.refresh(repaint);
        }
    }

    /// 활성 탭을 닫는다 — 그 탭이 패널의 마지막 원격 탭이었으면 연결도 함께 접는다 (FR-32)
    fn close_tab(
        &mut self,
        target: Option<PanelId>,
        area: LayoutRect,
        repaint: &crate::ui::repaint::Repaint,
    ) {
        let Some(panel) = self.command_panel_mut(target) else {
            return;
        };
        let closed = panel.close_tab(repaint);
        let close_panel = panel.take_close_request();
        if let Some(conn) = closed {
            self.release_conn(conn);
        }
        if close_panel {
            self.apply_command(Command::ClosePanel, target, area, repaint);
        }
    }

    /// OS에서 끌어온 경로들의 폴더 여부를 워커에서 재 전송으로 잇는다 (FR-61).
    ///
    /// 결과를 채널로 받아 다음 프레임에 `start_transfer`로 보낸다 — 펼치기(`expand_rx`)와
    /// 같은 방식이며, 그래야 수천 개를 끌어다 놓아도 프레임이 멈추지 않는다
    fn spawn_os_drop_scan(
        &mut self,
        site: crate::remote::types::SiteId,
        dir: crate::remote::types::RemotePath,
        paths: Vec<std::path::PathBuf>,
    ) {
        let tx = self.os_drop_tx.clone();
        let wake = self.repaint.clone();
        std::thread::spawn(move || {
            let items = paths
                .into_iter()
                .map(|path| {
                    let is_dir = path.is_dir();
                    list_common::DragItem::Local { path, is_dir }
                })
                .collect();
            if tx.send((site, dir, items)).is_ok() {
                wake();
            }
        });
    }

    /// 폴더 여부를 다 잰 OS 드롭을 전송으로 보낸다 (FR-61)
    fn pump_os_drop_scan(&mut self) {
        while let Ok((site, dir, items)) = self.os_drop_rx.try_recv() {
            // 재는 사이에 지운 사이트면 버린다 (FR-29 — 위 `expand_rx`와 같은 이유)
            if self.detached_sites.contains(&site) {
                continue;
            }
            self.start_transfer(list_common::DropOutcome {
                items,
                source_site: None,
                target: list_common::DropTarget::Remote { site, dir },
            });
        }
    }

    /// 끌어다 놓은 경로들을 셸 복사·이동에 건다 — **드롭이 셸 작업을 거는 유일한 자리다**.
    ///
    /// 앱 안의 드래그(FR-60)는 `list_common::local_drop`이 고른 것을, OS 드롭(FR-61)은 받은
    /// 목록을 넘긴다. **FR-55의 같은 이름 확인을 거치지 않는다** — `IFileOperation`이 자기 충돌
    /// 대화를 띄우므로 앞에 하나 더 두면 같은 것을 두 번 묻게 된다
    fn start_local_transfer(
        &mut self,
        dest: std::path::PathBuf,
        sources: Vec<std::path::PathBuf>,
        how: crate::fs::file_op::Transfer,
    ) {
        let owner = self.owner_hwnd();
        let start = match how {
            crate::fs::file_op::Transfer::Copy => crate::fs::file_op::copy_into,
            crate::fs::file_op::Transfer::Move => crate::fs::file_op::move_into,
        };
        start(
            dest,
            sources,
            owner,
            self.copy_tx.clone(),
            self.repaint.clone(),
        );
    }

    /// 끝난 셸 복사·이동의 결과를 알린다 (FR-60).
    ///
    /// **성공은 알리지 않는다** — 셸이 자기 진행률 대화로 이미 알렸고 대상 목록에 파일이
    /// 나타나는 것이 곧 확인이라, 여기서 또 띄우면 조작 하나에 알림이 둘이 된다
    fn pump_local_copy(&mut self, now: f64) {
        use crate::fs::file_op::Transfer;
        while let Ok(outcome) = self.copy_rx.try_recv() {
            // 된 것은 되돌리기 기록에 담는다 (FR-74) — 붙여넣기·OS 드롭도 이 길이다
            let done = match outcome.how {
                Transfer::Copy => crate::fs::undo::Done::Copied,
                Transfer::Move => crate::fs::undo::Done::Moved,
            };
            self.record_undo(done, &outcome.applied);
            let text = match (&outcome.error, outcome.cancelled, outcome.how) {
                (Some(detail), _, Transfer::Copy) => {
                    crate::i18n::dynamic::local_copy_failed(detail)
                }
                (Some(detail), _, Transfer::Move) => {
                    crate::i18n::dynamic::local_move_failed(detail)
                }
                (None, true, Transfer::Copy) => {
                    crate::i18n::dynamic::local_copy_cancelled(outcome.requested)
                }
                (None, true, Transfer::Move) => {
                    crate::i18n::dynamic::local_move_cancelled(outcome.requested)
                }
                (None, false, _) => continue,
            };
            self.notify(text, now);
        }
    }

    /// zip 항목을 그 로컬 폴더에 푼다 (FR-78) — 워커가 풀고 결과는 채널로 온다.
    ///
    /// 같은 이름 확인(FR-55)은 이미 지났다 — 덮어쓰기를 골랐으면 그대로 덮고(임시 이름에 다 쓴 뒤
    /// 바꿔 놓는다), 건너뛰기를 골랐으면 겹친 것은 이미 빠졌다. 되돌리기(Ctrl+Z)에 담지 않는다 —
    /// 셸 작업이 아니다
    pub(super) fn start_zip_extract(&mut self, picks: list_common::ZipPicks) {
        let tx = self.zip_extract_tx.clone();
        let wake = self.repaint.clone();
        std::thread::spawn(move || {
            let outcome =
                crate::fs::zip_archive::extract(&picks.archive, &picks.paths, &picks.dest);
            if tx.send(outcome).is_ok() {
                wake();
            }
        });
    }

    /// 끝난 zip 풀기에 못 푼 것이 있으면 알린다 (FR-78) — 다 풀렸으면 놓인 폴더에 항목이
    /// 나타나는 것(변경 감시)이 곧 확인이라 따로 알리지 않는다
    fn pump_zip_extract(&mut self, now: f64) {
        while let Ok(outcome) = self.zip_extract_rx.try_recv() {
            let Some((path, reason)) = outcome.failed.first() else {
                continue;
            };
            let text = crate::i18n::dynamic::zip_extract_failed(
                outcome.failed.len(),
                &format!("{path}: {reason}"),
            );
            self.notify(text, now);
        }
    }

    /// 고른 것을 지운다 (FR-12·FR-64) — 확인 대화는 셸이 띄운다.
    ///
    /// 고른 것이 없으면 아무 일도 하지 않는다 — `Delete`를 헛눌렀을 때 대화만 뜨는 것보다
    /// 조용한 편이 낫다. 원격 탭은 여기 오지 않는다(`selected_local`이 빈 목록을 준다)
    fn delete_selected(&mut self, target: Option<PanelId>, permanent: bool) {
        let owner = self.owner_hwnd();
        let Some(panel) = self.command_panel_mut(target) else {
            return;
        };
        let paths: Vec<std::path::PathBuf> = panel
            .selected_local()
            .into_iter()
            .map(|(path, _)| path)
            .collect();
        #[cfg(test)]
        if let Some(log) = self.delete_log.as_mut() {
            log.push((paths, permanent));
            return;
        }
        crate::fs::file_op::delete_items(
            paths,
            permanent,
            owner,
            self.file_op_tx.clone(),
            self.repaint.clone(),
        );
    }

    /// 고른 것을 클립보드에 담는다 (FR-12·FR-64) — `cut`이면 잘라내기다.
    ///
    /// 담긴 뒤에만 화면의 잘라내기 표시를 손댄다 — 담기지 못했으면 클립보드에는 종전 것이
    /// 그대로 남아 있어, 표시를 바꾸면 화면과 클립보드가 어긋난다
    fn clipboard_put(&mut self, target: Option<PanelId>, cut: bool) {
        let Some(panel) = self.command_panel_mut(target) else {
            return;
        };
        let paths: Vec<std::path::PathBuf> = panel
            .selected_local()
            .into_iter()
            .map(|(path, _)| path)
            .collect();
        if paths.is_empty() || !crate::fs::clipboard::put(&paths, cut) {
            return;
        }
        if cut {
            self.set_cut_marks(&paths);
        } else {
            self.clear_cut_marks();
        }
    }

    /// 클립보드에 담긴 것을 지금 폴더에 붙여넣는다 (FR-12·FR-64).
    ///
    /// 하는 일은 둘이다. **먼저 읽은 값으로 화면의 잘라내기 표시를 맞추고**(FR-64 —
    /// 다른 앱이 그 사이 클립보드를 가져갔을 수 있다), 그다음 로컬 대상이면 옮기거나 복사한다.
    ///
    /// 복사로 담겼으면 복사하고 **잘라내기로 담겼으면 옮긴다** — 어느 쪽인지는 클립보드가
    /// 함께 든 `Preferred DropEffect`가 말한다(탐색기가 담은 것도 같은 형식이라 그대로 읽힌다).
    ///
    /// 옮기기가 걸렸으면 잘라내기 표시를 푼다 — 셸이 실제로 옮기기를 마치기 전이지만,
    /// 그 결과를 기다려 푸는 것은 워커가 돌아올 때까지 화면이 거짓을 보이게 한다
    fn clipboard_paste(&mut self, target: Option<PanelId>) {
        let files = crate::fs::clipboard::take();
        // **읽은 값으로 화면의 잘라내기 표시부터 맞춘다** (FR-64 세 번째 해제 조건).
        // 우리가 잘라낸 뒤 다른 앱이 클립보드를 가져갔으면 흐린 줄은 이미 클립보드에 없는
        // 것을 가리킨다 — 여기서 풀지 않으면 영영 흐린 채 남는다. **붙여넣기에 성공했을
        // 때가 아니라 눌렀을 때** 맞추는 것이 요점이라, 아래 되돌아가는 갈래보다 앞에 둔다
        let marks = crate::fs::clipboard::cut_marks_for(files.as_ref());
        if marks.is_empty() {
            self.clear_cut_marks();
        } else {
            self.set_cut_marks(marks);
        }
        let Some(files) = files else {
            return;
        };
        let owner = self.owner_hwnd();
        let Some(panel) = self.command_panel_mut(target) else {
            return;
        };
        // 원격·zip 탭에는 붙여넣을 로컬 폴더가 없다 (전송은 큐가 담당한다 · zip 은 읽기 전용 — FR-78)
        let Some(dest) = panel.local_dir().map(Path::to_path_buf) else {
            return;
        };
        let started = if files.cut {
            crate::fs::file_op::move_into(
                dest,
                files.paths,
                owner,
                self.copy_tx.clone(),
                self.repaint.clone(),
            )
        } else {
            crate::fs::file_op::copy_into(
                dest,
                files.paths,
                owner,
                self.copy_tx.clone(),
                self.repaint.clone(),
            )
        };
        if started && files.cut {
            self.clear_cut_marks();
        }
    }

    /// 셸 대화·메뉴 실행의 **주인 창** — 창이 아직 없으면 주인 없이 띄운다.
    ///
    /// 창을 얻지 못했을 때 셸 대화가 앱 위에 서지 않을 뿐, 하려던 일은 그대로 된다.
    /// 부르는 자리가 다섯이라 한 곳에 모았다(복사·이동·삭제·이름 바꾸기·메뉴 실행)
    pub(super) fn owner_hwnd(&self) -> windows::Win32::Foundation::HWND {
        self.shell
            .as_ref()
            .map(|shell| shell.hwnd())
            .unwrap_or_default()
    }

    /// 잘라내기 표시를 이 워크스페이스의 **모든 패널**에 건다 (FR-64).
    ///
    /// 표시를 연 패널에만 두지 않는 이유: 한쪽에서 잘라내 다른 쪽에 붙여넣는 것이 보통이라,
    /// 같은 폴더를 보고 있는 옆 패널에서 그 항목만 멀쩡해 보이면 어느 쪽이 맞는지 알 수 없다
    fn set_cut_marks(&mut self, paths: &[std::path::PathBuf]) {
        let view = self.ensure_active_view();
        for panel in view.panels.values_mut() {
            panel.set_cut_marks(paths);
        }
    }

    /// 잘라내기 표시를 모두 푼다 — 다른 것이 클립보드에 담겼을 때 (FR-64)
    fn clear_cut_marks(&mut self) {
        let view = self.ensure_active_view();
        for panel in view.panels.values_mut() {
            panel.clear_cut_marks();
        }
    }

    /// 목록에서 확정한 이름을 셸에 건다 (FR-64).
    ///
    /// 결과는 메뉴의 삭제·복사와 **같은 채널**로 온다 — 실패하면 `pump_file_op`가 알린다.
    /// 성공했을 때 목록을 다시 읽지 않는 이유: 폴더 감시(FR-10)가 그 변화를 통지하며,
    /// 이는 메뉴에서 지웠을 때와 같은 처리다
    fn start_rename(&mut self, request: crate::ui::panel::RenameRequest) {
        let owner = self.owner_hwnd();
        crate::fs::file_op::rename_item(
            request.path,
            request.new_name,
            owner,
            self.file_op_tx.clone(),
            self.repaint.clone(),
        );
    }

    pub fn commit_row_rename(&mut self, panel: PanelId, new_name: String) {
        let Some(state) = self.view_mut().panel_mut(panel) else {
            return;
        };
        let action = state.list_mut().commit_rename(new_name);
        if let Some(request) = state.take_rename(&action) {
            self.start_rename(request);
        }
    }

    pub fn cancel_row_rename(&mut self, panel: PanelId) {
        if let Some(state) = self.view_mut().panel_mut(panel) {
            state.list_mut().cancel_rename();
        }
    }

    /// 고른 것들의 이름을 셸에 한 번에 건다 (FR-73) — 결과는 이름 바꾸기와 같은 채널로 온다
    fn start_rename_many(&mut self, pairs: Vec<(std::path::PathBuf, String)>) {
        let owner = self.owner_hwnd();
        crate::fs::file_op::rename_many(
            pairs,
            owner,
            self.file_op_tx.clone(),
            self.repaint.clone(),
        );
    }

    /// 끝난 이름 바꾸기·삭제의 결과를 알린다 (FR-64).
    ///
    /// **성공도 취소도 알리지 않는다** — 셸이 자기 대화로 이미 알렸고, 목록에서 사라지거나
    /// 이름이 바뀌는 것(또는 그대로 남는 것)이 곧 확인이라 여기서 또 띄우면 조작 하나에
    /// 알림이 둘이 된다. 복사(`pump_local_copy`)가 취소를 알리는 것은 **여러 개를 끌어다
    /// 놓은 뒤라 몇 개가 갔는지 목록만 보고는 알기 어렵기** 때문이며, 여기는 대상이 눈앞에
    /// 그대로 있어 그 어려움이 없다
    ///
    /// 이름이 바뀐 것은 되돌리기 기록에 담는다 (FR-74) — 삭제는 `applied`가 비어 담기지 않는다
    fn pump_file_op(&mut self, now: f64) {
        while let Ok(outcome) = self.file_op_rx.try_recv() {
            self.record_undo(crate::fs::undo::Done::Renamed, &outcome.applied);
            let Some(detail) = outcome.error else {
                continue;
            };
            self.notify(detail, now);
        }
    }

    /// 셸 작업 결과를 되돌리기 기록에 담고, 손댄 자리를 품은 폴더 크기를 잊게 한다 (FR-74·FR-71)
    fn record_undo(
        &mut self,
        done: crate::fs::undo::Done,
        applied: &[crate::fs::file_op::Applied],
    ) {
        let affected: Vec<std::path::PathBuf> = applied
            .iter()
            .flat_map(|one| [one.from.clone(), one.to.clone()])
            .collect();
        self.forget_sizes(&affected);
        if let Some(entry) = crate::fs::undo::entry_for(done, applied) {
            self.undo_log.push(entry);
        }
    }

    /// 모든 워크스페이스의 패널이 그 자리를 품은 폴더 크기를 잊는다 (plan D14)
    fn forget_sizes(&mut self, affected: &[std::path::PathBuf]) {
        if affected.is_empty() {
            return;
        }
        for view in self.views.values_mut() {
            for panel in view.panels.values_mut() {
                panel.forget_sizes(affected);
            }
        }
    }

    /// 마지막 기록을 되돌린다 (FR-74) — 돌고 있는 되돌리기가 있으면 무시한다(plan D5)
    fn undo_last(&mut self, now: f64) {
        if self.undo_running {
            return;
        }
        let Some(entry) = self.undo_log.pop() else {
            self.notify(crate::i18n::undo_nothing().to_owned(), now);
            return;
        };
        let owner = self.owner_hwnd();
        self.undo_running =
            crate::fs::file_op::undo(entry, owner, self.undo_tx.clone(), self.repaint.clone());
    }

    /// 끝난 되돌리기를 알린다 (FR-74) — 건너뛴 것이 있으면 그 수를 함께 적는다 (사용자 답 Q6)
    fn pump_undo(&mut self, now: f64) {
        while let Ok(outcome) = self.undo_rx.try_recv() {
            self.undo_running = false;
            self.forget_sizes(&outcome.affected);
            let text = match &outcome.error {
                Some(detail) => crate::i18n::dynamic::undo_failed(detail),
                None => crate::i18n::dynamic::undo_done(outcome.done, outcome.skipped),
            };
            self.notify(text, now);
        }
    }

    /// 지금 상태를 곧바로 세션 파일에 적는다 (FR-44).
    ///
    /// **사이트 목록이 바뀌면 그 자리에서 적는다** — 종료 때만 적으면 그 사이에 앱이
    /// 비정상 종료됐을 때(패닉·강제 종료·전원 차단) 등록한 사이트가 통째로 사라진다.
    /// 파일이 작고 사이트 등록은 드문 일이라 그때마다 적어도 부담이 없다
    fn persist_session(&mut self) {
        let session = self.collect_session();
        self.saver.save(&session);
        // 방금 적은 것을 기준으로 삼는다 — 알리지 않으면 자동 저장이 같은 내용을 한 번 더 적는다
        self.autosave.mark(session);
    }

    /// 바뀐 것이 있으면 곧 세션 파일에 적는다 (`app::autosave`).
    ///
    /// **탭·분할·창 크기·즐겨찾기처럼 저장을 부르지 않던 것까지 여기서 담긴다** —
    /// 상태를 바꾸는 자리마다 저장을 심는 대신 바뀐 결과를 지켜본다 (2026-08-21 사용자 요청)
    /// 보이는 원격 탭의 목록을 주기적으로 다시 조회한다 (FR-67).
    ///
    /// **틱은 두 층이다** — 깨어나는 간격은 `min(기본 틱, 설정 주기)`이고 설정을 꺼도 계속
    /// 건다. 끄면 아래 원격 분기만 건너뛰고, 그 틱 위에서 도는 로컬 재확인(드라이브·즐겨찾기)은
    /// 서버 부담과 무관해 함께 멎으면 안 되기 때문이다. 깨어나 아무것도 하지 않고 다시 자는
    /// 비용이라 유휴 부담이 사실상 없다
    fn pump_auto_refresh(&mut self, repaint: &crate::ui::repaint::Repaint, now: f64) {
        let period = f64::from(remote_refresh_secs(self.settings.remote_refresh_secs));
        let tick = if self.settings.remote_auto_refresh {
            period.min(f64::from(BASE_TICK_SECS))
        } else {
            f64::from(BASE_TICK_SECS)
        };
        repaint.request_after(std::time::Duration::from_secs_f64(tick));

        // 닫힌 패널의 자리를 지운다 — `PanelId`는 다시 쓰이지 않아 두면 계속 쌓인다.
        // 패널이 몇 개뿐이라 훑는 비용이 무시할 만하고, 닫는 자리마다 지우게 하면
        // 패널을 닫는 길이 늘 때마다 여기를 함께 고쳐야 한다
        let ExplorerApp {
            auto_refresh_at,
            views,
            ..
        } = self;
        auto_refresh_at.retain(|id, _| views.values().any(|view| view.panels.contains_key(id)));

        // 전송이 도는 중이면 서버를 더 붙잡지 않는다 — 판정은 아래 순수 함수가 한다
        let transferring = self
            .queue
            .items()
            .iter()
            .any(|item| item.state.is_pending());
        let enabled = self.settings.remote_auto_refresh;
        let workspace = self.workspaces.active().id;
        // **보이는 워크스페이스의 패널만** 본다 (D6) — 감춰진 워크스페이스의 원격 탭까지
        // 서버에 물으면 화면에 없는 것 때문에 부담이 는다
        let Some(view) = self.views.get(&workspace) else {
            return;
        };
        let due: Vec<PanelId> = view
            .panels
            .iter()
            .filter(|(id, panel)| {
                should_auto_refresh(AutoRefresh {
                    enabled,
                    remote: panel.is_remote(),
                    connected: panel.is_remote_connected(),
                    transferring,
                    period,
                    now,
                    last_refresh: self.auto_refresh_at.get(*id).copied().unwrap_or(0.0),
                    last_input: panel.last_input_at(),
                })
            })
            .map(|(id, _)| *id)
            .collect();
        for id in due {
            let ExplorerApp { views, manager, .. } = self;
            let sent = views
                .get_mut(&workspace)
                .and_then(|view| view.panels.get_mut(&id))
                .and_then(|panel| panel.request_remote_list_quiet(workspace, id, manager))
                .is_some();
            // **보내지 못했으면 시각을 갱신하지 않는다** — 연결이 끊긴 탭은 다음 주기에 다시
            // 본다(자동 재연결은 하지 않는다 — 그것은 별개 기능이다)
            if sent {
                self.auto_refresh_at.insert(id, now);
            }
        }
    }

    /// 끊긴 네트워크 드라이브와 즐겨찾기 경로를 주기적으로 다시 확인한다 (FR-67).
    ///
    /// **기본 틱 위에서 돌고 설정과 무관하다** — 서버에 묻지 않는 로컬 일이라, 원격 자동
    /// 갱신을 꺼도 함께 멎으면 안 된다. 틱 자체는 `pump_auto_refresh`가 건다
    fn pump_rescan(&mut self, now: f64) {
        if !should_rescan(Rescan {
            running: self.drive_scan.is_some(),
            period: f64::from(BASE_TICK_SECS),
            now,
            last: self.last_rescan_at,
        }) {
            return;
        }
        self.last_rescan_at = now;
        self.drive_scan = Some(crate::fs::drives::spawn_scan(
            self.repaint.clone(),
            self.favorites.watched_paths(),
        ));
    }

    fn pump_autosave(&mut self, repaint: &crate::ui::repaint::Repaint, now: f64) {
        if self.autosave.due(now) {
            let snapshot = self.collect_session();
            if let Some(session) = self.autosave.observe(now, snapshot) {
                self.saver.save(session);
            }
        }
        // 그리지 않아, 그러지 않으면 마지막 변화가 다음 조작 때까지 파일에 닿지 못한다
        if self.autosave.pending() {
            repaint.request_after(std::time::Duration::from_secs_f64(autosave::QUIET_SECS));
        }
    }
}

/// 설정과 무관하게 도는 **기본 틱**(초) — 원격 자동 갱신을 꺼도 이 간격으로 깨어난다.
///
/// 로컬 재확인(끊긴 네트워크 드라이브·즐겨찾기 실재)이 이 위에서 돌기 때문이다.
/// 원격 주기를 이보다 짧게 잡으면 그만큼 자주 깨어난다 — 그러지 않으면 설정한 주기가
/// 이 값의 해상도에 갇혀 10초로 낮춰도 30초마다만 갱신된다
pub const BASE_TICK_SECS: u32 = 30;

/// 자동 재조회 판정에 드는 값들 — 앱 상태를 참조하지 않아 그대로 시험할 수 있다 (FR-67)
struct AutoRefresh {
    /// 설정의 원격 자동 갱신이 켜져 있는가
    enabled: bool,
    /// 이 패널이 원격 탭을 보이고 있는가
    remote: bool,
    /// 그 원격 탭의 연결이 서 있는가 — 끊긴 탭은 다시 붙기 전까지 조회 대상이 아니다
    connected: bool,
    /// 전송이 도는 중인가 — 앱 전체에 하나의 값이다
    transferring: bool,
    /// 재조회 주기(초)
    period: f64,
    /// 지금 (창을 연 뒤 경과 초)
    now: f64,
    /// 이 패널을 마지막으로 자동 재조회한 시각
    last_refresh: f64,
    /// 이 패널에서 마지막으로 조작이 있었던 시각
    last_input: f64,
}

/// 이 패널을 지금 다시 조회해야 하는가 (FR-67).
///
/// 여섯을 차례로 본다 — 설정 · 원격 탭 여부 · **연결 생사** · 전송 중 · 주기 · 사용자 조작 직후.
/// **조작 직후의 기준을 주기의 절반으로 둔 이유**(D10): 고정 값으로 두면 주기를 10초로
/// 낮춘 사람에게는 그 유예가 주기만큼 길어 갱신이 거의 일어나지 않는다
fn should_auto_refresh(check: AutoRefresh) -> bool {
    if !check.enabled || !check.remote || check.transferring {
        return false;
    }
    // **끊긴 탭은 보내지 않는다** — 워커는 살아 있어 명령이 접수되므로, 막지 않으면
    // 주기마다 죽은 소켓에 조회가 나가고 그때마다 연결 확인까지 함께 돈다
    if !check.connected {
        return false;
    }
    if check.now - check.last_refresh < check.period {
        return false;
    }
    check.now - check.last_input >= check.period / 2.0
}

/// 로컬 재확인 판정에 드는 값들 — 위 `AutoRefresh`와 같은 이유로 묶는다.
/// 셋이 나란히 `f64`라 인자로 늘어놓으면 자리가 뒤바뀌어도 컴파일이 통과한다
struct Rescan {
    /// 앞선 확인이 아직 돌고 있는가
    running: bool,
    /// 재확인 주기(초)
    period: f64,
    /// 지금 (창을 연 뒤 경과 초)
    now: f64,
    /// 마지막으로 확인을 띄운 시각
    last: f64,
}

/// 로컬 재확인(끊긴 드라이브·즐겨찾기 실재)을 지금 다시 띄워야 하는가 (FR-67).
///
/// **앞선 확인이 아직 돌고 있으면 띄우지 않는다** — 끊긴 경로 하나의 판정이 첫 시도에
/// 2.8초까지 걸리고(`fs::drives::is_reachable` 실측) 즐겨찾기까지 더하면 한 번이 수십 초가
/// 될 수 있다. 주기마다 그냥 띄우면 워커가 겹쳐 쌓인다
fn should_rescan(check: Rescan) -> bool {
    !check.running && check.now - check.last >= check.period
}

fn tab_lines(
    panels: &[Vec<TabSpec>],
    site_name: impl Fn(SiteId) -> Option<String>,
) -> Vec<crate::app::workspace::TabLine> {
    use crate::app::workspace::TabLine;
    panels
        .iter()
        .enumerate()
        .flat_map(|(panel, tabs)| {
            tabs.iter()
                .enumerate()
                .map(move |(tab, spec)| (panel, tab, spec))
        })
        .map(|(panel, tab, spec)| TabLine {
            panel,
            tab,
            text: match spec {
                TabSpec::Local(path) => path.to_string_lossy().into_owned(),
                TabSpec::Remote { site, path } => {
                    let name = site_name(*site).unwrap_or_default();
                    format!("{name}:{path}")
                }
            },
        })
        .collect()
}

/// 두 사각형이 겹치는 넓이 — 닫힌 자리를 누가 이어받았는지 고르는 데 쓴다
fn overlap_area(a: LayoutRect, b: LayoutRect) -> i64 {
    let w = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
    let h = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
    if w <= 0 || h <= 0 {
        return 0;
    }
    w as i64 * h as i64
}

/// OS에서 끌어온 것이 놓인 자리 (FR-61) — 탭의 종류가 처리를 가른다
enum OsDropTarget {
    Local(std::path::PathBuf),
    Remote {
        site: crate::remote::types::SiteId,
        dir: crate::remote::types::RemotePath,
    },
}

/// 파일 작업 실패 사유가 상태 줄에 머무는 시간(초) — 알림(FR-43)보다 조금 길게 둔다
const NOTICE_SECS: f64 = 6.0;

/// 지금 벽시계 시각을 FILETIME으로 읽는다 — 큐가 전송 시각을 적는 데 쓴다.
///
/// **환산은 `panel::file_list::unix_seconds_to_filetime`에 맡긴다** — 기점 차이(1601 ↔ 1970)
/// 상수를 여기 또 적으면 한쪽만 틀렸을 때 아무도 알아채지 못한다. 그 함수는 두 목록이 같은
/// 자로 정렬하려고 이미 두고 있던 것이다.
///
/// **초 단위면 충분하다** — 큐의 시간 열이 초까지만 적는다(`queue_panel::format_time_range`).
/// 시계를 읽는 것은 파일시스템에 닿지 않아 UI 스레드에서 불러도 프레임이 멈추지 않는다
fn system_time_now() -> u64 {
    let Ok(since_epoch) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) else {
        // 시스템 시계가 1970 이전을 가리킨다 — 「모른다」로 두고 화면은 `—`를 보인다
        return 0;
    };
    crate::panel::file_list::unix_seconds_to_filetime(since_epoch.as_secs() as i64)
}

/// 로컬 폴더를 펼친 결과 — 올릴 파일들과 **읽지 못해 건너뛴 폴더 수**.
///
/// 이름을 `transfer::Expanded`와 달리 두는 이유: 그쪽은 뿌리 기준 상대 경로를 들고
/// 이쪽은 사이트와 서버 경로까지 든다 — 같은 이름이면 오가며 읽을 때 헷갈린다
///
/// 건너뛴 것을 함께 나르는 이유: 권한 없는 폴더 하나 때문에 나머지를 버리지는 않지만,
/// 조용히 빼면 사용자는 그 파일들이 왜 큐에 없는지 알 길이 없다 (plan Edge Case)
type ExpandResult = (
    SiteId,
    Vec<(PathBuf, RemotePath, u64)>,
    Vec<RemotePath>,
    usize,
);

/// 시작 폴더 — 인자로 폴더를 받으면 그곳에서, 없으면 홈 폴더에서 시작한다
/// (탐색기의 "여기서 열기"처럼 쓰이며, 대량 폴더 성능 측정에도 이 경로를 쓴다).
///
/// 패널이 **로컬 자리를 잃었을 때의 폴백**이기도 하다 — 원격 탭에서 새 탭을 열 때와
/// 원격 탭만 보고 있는 패널을 나눌 때 갈 곳이 여기다
pub(crate) fn start_dir() -> PathBuf {
    let from_arg = std::env::args().nth(1).filter(|a| !a.starts_with("--"));
    if let Some(arg) = from_arg {
        let path = PathBuf::from(arg);
        if path.is_dir() {
            return path;
        }
    }
    std::env::var("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(r"C:\"))
}

#[cfg(test)]
mod tests {
    /// 드라이브 감시 워커가 보낸 목록이 **`refresh`로** 반영되는가 (2026-09-09).
    ///
    /// `replace`를 쓰면 그 순간 끊긴 네트워크 드라이브의 X 배지가 사라졌다가 다음 주기
    /// 확인(30초)에야 돌아온다 — 사용자에게는 USB를 꽂을 때마다 배지가 깜빡이는 것으로 보인다.
    /// 소스를 훑어 재는 이유는 `poll_drives`가 앱 상태 전체를 들고 있어 시험이 그것을 세울 수
    /// 없기 때문이다(아래 `행_메뉴_다시_시도는_전체와_같은_길을_쓴다`와 같은 방식)
    #[test]
    fn 드라이브_감시_결과는_배지를_지키는_길로_간다() {
        let source = include_str!("app.rs");
        let start = source
            .find("self.drive_watch.try_recv()")
            .expect("감시 채널을 읽는 자리를 찾지 못했다");
        // **고정 길이로 자르지 않는다** — 그 갈래가 몇 바이트만 늘어도 경계가 한글 문자
        // 안으로 들어가 무관한 수정이 이 시험을 깨뜨린다. 다음 갈래 머리까지로 자른다
        let rest = &source[start..];
        let end = rest
            .find("let Some(rx) = &self.drive_scan")
            .expect("다음 갈래를 찾지 못했다");
        let arm = &rest[..end];
        assert!(
            arm.contains("self.drives.refresh("),
            "감시 결과가 `refresh`를 거치지 않는다 — 꽂을 때마다 끊김 배지가 깜빡인다"
        );
    }

    /// 행 메뉴의 `다시 시도`가 **`전체 다시 시도`와 같은 길**을 쓰는가 (`queue.retry`).
    ///
    /// 종전에는 `queue.update(id, Wait)`를 불러 자동 재시도 횟수가 0으로 돌아가지 않았다 —
    /// README·PRD가 「손으로 누른 `다시 시도`는 그 횟수를 0으로 되돌린다」고 적은 것과
    /// 어긋나 있었다. 소스를 훑어 재는 이유는 `apply_queue_action`이 앱 상태 전체를 들고
    /// 있어 시험이 그것을 세울 수 없기 때문이다(이 레포의 규약 강제 시험과 같은 방식)
    #[test]
    fn 행_메뉴_다시_시도는_전체와_같은_길을_쓴다() {
        let source = include_str!("app.rs");
        let start = source
            .find("QueueAction::Retry(ids)")
            .expect("행 메뉴 다시 시도 갈래를 찾지 못했다");
        // **고정 길이로 자르지 않는다** — 그 갈래가 몇 바이트만 늘어도 경계가 한글 문자
        // 안으로 들어가 무관한 수정이 이 시험을 깨뜨린다. 다음 갈래 머리까지로 자른다
        let rest = &source[start..];
        let end = rest
            .find("QueueAction::RetryAll")
            .expect("다음 갈래를 찾지 못했다");
        let arm = &rest[..end];
        assert!(
            arm.contains("queue.retry(&ids)"),
            "행 메뉴 `다시 시도`가 `retry`를 거치지 않는다 — 재시도 횟수가 0으로 돌아가지 않는다"
        );
    }

    use super::*;

    /// 업로드 하위 메뉴 한 줄의 문구 (2026-08-28 사용자 결정).
    ///
    /// **경로 전체가 아니라 마지막 폴더 이름만** 적는다 — 깊은 곳에서 줄이 길어지면
    /// 어느 서버인지가 묻힌다
    #[test]
    fn 연결되지_않은_원격_탭은_업로드_대상이_아니다() {
        // 연결이 없으면 파일을 보낼 수 없다 — `upload_dir`의 기존 기준과 같다 (FR-54).
        // 사이트가 사라진 탭도 뺀다(보낼 곳을 모른다)
        use crate::panel::tabs::TabPhase;
        use crate::remote::connection::ConnectionId;
        use crate::remote::types::RemotePath;

        let mut sites = SiteStore::new();
        let site = sites.add("웹서버");
        let 연결 = ConnectionId(1);

        // ① 연결된 원격 탭 — 대상이다
        let 이어짐 = TabSource::Remote {
            site,
            conn: Some(연결),
            path: RemotePath::new("/pub/htdocs"),
            phase: TabPhase::Ok,
        };
        let target = upload_target_of(&이어짐, &sites).expect("연결된 탭은 대상이다");
        assert_eq!(target.site, site);
        assert_eq!(target.dir, RemotePath::new("/pub/htdocs"));
        assert_eq!(target.label, "웹서버 › htdocs");

        // ② 연결이 없는 원격 탭 — 빠진다
        let 끊김 = TabSource::Remote {
            site,
            conn: None,
            path: RemotePath::new("/pub"),
            phase: TabPhase::Ok,
        };
        assert_eq!(
            upload_target_of(&끊김, &sites),
            None,
            "끊긴 탭이 대상에 들었다"
        );

        // ③ 로컬 탭 — 빠진다
        let 로컬 = TabSource::Local(PathBuf::from(r"C:\"));
        assert_eq!(upload_target_of(&로컬, &sites), None);

        // ④ 사이트가 사라진 탭 — 빠진다(보낼 곳을 모른다)
        let 없는_사이트 = TabSource::Remote {
            site: SiteId(9999),
            conn: Some(연결),
            path: RemotePath::new("/pub"),
            phase: TabPhase::Ok,
        };
        assert_eq!(
            upload_target_of(&없는_사이트, &sites),
            None,
            "사라진 사이트의 탭이 대상에 들었다"
        );
    }

    #[test]
    fn 업로드_메뉴_라벨은_사이트와_마지막_폴더만_적는다() {
        use crate::remote::types::RemotePath;

        // 루트를 보고 있으면 사이트 이름만
        assert_eq!(upload_menu_label("웹서버", &RemotePath::root()), "웹서버");
        assert_eq!(upload_menu_label("웹서버", &RemotePath::new("/")), "웹서버");

        // 하위 폴더면 **마지막 이름만** — 경로를 다 적지 않는다
        assert_eq!(
            upload_menu_label("웹서버", &RemotePath::new("/pub/htdocs")),
            "웹서버 › htdocs"
        );
        assert_eq!(
            upload_menu_label("웹서버", &RemotePath::new("/a/b/c/깊은 폴더")),
            "웹서버 › 깊은 폴더",
            "경로 전체가 적혔다"
        );

        // 이름에 공백·비ASCII가 있어도 그대로다
        assert_eq!(
            upload_menu_label("사내 FTP", &RemotePath::new("/자료실")),
            "사내 FTP › 자료실"
        );
    }
    use std::path::Path;

    /// 다시 띄워야 하는 정상 상태 — 각 시험이 한 값씩 어긋뜨려 본다
    fn 재확인() -> Rescan {
        Rescan {
            running: false,
            period: 30.0,
            now: 100.0,
            last: 60.0,
        }
    }

    #[test]
    fn 주기가_지나면_로컬_재확인을_다시_띄운다() {
        assert!(should_rescan(재확인()));
    }

    #[test]
    fn 앞선_확인이_아직_돌면_새로_띄우지_않는다() {
        // FR-67 acceptance ⓔ — 끊긴 경로 하나가 수십 초를 먹을 수 있어, 주기마다 그냥
        // 띄우면 워커가 겹쳐 쌓인다
        assert!(!should_rescan(Rescan {
            running: true,
            ..재확인()
        }));
    }

    #[test]
    fn 주기가_지나지_않으면_로컬_재확인을_띄우지_않는다() {
        assert!(!should_rescan(Rescan {
            last: 80.0,
            ..재확인()
        }));
        // 경계는 포함이다 — 딱 주기가 지난 프레임에서 미루면 다음 프레임까지 밀린다
        assert!(should_rescan(Rescan {
            now: 90.0,
            ..재확인()
        }));
    }

    /// 재조회해야 하는 정상 상태 — 각 시험이 한 값씩 어긋뜨려 본다
    fn 재조회() -> AutoRefresh {
        AutoRefresh {
            enabled: true,
            remote: true,
            connected: true,
            transferring: false,
            period: 30.0,
            now: 100.0,
            last_refresh: 60.0,
            last_input: 60.0,
        }
    }

    #[test]
    fn 주기가_지난_보이는_원격_탭은_다시_조회한다() {
        assert!(should_auto_refresh(재조회()));
    }

    #[test]
    fn 설정을_끄면_재조회하지_않는다() {
        // FR-67 acceptance ⓕ — 끄면 원격 재조회만 멈춘다(기본 틱은 계속 돈다)
        assert!(!should_auto_refresh(AutoRefresh {
            enabled: false,
            ..재조회()
        }));
    }

    #[test]
    fn 원격_탭이_아니면_재조회하지_않는다() {
        // FR-67 acceptance ⓖ — 로컬 목록은 변경 감시(FR-10)가 따로 본다
        assert!(!should_auto_refresh(AutoRefresh {
            remote: false,
            ..재조회()
        }));
    }

    #[test]
    fn 연결이_끊긴_원격_탭은_재조회하지_않는다() {
        // 사용자 보고 2026-09-16 — 워커는 살아 있어 명령이 접수되므로, 막지 않으면
        // 끊긴 뒤에도 주기마다 죽은 소켓을 두드린다
        assert!(!should_auto_refresh(AutoRefresh {
            connected: false,
            ..재조회()
        }));
    }

    #[test]
    fn 전송이_도는_중에는_재조회하지_않는다() {
        // FR-67 acceptance ⓓ — 같은 서버를 조회로 더 붙잡지 않는다
        assert!(!should_auto_refresh(AutoRefresh {
            transferring: true,
            ..재조회()
        }));
    }

    #[test]
    fn 주기가_지나지_않았으면_재조회하지_않는다() {
        assert!(!should_auto_refresh(AutoRefresh {
            last_refresh: 80.0,
            ..재조회()
        }));
    }

    #[test]
    fn 사용자_조작_직후에는_건너뛴다() {
        // FR-67 acceptance ⓔ (D10) — 주기의 절반 이내에 조작이 있었으면 미룬다.
        // 그 절반이 지나면 다시 조회한다
        assert!(!should_auto_refresh(AutoRefresh {
            last_input: 90.0,
            ..재조회()
        }));
        assert!(should_auto_refresh(AutoRefresh {
            last_input: 85.0,
            ..재조회()
        }));
    }

    fn rect(x: i32, y: i32, w: i32, h: i32) -> LayoutRect {
        LayoutRect { x, y, w, h }
    }

    #[test]
    fn 닫기는_전달받은_패널을_대상으로_한다() {
        // 패널 메뉴 팝업은 자기 패널 밖으로 뻗을 수 있고, 그 위에서 고르면 아래 깔린 패널이
        // 활성이 된다(활성 판정이 포인터 위치 기반). 그 상태로 활성 패널을 닫으면 사용자가
        // 누른 것과 다른 패널이 사라진다 — 이 테스트가 그것을 막는다 (D16)
        let area = rect(0, 0, 1200, 800);
        let mut view = WorkspaceView::new(PathBuf::from(r"C:\"));
        let left = view.active;
        let right = view
            .layout
            .split(left, SplitDir::Horizontal, SplitPlace::After, area)
            .unwrap();
        view.panels
            .insert(right, PanelState::new(PathBuf::from(r"D:\")));
        // 활성은 왼쪽인데, 닫으라고 지시받은 것은 오른쪽이다
        view.active = left;

        view.close_panel(right, area);

        assert_eq!(view.layout.panel_count(), 1);
        assert!(
            view.layout.panel_ids().contains(&left),
            "대상이 아닌 활성 패널이 닫혔다"
        );
        assert!(!view.panels.contains_key(&right), "닫힌 패널 상태가 남았다");
    }

    #[test]
    fn 탭_줄은_패널_순서와_탭_순서로_모든_탭을_담는다() {
        let site = SiteId(7);
        let panels = vec![
            vec![
                TabSpec::Local(PathBuf::from(r"C:\a")),
                TabSpec::Local(PathBuf::from(r"C:\a")),
            ],
            vec![TabSpec::Remote {
                site,
                path: RemotePath::new("/www"),
            }],
        ];
        let lines = tab_lines(&panels, |id| (id == site).then(|| "서버".to_owned()));
        let got: Vec<(usize, usize, &str)> = lines
            .iter()
            .map(|line| (line.panel, line.tab, line.text.as_str()))
            .collect();
        assert_eq!(
            got,
            vec![(0, 0, r"C:\a"), (0, 1, r"C:\a"), (1, 0, "서버:/www")],
            "같은 경로도 탭마다 한 줄이고 원격은 사이트 이름을 붙인다"
        );
    }

    #[test]
    fn 탭_줄은_긴_경로도_끝_폴더까지_줄이지_않고_담는다() {
        let long = format!(r"C:\{}\끝폴더", "가".repeat(200));
        let panels = vec![vec![TabSpec::Local(PathBuf::from(&long))]];
        let lines = tab_lines(&panels, |_| None);
        assert_eq!(lines[0].text, long, "툴팁이 전체 경로를 보여야 한다");
    }

    #[test]
    fn focus_tab_은_그_패널을_활성으로_하고_탭을_바꾼다() {
        let repaint = crate::ui::repaint::Repaint::noop();
        let area = rect(0, 0, 1200, 800);
        let mut view = WorkspaceView::new(PathBuf::from(r"C:\"));
        let left = view.active;
        let right = view
            .layout
            .split(left, SplitDir::Horizontal, SplitPlace::After, area)
            .unwrap();
        let mut panel = PanelState::new(PathBuf::from(r"D:\"));
        panel.open_local_tab(PathBuf::from(r"D:\둘째"), &repaint);
        view.panels.insert(right, panel);
        view.active = left;

        assert!(view.focus_tab(right, 0, &repaint));
        assert_eq!(view.active, right, "그 패널이 활성이 되지 않았다");
        assert_eq!(
            view.panels[&right].active_tab(),
            0,
            "그 탭으로 바뀌지 않았다"
        );
    }

    #[test]
    fn 없는_패널이나_자리면_focus_tab_은_아무것도_하지_않는다() {
        let repaint = crate::ui::repaint::Repaint::noop();
        let mut view = WorkspaceView::new(PathBuf::from(r"C:\"));
        let active = view.active;
        assert!(!view.focus_tab(PanelId(99), 0, &repaint));
        assert!(!view.focus_tab(active, 5, &repaint));
        assert_eq!(view.active, active);
    }

    #[test]
    fn open_path_는_로컬_탭이면_그_자리에서_옮긴다() {
        let repaint = crate::ui::repaint::Repaint::noop();
        let target = std::env::temp_dir();
        let mut view = WorkspaceView::new(PathBuf::from(r"C:\"));
        let active = view.active;
        let mut icons = crate::fs::icons::IconCache::new();
        let mut cache = crate::panel::dir_cache::DirCache::new();
        view.panels
            .get_mut(&active)
            .expect("패널")
            .poll(&repaint, &mut icons, &mut cache);
        view.open_path(target.clone(), &repaint);
        let panel = view.panels.get_mut(&active).expect("패널");
        for _ in 0..500 {
            panel.poll(&repaint, &mut icons, &mut cache);
            if panel.dir() == target {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(panel.dir(), target, "그 탭에서 옮겨 가지 않았다");
        assert_eq!(panel.tabs().len(), 1, "새 탭을 열었다");
    }

    #[test]
    fn open_path_는_원격_탭이면_새_로컬_탭을_연다() {
        let repaint = crate::ui::repaint::Repaint::noop();
        let mut view = WorkspaceView::new(PathBuf::from(r"C:\"));
        let active = view.active;
        view.panels
            .get_mut(&active)
            .expect("패널")
            .open_remote_tab(SiteId(1), RemotePath::new("/pub"));
        view.open_path(PathBuf::from(r"C:\고른곳"), &repaint);
        let panel = &view.panels[&active];
        assert_eq!(
            panel.tabs().len(),
            3,
            "원격 탭을 덮었거나 새 탭을 열지 않았다"
        );
        assert!(!panel.is_remote(), "새 로컬 탭이 활성이 아니다");
        assert_eq!(
            panel.tabs()[2].source.local_path(),
            Some(std::path::Path::new(r"C:\고른곳"))
        );
    }

    #[test]
    fn 원격_패널을_나누면_새_패널은_시작_폴더를_연다() {
        // 사용자 보고 — 원격 탭을 보던 패널을 나누면 새 패널의 목록이 비어 있었다.
        // 원격 탭은 로컬 자리가 없어(`dir()`이 빈 경로) 그 값을 그대로 물려받았기 때문이다
        let area = rect(0, 0, 1200, 800);
        let mut view = WorkspaceView::new(PathBuf::from(r"C:\"));
        let target = view.active;
        view.panels
            .get_mut(&target)
            .expect("패널")
            .open_remote_tab_only(SiteId(1), RemotePath::new("/var/www"));

        let added = view
            .split_panel(target, SplitDir::Horizontal, SplitPlace::After, area)
            .expect("나뉘어야 한다");

        let dir = view
            .panels
            .get(&added)
            .expect("새 패널")
            .dir()
            .to_path_buf();
        assert!(
            !dir.as_os_str().is_empty(),
            "새 패널이 열거할 수 없는 빈 경로를 가리킨다"
        );
        assert_eq!(dir, start_dir(), "새 패널이 시작 폴더에서 시작하지 않는다");
    }

    #[test]
    fn 겹치지_않으면_0이다() {
        assert_eq!(overlap_area(rect(0, 0, 10, 10), rect(20, 20, 10, 10)), 0);
        // 변끼리 맞닿기만 한 경우도 넓이는 0
        assert_eq!(overlap_area(rect(0, 0, 10, 10), rect(10, 0, 10, 10)), 0);
    }

    #[test]
    fn 부분_겹침은_교집합_넓이다() {
        assert_eq!(overlap_area(rect(0, 0, 10, 10), rect(5, 5, 10, 10)), 25);
    }

    #[test]
    fn 닫힌_자리를_더_많이_덮는_쪽이_크다() {
        // 닫힌 패널이 오른쪽 절반이었다면, 그 자리를 흡수한 패널의 겹침이 더 커야 한다
        let closed = rect(500, 0, 500, 600);
        let absorbed = rect(0, 0, 1000, 600);
        let far = rect(0, 0, 200, 600);
        assert!(overlap_area(absorbed, closed) > overlap_area(far, closed));
    }

    #[test]
    fn 분할은_전달받은_패널을_대상으로_한다() {
        // 패널 메뉴는 패널마다 있어 활성 패널이 아닌 곳에서도 열린다 (D3·D16).
        // 활성 패널을 대상으로 삼으면 엉뚱한 패널이 나뉘므로 이 테스트가 그것을 막는다
        let area = rect(0, 0, 1200, 800);
        let mut view = WorkspaceView::new(PathBuf::from(r"C:\"));
        let left = view.active;
        let right = view
            .layout
            .split(left, SplitDir::Horizontal, SplitPlace::After, area)
            .unwrap();
        view.panels
            .insert(right, PanelState::new(PathBuf::from(r"D:\")));
        view.active = left;

        let left_before = pane_rect(&view, left, area);
        view.split_panel(right, SplitDir::Vertical, SplitPlace::After, area);

        assert_eq!(view.layout.panel_count(), 3);
        assert_eq!(
            pane_rect(&view, left, area),
            left_before,
            "대상이 아닌 패널(활성 패널)의 자리는 그대로여야 한다"
        );
        // 분할하면 새로 생긴 패널이 활성이 된다 — 이어서 조작할 곳이 거기이기 때문
        let added = view
            .layout
            .panel_ids()
            .into_iter()
            .find(|id| *id != left && *id != right)
            .expect("새 패널이 트리에 있어야 한다");
        assert_eq!(view.active, added);
    }

    /// 지정 패널의 현재 사각형 — 어느 패널이 나뉘었는지 자리로 판별한다
    fn pane_rect(view: &WorkspaceView, id: PanelId, area: LayoutRect) -> LayoutRect {
        view.layout
            .compute_rects(area)
            .panes
            .iter()
            .find(|(pane_id, _)| *pane_id == id)
            .map(|(_, r)| *r)
            .expect("패널이 트리에 있어야 한다")
    }

    #[test]
    fn 앞에_둔_분할도_세션_왕복에서_탭이_제자리에_남는다() {
        // 세션은 패널 배열을 리프 walk 순서로 짝지으므로, 새 리프가 앞에 들어가도
        // 저장·복원에서 짝이 밀리면 안 된다 (왼쪽·위쪽 분할의 회귀 방지)
        let area = rect(0, 0, 1200, 800);
        let mut view = WorkspaceView::new(PathBuf::from(r"C:\"));
        let kept = view.active;
        let added = view
            .layout
            .split(kept, SplitDir::Horizontal, SplitPlace::Before, area)
            .unwrap();
        view.panels
            .insert(added, PanelState::new(PathBuf::from(r"D:\")));

        let state = view.to_state("워크스페이스 1".into(), false);
        assert_eq!(
            state.panels[0].tabs,
            vec![TabSpec::Local(PathBuf::from(r"D:\"))],
            "walk 순서상 앞에 온 새 패널이 첫 번째로 저장된다"
        );
        assert_eq!(
            state.panels[1].tabs,
            vec![TabSpec::Local(PathBuf::from(r"C:\"))]
        );

        let restored = WorkspaceView::from_state(&state);
        let ids = restored.layout.panel_ids();
        assert_eq!(restored.panels[&ids[0]].dir(), Path::new(r"D:\"));
        assert_eq!(restored.panels[&ids[1]].dir(), Path::new(r"C:\"));
    }

    #[test]
    fn 연결하면_활성_패널이_오른쪽으로_나뉜다() {
        // Acceptance ①③ — 로컬과 원격을 나란히 두는 것이 이 기능의 쓰임이다 (FR-35)
        let area = rect(0, 0, 1200, 800);
        let mut view = WorkspaceView::new(PathBuf::from(r"C:\"));
        let source = view.active;
        let before = pane_rect(&view, source, area);

        let opened = view
            .split_panel(source, SplitDir::Horizontal, SplitPlace::After, area)
            .expect("공간이 넉넉하면 나뉜다");

        assert_eq!(view.layout.panel_count(), 2, "패널 수가 늘지 않았다");
        assert_eq!(view.active, opened, "새 패널이 활성이 아니다");
        // 새 패널은 **원래 패널의 오른쪽**에 온다
        let left = pane_rect(&view, source, area);
        let right = pane_rect(&view, opened, area);
        assert!(left.x < right.x, "새 패널이 왼쪽에 생겼다");
        assert_eq!(left.x, before.x, "원래 패널이 옮겨졌다");
    }

    #[test]
    fn 연결해도_기존_분할_구조는_그대로다() {
        // Acceptance ② — 4분할 상태에서 연결해도 나머지 패널의 자리가 흔들리면 안 된다 (FR-1 회귀)
        let area = rect(0, 0, 1600, 900);
        let mut view = WorkspaceView::new(PathBuf::from(r"C:\"));
        let first = view.active;
        let second = view
            .split_panel(first, SplitDir::Horizontal, SplitPlace::After, area)
            .expect("분할 1");
        let third = view
            .split_panel(second, SplitDir::Vertical, SplitPlace::After, area)
            .expect("분할 2");
        let fourth = view
            .split_panel(first, SplitDir::Vertical, SplitPlace::After, area)
            .expect("분할 3");
        assert_eq!(view.layout.panel_count(), 4, "4분할 상태를 만들지 못했다");
        let untouched: Vec<(PanelId, LayoutRect)> = [first, third, fourth]
            .into_iter()
            .map(|id| (id, pane_rect(&view, id, area)))
            .collect();

        // 이 4분할 상태에서 두 번째 패널을 대상으로 연결한다
        view.split_panel(second, SplitDir::Horizontal, SplitPlace::After, area)
            .expect("연결 분할");

        assert_eq!(view.layout.panel_count(), 5);
        for (id, before) in untouched {
            assert_eq!(
                pane_rect(&view, id, area),
                before,
                "대상이 아닌 패널의 자리가 바뀌었다"
            );
        }
    }

    #[test]
    fn 나눌_자리가_없으면_분할하지_않는다() {
        // Acceptance ④ — 이때 호출부는 현재 패널의 새 탭으로 물러선다
        let tiny = rect(0, 0, crate::app::layout::MIN_PANE_SIZE, 400);
        let mut view = WorkspaceView::new(PathBuf::from(r"C:\"));
        let source = view.active;

        assert_eq!(
            view.split_panel(source, SplitDir::Horizontal, SplitPlace::After, tiny),
            None,
            "좁은 화면에서 분할이 섰다"
        );
        assert_eq!(view.layout.panel_count(), 1, "패널이 늘었다");
        assert_eq!(view.active, source, "활성 패널이 바뀌었다");
    }

    #[test]
    fn 워크스페이스_뷰는_패널_하나로_시작한다() {
        let view = WorkspaceView::new(PathBuf::from(r"C:\"));
        assert_eq!(view.layout.panel_count(), 1);
        assert_eq!(view.panels.len(), 1);
        assert_eq!(view.active_dir(), Some(PathBuf::from(r"C:\")));
    }

    #[test]
    fn 트레이가_켜져_있을_때만_닫기를_숨김으로_바꾼다() {
        // Acceptance — 토글이 꺼져 있으면 `✕`는 종전대로 종료한다
        assert!(
            should_hide_on_close(true, true, false),
            "숨겨야 하는데 종료한다"
        );
        assert!(
            !should_hide_on_close(false, true, false),
            "토글이 꺼졌는데 숨긴다"
        );
    }

    #[test]
    fn 아이콘이_없으면_숨기지_않는다() {
        // 아이콘 없이 숨기면 창을 되부를 방법이 사라진다 — 작업 관리자로 죽여야 한다
        assert!(
            !should_hide_on_close(true, false, false),
            "트레이 아이콘이 없는데 창을 숨긴다"
        );
    }

    #[test]
    fn 트레이_메뉴_종료는_가로채지_않는다() {
        // 그 닫기는 트레이로 보내는 것이 아니라 진짜 종료다 — 가로채면 앱을 끌 수 없다
        assert!(
            !should_hide_on_close(true, true, true),
            "종료 중인데 창만 숨긴다"
        );
    }

    /// 로컬 탭 하나를 든 패널
    fn local_panel(dir: &str) -> PanelState {
        PanelState::new(PathBuf::from(dir))
    }

    /// 연결까지 붙은 원격 탭을 활성으로 둔 패널 — 앞의 로컬 탭은 배경으로 남는다
    fn remote_panel(dir: &str, site: u32, path: &str, conn: u32) -> PanelState {
        let mut panel = local_panel(dir);
        panel.open_remote_tab(SiteId(site), RemotePath::new(path));
        assert!(
            panel.attach_conn(ConnectionId(conn)),
            "원격 탭에 연결이 붙지 않았다"
        );
        panel
    }

    #[test]
    fn 마지막으로_누른_패널의_활성_탭이_전송_대상이_된다() {
        // 화면에 아이콘으로 보이는 곳과 실제로 가는 곳이 같아야 한다 (FR-54)
        let area = rect(0, 0, 1200, 800);
        let mut view = WorkspaceView::new(PathBuf::from(r"C:\"));
        let left = view.active;
        view.panels.insert(left, local_panel(r"D:\받은 파일"));
        let right = view
            .layout
            .split(left, SplitDir::Horizontal, SplitPlace::After, area)
            .unwrap();
        view.panels
            .insert(right, remote_panel(r"C:\", 7, "/pub", 3));

        view.note_pressed(left);
        view.note_pressed(right);

        let targets = view.transfer_targets();
        assert_eq!(
            targets.download,
            view.panels[&left].active_tab_id().into(),
            "받기 대상이 마지막으로 누른 로컬 탭이 아니다"
        );
        assert_eq!(targets.upload, view.panels[&right].active_tab_id().into());
        assert_eq!(view.download_dir(), Some(PathBuf::from(r"D:\받은 파일")));
        assert_eq!(
            view.upload_dir(),
            Some((SiteId(7), RemotePath::new("/pub")))
        );
    }

    #[test]
    fn 원격_탭으로_옮겨도_받기_대상은_그_로컬_탭을_지킨다() {
        // 한 패널에 로컬·원격 탭이 섞이면(나눌 자리가 없어 같은 패널에 열린 경우) 패널만
        // 기억하는 방식은 원격 탭을 보는 순간 받기 대상을 잃는다 — 그래서 탭을 기억한다 (D2)
        let mut view = WorkspaceView::new(PathBuf::from(r"C:\"));
        let only = view.active;
        view.panels.insert(only, local_panel(r"D:\받은 파일"));
        view.note_pressed(only);
        let 로컬_탭 = view.panels[&only].active_tab_id();

        // 같은 패널에 원격 탭을 열면 로컬 탭은 배경으로 밀린다
        view.panels
            .get_mut(&only)
            .unwrap()
            .open_remote_tab(SiteId(1), RemotePath::new("/pub"));
        view.note_pressed(only);

        let targets = view.transfer_targets();
        assert_eq!(targets.download, Some(로컬_탭), "받기 대상이 사라졌다");
        assert_eq!(view.download_dir(), Some(PathBuf::from(r"D:\받은 파일")));
    }

    #[test]
    fn 배경_탭이_대상이면_올릴_것이_없다() {
        // 목록 선택은 패널마다 하나뿐이라 배경 탭의 선택은 화면에 남아 있지 않다 (D3)
        let mut view = WorkspaceView::new(PathBuf::from(r"C:\"));
        let only = view.active;
        view.panels
            .insert(only, remote_panel(r"D:\받은 파일", 1, "/pub", 2));
        view.note_pressed(only);

        let targets = view.transfer_targets();
        assert!(targets.upload.is_some(), "올릴 곳은 정해져 있어야 한다");
        assert!(view.upload_source().is_empty());
        assert!(!targets.can_upload, "배경 탭의 선택으로 올리기가 열렸다");
    }

    #[test]
    fn 대상_탭이_사라지면_같은_종류의_활성_탭으로_되돌아간다() {
        let mut view = WorkspaceView::new(PathBuf::from(r"C:\"));
        let only = view.active;
        view.panels.insert(only, local_panel(r"D:\받은 파일"));
        view.note_pressed(only);
        let 옛_탭 = view.panels[&only].active_tab_id();

        // 그 패널을 통째로 갈아 끼우면 옛 탭은 어디에도 없다
        view.panels.insert(only, local_panel(r"E:\새 폴더"));
        let targets = view.transfer_targets();
        assert_ne!(targets.download, Some(옛_탭));
        assert_eq!(view.download_dir(), Some(PathBuf::from(r"E:\새 폴더")));

        // 활성 탭이 로컬인 패널이 하나도 없으면 받기 대상 자체가 없다
        view.panels
            .insert(only, remote_panel(r"E:\새 폴더", 1, "/pub", 2));
        let targets = view.transfer_targets();
        assert_eq!(targets.download, None);
        assert!(!targets.can_download);
    }

    #[test]
    fn zip_탭이_활성인_패널은_받기_쓰기_대상이_아니다() {
        // FR-78 — zip 탭은 읽기 전용이라 받기 아이콘이 붙지 않는다
        let mut view = WorkspaceView::new(PathBuf::from(r"C:"));
        let only = view.active;
        let mut panel = local_panel(r"D:\받은 파일");
        panel.enter_zip_for_test(PathBuf::from(r"D:\받은 파일\자료.zip"));
        view.panels.insert(only, panel);
        view.note_pressed(only);
        let targets = view.transfer_targets();
        assert_eq!(targets.download, None, "zip 탭이 받기 대상이 됐다");
        assert!(!targets.can_download);
    }

    #[test]
    fn 받기_대상_탭이_zip에_들어가면_다른_로컬_탭으로_되돌아간다() {
        let area = rect(0, 0, 1200, 800);
        let mut view = WorkspaceView::new(PathBuf::from(r"C:"));
        let left = view.active;
        view.panels.insert(left, local_panel(r"D:\받은 파일"));
        let right = view
            .layout
            .split(left, SplitDir::Horizontal, SplitPlace::After, area)
            .unwrap();
        view.panels.insert(right, local_panel(r"E:\둘째"));
        view.note_pressed(left);
        view.panels
            .get_mut(&left)
            .unwrap()
            .enter_zip_for_test(PathBuf::from(r"D:\받은 파일\자료.zip"));
        let targets = view.transfer_targets();
        assert_eq!(targets.download, Some(view.panels[&right].active_tab_id()));
        assert_eq!(view.download_dir(), Some(PathBuf::from(r"E:\둘째")));
    }

    #[test]
    fn zip_탭이_활성이면_쓰기_대상_폴더가_없다() {
        // FR-78 — 탐색기에서 끌어온 것을 zip 탭에 놓아도 어디에도 쓰지 않는다
        let mut view = WorkspaceView::new(PathBuf::from(r"C:"));
        let only = view.active;
        let mut panel = local_panel(r"D:\받은 파일");
        panel.enter_zip_for_test(PathBuf::from(r"D:\받은 파일\자료.zip"));
        view.panels.insert(only, panel);
        assert!(view.os_drop_landing(only).is_none());
        // 로컬 탭이면 그 폴더다
        view.panels.insert(only, local_panel(r"D:\받은 파일"));
        assert!(matches!(
            view.os_drop_landing(only),
            Some(OsDropTarget::Local(dir)) if dir == Path::new(r"D:\받은 파일")
        ));
    }

    fn 좌우_두_패널(left: PanelState, right: PanelState) -> (WorkspaceView, PanelId, PanelId) {
        let area = rect(0, 0, 1200, 800);
        let mut view = WorkspaceView::new(PathBuf::from(r"C:\"));
        let first = view.active;
        let second = view
            .layout
            .split(first, SplitDir::Horizontal, SplitPlace::After, area)
            .unwrap();
        view.panels.insert(first, left);
        view.panels.insert(second, right);
        view.active = first;
        (view, first, second)
    }

    fn 탭_신원(view: &WorkspaceView, panel: PanelId) -> Vec<TabId> {
        view.panels[&panel]
            .tabs()
            .iter()
            .map(|tab| tab.id)
            .collect()
    }

    #[test]
    fn 탭을_옮겨도_원격_연결은_그_탭에_남는다() {
        let repaint = crate::ui::repaint::Repaint::noop();
        let mut source = local_panel(r"C:\a");
        source.new_tab(&repaint);
        source.open_remote_tab(SiteId(3), RemotePath::new("/www"));
        assert!(source.attach_conn(ConnectionId(7)));
        let (mut view, left, right) = 좌우_두_패널(source, local_panel(r"D:\"));

        assert!(view.move_tab(
            left,
            2,
            TabTarget::Into(right),
            rect(0, 0, 1200, 800),
            &repaint
        ));

        assert!(
            view.panels[&right].uses_conn(ConnectionId(7)),
            "연결이 탭과 함께 가지 않았다"
        );
        assert!(
            !view.panels[&left].uses_conn(ConnectionId(7)),
            "원래 패널에 연결이 남았다"
        );
        assert_eq!(view.panels[&right].active_conn(), Some(ConnectionId(7)));
        assert_eq!(view.active, right);
    }

    #[test]
    fn 마지막_탭을_옮기면_원래_패널이_닫히고_받은_패널이_활성이다() {
        let repaint = crate::ui::repaint::Repaint::noop();
        let (mut view, left, right) = 좌우_두_패널(local_panel(r"C:\a"), local_panel(r"D:\"));
        let moved = 탭_신원(&view, left)[0];

        assert!(view.move_tab(
            left,
            0,
            TabTarget::Into(right),
            rect(0, 0, 1200, 800),
            &repaint
        ));

        assert_eq!(view.layout.panel_count(), 1);
        assert!(!view.panels.contains_key(&left), "빈 패널 상태가 남았다");
        assert_eq!(view.active, right);
        assert_eq!(view.panels[&right].active_tab_id(), moved);
        assert_eq!(view.panels[&right].tabs().len(), 2);
    }

    #[test]
    fn 가장자리로_옮기면_새_패널이_그_탭_하나만_든다() {
        let repaint = crate::ui::repaint::Repaint::noop();
        let mut source = local_panel(r"C:\a");
        source.new_tab(&repaint);
        let (mut view, left, right) = 좌우_두_패널(source, local_panel(r"D:\"));
        let moved = 탭_신원(&view, left)[1];
        let area = rect(0, 0, 1200, 800);

        assert!(view.move_tab(
            left,
            1,
            TabTarget::Split(right, menu::SplitTo::Down),
            area,
            &repaint
        ));

        assert_eq!(view.layout.panel_count(), 3);
        let opened = view.active;
        assert_ne!(opened, left);
        assert_ne!(opened, right);
        assert_eq!(
            탭_신원(&view, opened),
            vec![moved],
            "새 패널에 다른 탭이 딸려 왔다"
        );
        assert_eq!(view.panels[&left].tabs().len(), 1);
        let below = pane_rect(&view, opened, area);
        let above = pane_rect(&view, right, area);
        assert!(below.y > above.y, "새 패널이 아래에 서지 않았다");
        assert_eq!(below.x, above.x);
    }

    #[test]
    fn 탭_하나뿐인_패널을_자기_가장자리에_놓으면_아무_일도_없다() {
        let repaint = crate::ui::repaint::Repaint::noop();
        let (mut view, left, _) = 좌우_두_패널(local_panel(r"C:\a"), local_panel(r"D:\"));
        let area = rect(0, 0, 1200, 800);
        assert!(!view.move_tab(
            left,
            0,
            TabTarget::Split(left, menu::SplitTo::Up),
            area,
            &repaint
        ));
        assert!(!view.move_tab(left, 0, TabTarget::Into(left), area, &repaint));
        assert_eq!(view.layout.panel_count(), 2);
        assert_eq!(view.panels[&left].tabs().len(), 1);
    }

    #[test]
    fn 나눌_공간이_없으면_탭을_옮기지_않는다() {
        let repaint = crate::ui::repaint::Repaint::noop();
        let mut source = local_panel(r"C:\a");
        source.new_tab(&repaint);
        let (mut view, left, right) = 좌우_두_패널(source, local_panel(r"D:\"));
        let narrow = rect(0, 0, 400, 800);
        assert!(!view.move_tab(
            left,
            1,
            TabTarget::Split(right, menu::SplitTo::Right),
            narrow,
            &repaint
        ));
        assert_eq!(view.layout.panel_count(), 2);
        assert_eq!(
            view.panels[&left].tabs().len(),
            2,
            "나누지 못했는데 탭이 빠졌다"
        );
    }

    #[test]
    fn 로컬을_읽던_패널이_원격_탭을_받으면_읽기를_접는다() {
        let repaint = crate::ui::repaint::Repaint::noop();
        let mut source = local_panel(r"C:\a");
        source.open_remote_tab(SiteId(3), RemotePath::new("/www"));
        let mut target = local_panel(r"C:\");
        target.refresh(&repaint);
        assert!(target.is_loading(), "읽는 중 상태를 만들지 못했다");
        let (mut view, left, right) = 좌우_두_패널(source, target);

        assert!(view.move_tab(
            left,
            1,
            TabTarget::Into(right),
            rect(0, 0, 1200, 800),
            &repaint
        ));

        assert!(view.panels[&right].is_remote());
        assert!(
            !view.panels[&right].is_loading(),
            "원격 탭 아래에서 로컬 읽기가 남았다"
        );
    }

    #[test]
    fn 같은_패널_자리에_놓으면_순서만_바뀐다() {
        let repaint = crate::ui::repaint::Repaint::noop();
        let mut source = local_panel(r"C:\a");
        source.new_tab(&repaint);
        source.new_tab(&repaint);
        let (mut view, left, _) = 좌우_두_패널(source, local_panel(r"D:\"));
        let ids = 탭_신원(&view, left);

        assert!(view.move_tab(
            left,
            0,
            TabTarget::At(left, 2),
            rect(0, 0, 1200, 800),
            &repaint
        ));

        assert_eq!(탭_신원(&view, left), vec![ids[1], ids[2], ids[0]]);
        assert_eq!(view.layout.panel_count(), 2);
    }

    #[test]
    fn 다른_패널_자리에_놓으면_그_자리에_끼운다() {
        let repaint = crate::ui::repaint::Repaint::noop();
        let mut source = local_panel(r"C:\a");
        source.new_tab(&repaint);
        let mut target = local_panel(r"D:\");
        target.new_tab(&repaint);
        let (mut view, left, right) = 좌우_두_패널(source, target);
        let moved = 탭_신원(&view, left)[0];
        let before = 탭_신원(&view, right);

        assert!(view.move_tab(
            left,
            0,
            TabTarget::At(right, 1),
            rect(0, 0, 1200, 800),
            &repaint
        ));

        assert_eq!(탭_신원(&view, right), vec![before[0], moved, before[1]]);
        assert_eq!(view.panels[&right].active_tab_id(), moved);
        assert_eq!(view.panels[&left].tabs().len(), 1);
    }
}
