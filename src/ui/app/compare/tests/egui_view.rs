use super::*;
use crate::app::layout::{Rect as LayoutRect, SplitDir, SplitPlace};
use eframe::egui;

pub(super) struct Fixture {
    view: WorkspaceView,
    left: PanelId,
    right: PanelId,
    ctx: egui::Context,
    icons: IconCache,
    cache: DirCache,
    root: PathBuf,
}

impl Fixture {
    /// 왼쪽: same·diff(3바이트)·left-only · 오른쪽: same·diff(5바이트)
    fn new(tag: &str) -> Fixture {
        let left_dir = folder(
            tag,
            "L",
            &[
                ("same.txt", "x"),
                ("diff.txt", "abc"),
                ("left-only.txt", "l"),
            ],
        );
        let right_dir = folder(tag, "R", &[("same.txt", "x"), ("diff.txt", "abcde")]);
        // 같은 파일의 수정일이 2초 안이 되게 맞춘다 — 만든 차례로 몇 밀리초 갈린다
        let at = std::fs::metadata(left_dir.join("same.txt"))
            .and_then(|meta| meta.modified())
            .expect("시각");
        std::fs::File::options()
            .write(true)
            .open(right_dir.join("same.txt"))
            .and_then(|file| file.set_modified(at))
            .expect("시각 맞추기");
        let mut view = WorkspaceView::new(left_dir.clone());
        let left = view.active;
        let right = view
            .layout
            .split(
                left,
                SplitDir::Horizontal,
                SplitPlace::After,
                LayoutRect {
                    x: 0,
                    y: 0,
                    w: 1200,
                    h: 800,
                },
            )
            .expect("분할");
        view.panels.insert(right, PanelState::new(right_dir));
        let mut fixture = Fixture {
            view,
            left,
            right,
            ctx: egui::Context::default(),
            icons: IconCache::new(),
            cache: DirCache::new(),
            root: left_dir.parent().expect("뿌리").to_path_buf(),
        };
        fixture.settle_panels();
        fixture
    }

    /// 두 패널의 열거가 끝날 때까지 돌린다 — 비교 답은 거두지 않는다
    fn settle_panels(&mut self) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            for panel in self.view.panels.values_mut() {
                panel.poll(
                    &crate::ui::egui_view::repaint_of(&self.ctx),
                    &mut self.icons,
                    &mut self.cache,
                );
            }
            if self.view.panels.values().all(|panel| !panel.is_loading()) {
                return;
            }
            assert!(std::time::Instant::now() < deadline, "열거가 끝나지 않았다");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    /// 비교 답이 와서 표시가 설 때까지(또는 거둬질 때까지) `sync_compare`를 돌린다
    fn sync_until(&mut self, want_marks: bool) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            self.view.sync_compare(&self.ctx);
            let has = self.view.panels[&self.left].compare_counts().is_some();
            if has == want_marks {
                return;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "비교 답이 오지 않았다"
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    fn counts(&self, id: PanelId) -> Option<(usize, usize)> {
        self.view.panels[&id].compare_counts()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[test]
pub(super) fn 비교를_켜면_두_목록에_표시가_선다() {
    let mut f = Fixture::new("on");
    f.view.start_compare(f.left, f.right);
    f.sync_until(true);
    // 왼쪽: left-only(한쪽에만) · diff(다름) / 오른쪽: diff(다름)
    assert_eq!(f.counts(f.left), Some((1, 1)));
    assert_eq!(f.counts(f.right), Some((0, 1)));
    assert_eq!(f.view.compare_pair(), Some((f.left, f.right)));
}

#[test]
pub(super) fn 폴더를_옮기면_다시_비교한다() {
    let mut f = Fixture::new("move");
    f.view.start_compare(f.left, f.right);
    f.sync_until(true);
    // 오른쪽을 왼쪽과 같은 폴더로 옮기면 차이가 없다
    let left_dir = f.view.panels[&f.left].dir().to_path_buf();
    f.view
        .panels
        .get_mut(&f.right)
        .unwrap()
        .navigate_to(left_dir, &crate::ui::egui_view::repaint_of(&f.ctx));
    f.settle_panels();
    f.view.sync_compare(&f.ctx);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while f.counts(f.left) != Some((0, 0)) {
        assert!(std::time::Instant::now() < deadline, "다시 견주지 않았다");
        std::thread::sleep(std::time::Duration::from_millis(5));
        f.view.sync_compare(&f.ctx);
    }
    assert_eq!(f.counts(f.right), Some((0, 0)));
}

#[test]
pub(super) fn 다시_누르면_비교가_꺼진다() {
    let mut f = Fixture::new("off");
    f.view.start_compare(f.left, f.right);
    f.sync_until(true);
    f.view.stop_compare();
    assert_eq!(f.view.compare_pair(), None);
    assert_eq!(f.counts(f.left), None);
    assert_eq!(f.counts(f.right), None);
}

#[test]
pub(super) fn 한쪽이_원격이면_표시를_거둔다() {
    let mut f = Fixture::new("remote");
    f.view.start_compare(f.left, f.right);
    f.sync_until(true);
    f.view
        .panels
        .get_mut(&f.right)
        .unwrap()
        .open_remote_tab(SiteId(1), RemotePath::new("/pub"));
    f.view.sync_compare(&f.ctx);
    assert_eq!(f.counts(f.left), None, "원격 탭과 견준 표시가 남았다");
    assert_eq!(
        f.view.compare_pair(),
        Some((f.left, f.right)),
        "짝은 남는다"
    );
}

#[test]
pub(super) fn 짝_패널이_닫히면_비교가_꺼진다() {
    let mut f = Fixture::new("closed");
    f.view.start_compare(f.left, f.right);
    f.sync_until(true);
    f.view.panels.remove(&f.right);
    f.view.sync_compare(&f.ctx);
    assert_eq!(f.view.compare_pair(), None);
    assert_eq!(f.counts(f.left), None);
}

#[test]
pub(super) fn 판이_그대로면_다시_견주지_않는다() {
    let mut f = Fixture::new("same_version");
    f.view.start_compare(f.left, f.right);
    f.sync_until(true);
    for _ in 0..5 {
        f.view.sync_compare(&f.ctx);
    }
    assert_eq!(f.view.compare.as_ref().map(|pair| pair.spawned), Some(1));
}

#[test]
pub(super) fn 읽는_중이면_표시를_거둔다() {
    let mut f = Fixture::new("loading");
    f.view.start_compare(f.left, f.right);
    f.sync_until(true);
    f.view
        .panels
        .get_mut(&f.left)
        .unwrap()
        .refresh(&crate::ui::egui_view::repaint_of(&f.ctx));
    f.view.sync_compare(&f.ctx);
    assert_eq!(f.counts(f.left), None, "읽는 동안 옛 결과를 칠했다");
}

#[test]
pub(super) fn 늦게_온_비교_답은_버린다() {
    let mut f = Fixture::new("stale");
    f.view.start_compare(f.left, f.right);
    // 첫 판을 맡겨 두고 답을 거두기 전에 오른쪽을 왼쪽과 같은 폴더로 옮긴다
    f.view.sync_compare(&f.ctx);
    let left_dir: &Path = f.view.panels[&f.left].dir();
    let left_dir = left_dir.to_path_buf();
    f.view
        .panels
        .get_mut(&f.right)
        .unwrap()
        .navigate_to(left_dir, &crate::ui::egui_view::repaint_of(&f.ctx));
    f.settle_panels();
    std::thread::sleep(std::time::Duration::from_millis(50));
    // 첫 판의 답(차이 있음)은 버리고, 새 판의 답(차이 없음)만 선다
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        f.view.sync_compare(&f.ctx);
        if let Some(counts) = f.counts(f.left) {
            assert_eq!(counts, (0, 0), "옛 판의 답을 칠했다");
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "새 판의 답이 오지 않았다"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}
