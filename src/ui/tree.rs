//! 폴더 트리 — 계층 표시와 지연 확장 (FR-9).
//!
//! 드라이브 루트만 미리 나열하고, 노드를 **처음 펼칠 때** 그 폴더의 하위 1단계만
//! 워커 스레드로 열거한다 (part2 D5 — UI 무정지). egui `CollapsingHeader`의 본문 클로저는
//! 접힌 상태에서 호출되지 않으므로, 그 클로저가 곧 "처음 펼쳐진 순간"의 신호가 된다.
//!
//! 목록과의 동기화는 단방향이다 — 트리에서 폴더를 고르면 목록이 이동하지만,
//! 목록이 이동해도 트리를 펼치지 않는다 (D6).
//!
//! **로컬과 원격이 같은 트리를 쓴다**(T24) — 다른 것은 "무엇을 뿌리로 삼고 하위를 어디서
//! 읽는가"뿐이라, 화면 코드를 두 벌로 두면 들여쓰기·선택 강조·`읽는 중…` 같은 것이 곧
//! 어긋난다. 로컬은 이 모듈이 워커 스레드로 직접 읽고, 원격은 **읽어 달라는 요청을 값으로
//! 올려보낸다**(연결을 아는 것은 앱이다 — `remote::tree_cache`가 받아 둔다).
use crate::app::favorites::{FavoriteAction, FavoriteEntry};
use crate::fs::drives::DriveRow;
use crate::fs::enumerate::{EnumOutcome, FileEntry, enumerate_dir};
use crate::fs::icons::IconCache;
use crate::panel::file_list::{ListRow, SortKey, compare_entries};
use crate::remote::connection::ConnectionId;
use crate::remote::tree_cache::{TreeCache, TreeNode};
use crate::remote::types::RemotePath;
use crate::ui::theme;
use crate::ui::widgets;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use windows::Win32::UI::Controls::HIMAGELIST;

/// 트리 고정 폭.
/// 폭 조절은 요구에 없다(FR-9는 표시 토글까지)
pub const TREE_WIDTH: f32 = 200.0;

/// 즐겨찾기 제목 글자 크기 — 항목보다 작고 흐리다(묶음 이름이지 항목이 아니다)
const FAVORITES_TITLE_PX: f32 = 11.0;

/// 트리 줄의 아이콘 한 변 — 목록의 작은 아이콘과 같은 16px (탐색기와 같은 눈높이)
const ROW_ICON: f32 = 16.0;
/// 아이콘과 글자 사이
const ROW_ICON_GAP: f32 = 4.0;

/// 이 트리가 보여 주는 것 (T24).
///
/// 원격일 때 하위 목록은 **앱이 가진 캐시**에서 읽는다 — 트리는 연결을 모르고, 캐시를
/// 채우는 것도 앱이다(트리는 "이 폴더를 읽어 달라"고 청하기만 한다)
pub enum TreeSource<'a> {
    Local,
    Remote {
        conn: ConnectionId,
        /// 트리의 뿌리 — 지금 보고 있는 원격 경로를 부모로 거슬러 올라간 최상단이다.
        /// 루트가 `/`가 아닌 서버도 있어 `/`로 못 박지 않는다 (plan Edge Case)
        root: RemotePath,
        cache: &'a TreeCache,
    },
}

/// 트리에서 고른 폴더 — 이동은 호출부(패널)가 한다
#[derive(Debug, Clone, PartialEq)]
pub enum TreeChoice {
    Local(PathBuf),
    Remote(RemotePath),
}

/// 하위를 읽어 달라는 청 (plan 신규 심볼 `TreeRequest`).
///
/// 로컬도 값으로 올려보낸다 — 실행은 패널이 곧바로 `start_local_load`로 되돌려주지만,
/// "펼침 → 요청"이라는 흐름이 두 소스에서 같은 모양이라야 한쪽만 고쳐지는 일이 없다
#[derive(Debug, Clone, PartialEq)]
pub enum TreeRequest {
    Local(PathBuf),
    Remote {
        conn: ConnectionId,
        path: RemotePath,
    },
}

/// 이번 프레임에 트리가 낸 것
#[derive(Debug, Default)]
pub struct TreeOutcome {
    pub chosen: Option<TreeChoice>,
    /// 이번 프레임에 처음 펼쳐진 폴더들 — 보통 0~1개다
    pub requests: Vec<TreeRequest>,
    /// 우클릭 메뉴에서 고른 즐겨찾기 조작 (FR-56) — 실제로 목록을 바꾸는 것은 앱이다.
    /// 트리가 직접 고치지 않는 이유는 `chosen`과 같다 — 그리는 도중에 상태를 바꾸면
    /// 같은 프레임의 다른 패널이 옛 목록을 보게 된다
    pub favorite: Option<FavoriteAction>,
}

/// 트리 우클릭 메뉴가 다루는 줄 — 어디서 열렸는지에 따라 메뉴 항목이 갈린다
#[derive(Debug, Clone, PartialEq, Eq)]
enum MenuTarget {
    /// 드라이브·하위 폴더 줄 — `즐겨찾기`가 뜬다(이미 담긴 폴더면 비활성)
    Node(PathBuf),
    /// 즐겨찾기 줄 — `해제`가 뜬다. 여기에 `즐겨찾기`를 함께 두지 않는 이유는
    /// 이미 담겨 있다는 것이 그 자리 자체로 자명하기 때문이다
    Favorite(PathBuf),
}

/// 트리 메뉴 폭 — 원격 목록 메뉴와 같은 값으로 맞춘다.
/// 한 줄의 높이·여백·모서리는 여기서 정하지 않는다(`theme::MENU_ITEM_*`) —
/// 줄 그리기 자체를 `widgets::menu_row`가 맡는다
const MENU_WIDTH: f32 = 180.0;

/// 노드의 하위 폴더 상태. 열거 실패(접근 거부·삭제)도 빈 `Loaded`로 수렴한다 —
/// 트리에서 사용자에게 알릴 것이 없고, 화살표만 사라지면 충분하다
enum Node {
    /// 워커가 열거 중
    Loading,
    /// 하위 폴더 목록 (이름 자연 정렬).
    /// `Rc`인 이유: 그리기 중 자식을 순회하면서 자기 자신을 재귀 호출해야 해
    /// 매 프레임 목록을 복제하는 대신 참조만 늘린다
    Loaded(Rc<Vec<PathBuf>>),
}

/// 패널 하나가 소유하는 폴더 트리.
///
/// 확장 상태(열림/닫힘)는 egui가 위젯 id로 보관하고, 이 구조체는 **무엇을 읽었는지**만 갖는다
pub struct FolderTreeView {
    /// 펼친 적이 있는 폴더의 하위 목록. 한 번 읽으면 다시 읽지 않는다
    nodes: HashMap<PathBuf, Node>,
    /// 트리에서 마지막으로 고른 폴더 — 강조 표시용. 원격 트리도 이 자리를 쓴다
    selected: Option<TreeChoice>,
    tx: Sender<(PathBuf, Vec<PathBuf>)>,
    rx: Receiver<(PathBuf, Vec<PathBuf>)>,
    /// 우클릭 메뉴가 열린 자리와 그 대상 — `None`이면 닫혀 있다 (FR-56).
    ///
    /// **트리를 감출 때 패널이 `close_menu`로 비운다** — 트리가 그려지지 않는 프레임에는
    /// 이 안의 어떤 코드도 돌지 않아 스스로 닫을 수 없기 때문이다
    menu_at: Option<(crate::ui::geom::Point, MenuTarget)>,
    /// 메뉴를 **이번 프레임에 막 열었는가** — 그 프레임의 닫기 판정을 건너뛰는 데 쓴다.
    ///
    /// 메뉴는 우클릭을 받은 **그 프레임에** 그려지는데 그 프레임의 `any_click()`은 방금 그
    /// 우클릭이다. 그대로 판정하면 **자기를 연 클릭을 바깥 클릭으로 세어** 열리자마자 닫힌다
    /// (2026-08-17 사용자 보고 — 화면 가장자리라 메뉴가 안으로 당겨져 클릭 자리를 품지 못할 때 드러났다).
    /// 원격 목록 메뉴가 멀쩡한 것은 그쪽이 그리기가 끝난 뒤 자리를 세워 **다음 프레임부터** 그리기 때문이다
    menu_opened_this_frame: bool,
    /// 숨김 속성 폴더를 보일지 (FR-13) — 목록과 같은 값을 받는다.
    ///
    /// 트리만 따로 두면 같은 창에서 목록의 숨긴 폴더는 사라지는데 트리에는 남아,
    /// 설정이 반만 듣는 것처럼 보인다
    show_hidden: bool,
    /// 시스템 속성 폴더를 보일지 (FR-13) — 기본값을 `AppSettings`와 같이 `false`로 둔다
    /// (어긋나면 첫 프레임마다 하위 목록을 통째로 버리고 다시 읽는다)
    show_system: bool,
    /// 줄마다 쓸 셸 아이콘 인덱스 — **보이는 줄만** 조회하고 그 결과를 여기 담는다.
    ///
    /// `IconCache`도 경로별로 캐시하지만 그쪽은 프로세스 전체가 함께 쓰는 자리라,
    /// 트리가 매 프레임 다시 묻지 않으려면 이 맵이 먼저 답해야 한다
    icon_indices: HashMap<PathBuf, i32>,
    expanded: std::collections::HashSet<PathBuf>,
}

impl Default for FolderTreeView {
    fn default() -> FolderTreeView {
        FolderTreeView::new()
    }
}

impl FolderTreeView {
    pub fn new() -> FolderTreeView {
        let (tx, rx) = channel();
        FolderTreeView {
            icon_indices: HashMap::new(),
            expanded: std::collections::HashSet::new(),
            nodes: HashMap::new(),
            selected: None,
            menu_at: None,
            menu_opened_this_frame: false,
            tx,
            rx,
            show_hidden: true,
            show_system: false,
        }
    }

    /// 숨김·시스템 폴더 표시 여부를 받는다 (FR-13). **어느 한쪽이라도 바뀌었으면 `true`**.
    ///
    /// 바뀌면 읽어 둔 하위 목록을 **통째로 버린다** — 항목마다 속성을 쥐고 있지 않아
    /// 걸러진 것을 되돌릴 수 없다(목록이 폴더를 다시 읽는 것과 같은 이유). 펼침 상태도
    /// 함께 풀리지만, 설정을 바꾸는 일이 드물어 다시 읽는 편이 단순하다
    pub fn set_hidden_rules(&mut self, show_hidden: bool, show_system: bool) -> bool {
        if self.show_hidden == show_hidden && self.show_system == show_system {
            return false;
        }
        self.show_hidden = show_hidden;
        self.show_system = show_system;
        self.nodes.clear();
        true
    }

    /// 우클릭 메뉴를 닫는다 — **트리를 감출 때 패널이 부른다**.
    ///
    /// 트리가 그려지지 않는 프레임에는 `show`가 통째로 건너뛰어져 스스로 닫을 수 없다.
    /// 비우지 않으면 트리를 다시 켤 때 옛 메뉴가 그대로 떠 있다
    pub fn close_menu(&mut self) {
        self.menu_at = None;
        self.menu_opened_this_frame = false;
    }

    pub(crate) fn toggle_local(&mut self, path: &Path, wake: crate::fs::file_op::Wake) {
        if self.expanded.remove(path) {
            return;
        }
        self.expanded.insert(path.to_path_buf());
        if !self.nodes.contains_key(path) {
            self.load_children(path.to_path_buf(), wake);
        }
    }

    pub(crate) fn is_expanded(&self, path: &Path) -> bool {
        self.expanded.contains(path)
    }

    pub(crate) fn loaded_children(&self, path: &Path) -> Option<Rc<Vec<PathBuf>>> {
        match self.nodes.get(path) {
            Some(Node::Loaded(children)) => Some(children.clone()),
            Some(Node::Loading) | None => None,
        }
    }

    pub(crate) fn poll_loads(&mut self) {
        self.poll();
    }

    pub(crate) fn choose_local(&mut self, path: &Path) {
        self.selected = Some(TreeChoice::Local(path.to_path_buf()));
    }

    pub(crate) fn is_chosen(&self, path: &Path) -> bool {
        matches!(&self.selected, Some(TreeChoice::Local(chosen)) if chosen == path)
    }

    fn load_children(&mut self, path: PathBuf, wake: crate::fs::file_op::Wake) {
        self.nodes.insert(path.clone(), Node::Loading);
        let tx = self.tx.clone();
        let show_hidden = self.show_hidden;
        let show_system = self.show_system;
        std::thread::spawn(move || {
            let children = match enumerate_dir(&path) {
                EnumOutcome::Ok(entries) => child_dirs(&path, entries, show_hidden, show_system),
                _ => Vec::new(),
            };
            let _ = tx.send((path, children));
            wake();
        });
    }

    /// 이 경로에 쓸 셸 아이콘 인덱스 — 한 번 물으면 담아 두고 다시 묻지 않는다
    fn icon_for(&mut self, path: &Path, icons: &mut IconCache) -> i32 {
        if let Some(idx) = self.icon_indices.get(path) {
            return *idx;
        }
        let idx = icons.icon_index_for_path(&path.to_string_lossy());
        self.icon_indices.insert(path.to_path_buf(), idx);
        idx
    }

    /// 워커가 끝낸 열거 결과를 모두 반영한다
    fn poll(&mut self) {
        loop {
            match self.rx.try_recv() {
                Ok((path, children)) => {
                    self.nodes.insert(path, Node::Loaded(Rc::new(children)));
                }
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => return,
            }
        }
    }

    fn select(&mut self, choice: TreeChoice, outcome: &mut TreeOutcome) {
        self.selected = Some(choice.clone());
        outcome.chosen = Some(choice);
    }
}

/// 원격 트리가 내려갈 수 있는 최대 깊이.
///
/// **끊지 않으면 순환 심볼릭 링크에서 끝없이 깊어진다**(plan Edge Case) — 서버 쪽 링크는
/// 목록만으로는 순환인지 알 수 없어(가리키는 곳을 따라가 봐야 안다) 깊이로 끊는다.
/// 훑기(`ConnCommand::ListTree`)가 쓰는 상한과 같은 자리의 판단이다
const MAX_TREE_DEPTH: usize = 40;

/// 이 깊이에서 더 내려가도 되는가 (plan Edge Case — 심볼릭 링크 순환)
fn can_expand(depth: usize) -> bool {
    depth < MAX_TREE_DEPTH
}

/// 이 폴더의 하위를 서버에 청해야 하는가 — 캐시가 아무것도 모를 때만이다.
///
/// 그리기에서 떼어 둔 이유는 **판정만 따로 시험하기 위해서**다 (egui의 접힘 상태는
/// 위젯 id에 묶여 있어 시험이 원하는 노드를 펼쳐 둘 수 없다)
fn needs_children(cache: &TreeCache, conn: ConnectionId, path: &RemotePath) -> bool {
    cache.node(conn, path).is_none()
}

/// 원격 노드에 보일 이름 — 뿌리(`/`)는 이름이 없어 경로 자체를 쓴다
fn remote_display_name(path: &RemotePath) -> String {
    path.file_name()
        .map(str::to_owned)
        .unwrap_or_else(|| path.as_str().to_owned())
}

/// 열거 결과에서 하위 폴더만 골라 이름 자연 정렬로 돌려준다.
/// 정렬은 목록과 같은 규칙을 쓴다 — 종류 인자는 이름 정렬에서 쓰이지 않아 빈 문자열을 넘긴다
fn child_dirs(
    parent: &Path,
    mut entries: Vec<FileEntry>,
    show_hidden: bool,
    show_system: bool,
) -> Vec<PathBuf> {
    // 속성마다 대응하는 설정을 본다 — 목록과 같은 규칙이다(`FileListView::shows`)
    entries
        .retain(|e| e.is_dir && (show_hidden || !e.is_hidden()) && (show_system || !e.is_system()));
    entries.sort_by(|a, b| compare_entries(a, "", b, "", SortKey::Name));
    entries
        .iter()
        .map(|e| parent.join(e.name_string()))
        .collect()
}

/// 원격 노드를 그리는 동안 **재귀 내내 바뀌지 않는 것들**.
///
/// `RowCtx`에 얹지 않는 이유는 그쪽을 로컬 경로도 쓰기 때문이다 — 원격 전용 필드를 더하면
/// 로컬 호출마다 채울 것이 없는 자리가 생긴다
#[derive(Clone, Copy)]
struct RemoteRowCtx<'a> {
    conn: ConnectionId,
    cache: &'a TreeCache,
    /// 원격은 서버 아이콘을 얻을 수 없어 모든 줄이 같은 폴더 아이콘을 쓴다
    folder: i32,
}

/// 트리 줄 하나 — 아이콘과 라벨을 나란히 그리고 그 줄 전체의 반응을 돌려준다.
///
/// 아이콘을 `selectable_label` **밖에** 두면 강조 배경이 라벨에만 깔려 탐색기와 달라 보인다.
/// 그래서 줄 전체를 한 번에 잡고(`allocate_at_least`) 배경·아이콘·글자를 직접 그린다
/// 줄 하나의 표시·조작 성질.
///
/// **불리언을 인자로 늘어놓지 않는다** — 넷이 되면 호출부에서 자리가 뒤바뀌어도
/// 컴파일이 통과해 화면에서야 드러난다
#[derive(Clone, Copy, Default)]
struct RowLook {
    selected: bool,
    /// 연결 끊김 배지를 아이콘 자리에 겹친다 (FR-9)
    offline: bool,
    /// 글자를 흐리게 — 지금 갈 수 없는 줄이다 (FR-56의 사라진 즐겨찾기)
    dimmed: bool,
    /// 끌어서 차례를 바꿀 수 있는 줄인가 (FR-56).
    ///
    /// **이 줄만 드래그를 감지한다** — 폴더·드라이브 줄까지 함께 감지하게 하면 살짝
    /// 흔들린 클릭이 이동으로 처리되지 않는 회귀가 그 줄들에도 번진다
    draggable: bool,
}

/// 화면 자리를 **사용자 항목 자리**로 옮긴다 — 기본 두 줄이 앞에 서 있어 둘이 어긋난다.
/// 기본 줄이면 `None`이다(끌 수 없는 줄이라 옮길 자리도 없다)
fn user_index(favorites: &[FavoriteEntry], row: usize) -> Option<usize> {
    if !favorites.get(row)?.removable {
        return None;
    }
    Some(
        favorites[..row]
            .iter()
            .filter(|entry| entry.removable)
            .count(),
    )
}

/// 배지 지름 — 아이콘 한 변에 대한 비율.
///
/// 탐색기 스크린샷 실측: 배지 높이 10px ÷ 아이콘 높이 18px. 그 상자는 23×18로 정사각이
/// 아니었는데(드라이브 아이콘이 가로로 넓다) 우리 `icon_rect`는 16×16이라 **세로 축**을 썼다
const BADGE_RATIO: f32 = 0.55;
/// X 선 굵기 — 배지 지름에 대한 비율. 배지가 9px 남짓이라 스크린샷에서 정밀히 잴 수 없어
/// 어림한 값이다(화면 확인으로 판정한다)
const BADGE_STROKE_RATIO: f32 = 0.15;
/// X가 차지하는 **사각 영역의 한 변** — 배지 지름에 대한 비율(중심에서 양쪽 절반씩).
/// 대각선 하나의 실제 길이는 이 값의 √2배다. 원 안쪽에 여백이 남는다
const BADGE_MARK_RATIO: f32 = 0.5;

/// 트리에 보일 이름 — 드라이브 루트는 이름이 없어 경로 자체(`C:\`)를 쓴다
pub(crate) fn display_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remote::types::RemoteEntry;

    /// 시험용 드라이브 줄 — 아이콘 인덱스는 셸이 준 실값을 쓴다(화면과 같은 값으로 그린다)
    fn offline_drive(icons: &mut IconCache) -> DriveRow {
        offline_drive_with_icon(icons.icon_index_for_path(r"C:\"))
    }

    /// 아이콘 인덱스를 손으로 지정한 시험용 드라이브 줄 — **없는 인덱스**를 주어
    /// 텍스처 변환이 실패하는 상황을 만드는 데 쓴다
    fn offline_drive_with_icon(icon: i32) -> DriveRow {
        DriveRow {
            path: PathBuf::from(r"C:\"),
            label: "드라이브".to_owned(),
            icon,
            network: true,
            offline: true,
        }
    }

    /// 즐겨찾기 한 줄 — 화면 자리 계산만 보는 시험이 쓴다
    fn 즐겨찾기(path: &str, removable: bool) -> FavoriteEntry {
        FavoriteEntry {
            path: PathBuf::from(path),
            label: None,
            removable,
            missing: false,
        }
    }

    #[test]
    fn 화면_자리를_사용자_항목_자리로_옮긴다() {
        // FR-56 — 기본 두 줄이 앞에 서 있어 화면 자리와 저장 자리가 어긋난다
        let favorites = [
            즐겨찾기(r"C:\Desktop", false),
            즐겨찾기(r"C:\Downloads", false),
            즐겨찾기(r"D:\하나", true),
            즐겨찾기(r"D:\둘", true),
        ];
        assert_eq!(user_index(&favorites, 0), None, "기본 줄은 끌 수 없다");
        assert_eq!(user_index(&favorites, 1), None);
        assert_eq!(user_index(&favorites, 2), Some(0));
        assert_eq!(user_index(&favorites, 3), Some(1));
        assert_eq!(user_index(&favorites, 9), None, "없는 줄");
    }

    fn entry(name: &str, is_dir: bool) -> FileEntry {
        let mut n: Vec<u16> = name.encode_utf16().collect();
        n.push(0);
        FileEntry {
            name: n.into(),
            is_dir,
            size: 0,
            modified: 0,
            attributes: 0,
            location: None,
        }
    }

    #[test]
    fn 하위_폴더만_남기고_파일은_거른다() {
        let entries = vec![
            entry("문서.txt", false),
            entry("사진", true),
            entry("설치.exe", false),
        ];
        let children = child_dirs(Path::new(r"C:\Users"), entries, true, true);
        assert_eq!(children, vec![PathBuf::from(r"C:\Users\사진")]);
    }

    #[test]
    fn 하위_폴더는_자연_정렬된다() {
        // "폴더10"이 "폴더2"보다 뒤에 와야 한다 (사전식이면 앞에 온다)
        let entries = vec![entry("폴더10", true), entry("폴더2", true)];
        let children = child_dirs(Path::new(r"D:\"), entries, true, true);
        assert_eq!(
            children,
            vec![PathBuf::from(r"D:\폴더2"), PathBuf::from(r"D:\폴더10")]
        );
    }

    #[test]
    fn 트리도_숨김과_시스템을_각자의_토글로_거른다() {
        // 목록에서만 사라지면 같은 창의 두 곳이 다르게 보인다 (FR-13)
        use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_SYSTEM};
        let mut 숨김 = entry("숨긴폴더", true);
        숨김.attributes = FILE_ATTRIBUTE_HIDDEN.0;
        let mut 시스템 = entry("System Volume Information", true);
        시스템.attributes = FILE_ATTRIBUTE_SYSTEM.0;
        let 항목 = || vec![entry("보통", true), 숨김.clone(), 시스템.clone()];

        let 켬 = child_dirs(Path::new(r"D:\"), 항목(), true, true);
        assert_eq!(켬.len(), 3, "둘 다 켜져 있으면 전부 보여야 한다");

        // 시스템 폴더는 **시스템 토글로** 판정된다 — 숨김 토글에 묶여 있으면 안 된다
        assert_eq!(
            child_dirs(Path::new(r"D:\"), 항목(), true, false),
            vec![PathBuf::from(r"D:\보통"), PathBuf::from(r"D:\숨긴폴더")]
        );
        assert_eq!(
            child_dirs(Path::new(r"D:\"), 항목(), false, true),
            vec![
                PathBuf::from(r"D:\System Volume Information"),
                PathBuf::from(r"D:\보통")
            ]
        );
        assert_eq!(
            child_dirs(Path::new(r"D:\"), 항목(), false, false),
            vec![PathBuf::from(r"D:\보통")]
        );
    }

    #[test]
    fn 트리_설정이_바뀌면_읽어_둔_하위를_버린다() {
        let mut tree = FolderTreeView::new();
        assert!(
            !tree.set_hidden_rules(true, false),
            "기본값과 같은데 바뀌었다고 한다"
        );

        // 숨김만 바뀌어도 캐시를 버린다
        tree.nodes
            .insert(PathBuf::from(r"D:\"), Node::Loaded(Rc::new(Vec::new())));
        assert!(
            tree.set_hidden_rules(false, false),
            "숨김이 바뀌었는데 알리지 않았다"
        );
        assert!(
            tree.nodes.is_empty(),
            "걸러진 것을 되돌릴 수 없는데 캐시가 남았다"
        );

        // 시스템만 바뀌어도 마찬가지다 — 한쪽만 보면 그 토글이 트리에 듣지 않는다
        tree.nodes
            .insert(PathBuf::from(r"D:\"), Node::Loaded(Rc::new(Vec::new())));
        assert!(
            tree.set_hidden_rules(false, true),
            "시스템이 바뀌었는데 알리지 않았다"
        );
        assert!(tree.nodes.is_empty(), "시스템 토글에는 캐시가 남았다");
    }

    #[test]
    fn 표시_이름은_폴더명이고_드라이브는_경로다() {
        assert_eq!(display_name(Path::new(r"C:\Users\jongc")), "jongc");
        assert_eq!(display_name(Path::new(r"C:\")), r"C:\");
    }

    #[test]
    fn 원격_노드_이름은_마지막_조각이고_뿌리는_경로다() {
        assert_eq!(remote_display_name(&RemotePath::new("/var/www")), "www");
        assert_eq!(remote_display_name(&RemotePath::new("/")), "/");
    }

    #[test]
    fn 형제_노드가_함께_펼쳐지면_각자_조회를_청한다() {
        // quality 리뷰 M1 — 한 프레임에 여럿이 펼쳐지면 요청도 여럿이다. 하나로 압착하면
        // 나머지가 그 프레임에서 버려져 노드마다 프레임이 하나씩 밀린다.
        // (egui의 접힘 상태는 위젯 id에 묶여 있어 시험이 임의 노드를 펼칠 수 없다 —
        //  그래서 그리기에서 떼어 둔 판정을 직접 확인한다)
        let mut cache = TreeCache::new();
        let conn = ConnectionId(1);
        let siblings = [RemotePath::new("/var"), RemotePath::new("/etc")];
        for path in &siblings {
            assert!(needs_children(&cache, conn, path), "{path:?}");
        }
        // 청하기 시작한 것은 다시 청하지 않는다
        cache.begin(conn, &siblings[0]);
        assert!(!needs_children(&cache, conn, &siblings[0]));
        assert!(
            needs_children(&cache, conn, &siblings[1]),
            "형제가 함께 막혔다"
        );
    }

    #[test]
    fn 상한까지_내려가면_더_펼치지_않는다() {
        // plan Edge Case — 순환 심볼릭 링크는 목록만으로 알 수 없어 깊이로 끊는다
        assert!(can_expand(0));
        assert!(can_expand(MAX_TREE_DEPTH - 1));
        assert!(!can_expand(MAX_TREE_DEPTH));
        assert!(!can_expand(MAX_TREE_DEPTH + 1));
    }
}
