//! 폴더 크기 계산 (FR-71) — 하위까지 파일 크기를 더한다. 워커 스레드에서 부른다
use crate::fs::enumerate::{EnumChunk, EnumOutcome, enumerate_dir_batched};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};
use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;

/// 한 폴더를 읽는 도중 멈춤 신호를 보는 간격(항목 수)
const READ_BATCH: usize = 2000;

static SPARE_WALKERS: AtomicUsize = AtomicUsize::new(7);

struct Lease(usize);

impl Lease {
    fn take() -> Lease {
        Lease(SPARE_WALKERS.swap(0, Ordering::AcqRel))
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        SPARE_WALKERS.fetch_add(self.0, Ordering::AcqRel);
    }
}

/// `path` 아래 모든 파일 크기의 합.
///
/// 재분석 지점(정션·링크) 폴더로는 내려가지 않는다 — 탐색기 속성 창과 같은 셈이고, 정션이
/// 위 폴더를 가리키면 끝나지 않는다. 열지 못한 **하위** 폴더는 건너뛰고, 그 폴더 자체를
/// 열지 못했거나 `should_stop`이 참이 되면 `None`이다
pub fn folder_size(path: &Path, should_stop: impl Fn() -> bool + Sync) -> Option<u64> {
    measure(path, &should_stop, || {
        if crate::fs::drives::is_seek_free_path(path) {
            Lease::take()
        } else {
            Lease(0)
        }
    })
}

fn measure(
    path: &Path,
    should_stop: &(impl Fn() -> bool + Sync),
    lease: impl FnOnce() -> Lease,
) -> Option<u64> {
    let root = scan(path, should_stop)?;
    if !root.opened {
        return None;
    }
    if root.subdirs.is_empty() {
        return Some(root.total);
    }
    let walk = Walk {
        queue: Mutex::new(Queue {
            pending: root.subdirs,
            busy: 0,
        }),
        ready: Condvar::new(),
        total: AtomicU64::new(root.total),
        stopped: AtomicBool::new(false),
    };
    let lease = lease();
    std::thread::scope(|scope| {
        for _ in 0..lease.0 {
            let spawned = std::thread::Builder::new().spawn_scoped(scope, || walk.run(should_stop));
            if spawned.is_err() {
                break;
            }
        }
        walk.run(should_stop);
    });
    (!walk.stopped.load(Ordering::Relaxed)).then(|| walk.total.load(Ordering::Relaxed))
}

struct Queue {
    pending: Vec<PathBuf>,
    busy: usize,
}

struct Walk {
    queue: Mutex<Queue>,
    ready: Condvar,
    total: AtomicU64,
    stopped: AtomicBool,
}

struct StopOnPanic<'a>(&'a Walk);

impl Drop for StopOnPanic<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.0.stop();
        }
    }
}

impl Walk {
    fn run(&self, should_stop: &(impl Fn() -> bool + Sync)) {
        let _guard = StopOnPanic(self);
        while let Some(dir) = self.next() {
            let found = scan(&dir, should_stop);
            let Ok(mut queue) = self.queue.lock() else {
                self.stop();
                return;
            };
            queue.busy -= 1;
            match found {
                Some(found) => {
                    self.total.fetch_add(found.total, Ordering::Relaxed);
                    queue.pending.extend(found.subdirs);
                }
                None => self.stopped.store(true, Ordering::Relaxed),
            }
            drop(queue);
            self.ready.notify_all();
        }
    }

    fn next(&self) -> Option<PathBuf> {
        let mut queue = self.queue.lock().ok()?;
        loop {
            if self.stopped.load(Ordering::Relaxed) {
                return None;
            }
            if let Some(dir) = queue.pending.pop() {
                queue.busy += 1;
                return Some(dir);
            }
            if queue.busy == 0 {
                return None;
            }
            queue = self.ready.wait(queue).ok()?;
        }
    }

    fn stop(&self) {
        let held = self.queue.lock();
        self.stopped.store(true, Ordering::Relaxed);
        drop(held);
        self.ready.notify_all();
    }
}

#[derive(Debug, Default, PartialEq)]
struct Tally {
    total: u64,
    subdirs: Vec<PathBuf>,
    opened: bool,
}

impl Tally {
    fn add(&mut self, dir: &Path, chunk: EnumChunk) {
        let entries = match chunk {
            EnumChunk::Partial(entries) => entries,
            EnumChunk::Done(EnumOutcome::Ok(entries)) => {
                self.opened = true;
                entries
            }
            EnumChunk::Done(_) => return,
        };
        for entry in entries {
            if !entry.is_dir {
                self.total = self.total.saturating_add(entry.size);
            } else if entry.attributes & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0 {
                self.subdirs.push(dir.join(entry.name_string()));
            }
        }
    }
}

fn scan(dir: &Path, should_stop: &impl Fn() -> bool) -> Option<Tally> {
    let mut tally = Tally::default();
    let mut stopped = false;
    enumerate_dir_batched(dir, READ_BATCH, |chunk| {
        if should_stop() {
            stopped = true;
            return false;
        }
        tally.add(dir, chunk);
        true
    });
    (!stopped).then_some(tally)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("fe_dirsize_test_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn 하위_폴더까지_파일_크기를_더한다() {
        let dir = make_temp_dir("nested");
        std::fs::write(dir.join("a.bin"), vec![0u8; 100]).unwrap();
        std::fs::create_dir_all(dir.join(r"sub\deep")).unwrap();
        std::fs::write(dir.join(r"sub\b.bin"), vec![0u8; 20]).unwrap();
        std::fs::write(dir.join(r"sub\deep\c.bin"), vec![0u8; 3]).unwrap();
        assert_eq!(folder_size(&dir, || false), Some(123));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn 빈_폴더는_0이다() {
        let dir = make_temp_dir("empty");
        assert_eq!(folder_size(&dir, || false), Some(0));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn 멈추라면_값이_없다() {
        let dir = make_temp_dir("stop");
        std::fs::write(dir.join("a.bin"), b"x").unwrap();
        assert_eq!(folder_size(&dir, || true), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn 여러_하위_폴더를_나눠_읽어도_합이_같다() {
        let dir = make_temp_dir("wide");
        for n in 0..40u8 {
            let sub = dir.join(format!("d{n}")).join("in");
            std::fs::create_dir_all(&sub).unwrap();
            std::fs::write(sub.join("f.bin"), vec![0u8; usize::from(n) + 1]).unwrap();
        }
        assert_eq!(measure(&dir, &|| false, Lease::take), Some((1..=40).sum()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn 하위_폴더를_읽는_중에_멈추라면_값이_없다() {
        let dir = make_temp_dir("stop-deep");
        for n in 0..20 {
            std::fs::create_dir_all(dir.join(format!("d{n}"))).unwrap();
        }
        let calls = std::sync::atomic::AtomicUsize::new(0);
        let stop_after_root = || calls.fetch_add(1, Ordering::Relaxed) >= 1;
        assert_eq!(measure(&dir, &stop_after_root, Lease::take), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn entry(name: &str, is_dir: bool, size: u64) -> crate::fs::enumerate::FileEntry {
        let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
        crate::fs::enumerate::FileEntry {
            name: name.into(),
            is_dir,
            size,
            modified: 0,
            attributes: 0,
            location: None,
        }
    }

    #[test]
    fn 하위_폴더를_읽다_실패해도_이미_읽은_몫은_센다() {
        let dir = Path::new(r"C:\x");
        let mut tally = Tally::default();
        tally.add(
            dir,
            EnumChunk::Partial(vec![entry("a.bin", false, 5), entry("sub", true, 0)]),
        );
        tally.add(dir, EnumChunk::Done(EnumOutcome::Error { network: false }));
        assert_eq!(
            tally,
            Tally {
                total: 5,
                subdirs: vec![dir.join("sub")],
                opened: false,
            }
        );
    }

    #[test]
    fn 탐색_스레드가_패닉해도_멈춰_서지_않는다() {
        let dir = make_temp_dir("panic");
        for n in 0..40 {
            std::fs::create_dir_all(dir.join(format!("d{n}")).join("in")).unwrap();
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let target = dir.clone();
        std::thread::spawn(move || {
            let calls = AtomicUsize::new(0);
            let stop = || {
                assert_ne!(calls.fetch_add(1, Ordering::Relaxed), 5, "탐색 중 패닉");
                false
            };
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                measure(&target, &stop, Lease::take)
            }));
            let _ = tx.send(outcome.is_err());
        });
        let panicked = rx.recv_timeout(std::time::Duration::from_secs(30));
        assert_eq!(panicked, Ok(true));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn 없는_폴더는_값이_없다() {
        let dir = make_temp_dir("ghost").join("없는폴더");
        assert_eq!(folder_size(&dir, || false), None);
    }
}
