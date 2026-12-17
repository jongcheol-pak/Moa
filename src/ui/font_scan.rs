//! 고를 수 있는 글꼴 목록을 워커 스레드에서 만든다 (FR-48).
use crate::ui::repaint::Repaint;
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

#[derive(Default)]
pub struct FontScan {
    pending: Option<Receiver<Vec<String>>>,
    ready: Option<Vec<String>>,
}

impl FontScan {
    pub fn new() -> FontScan {
        FontScan::default()
    }

    pub fn ensure_started(&mut self, text: Arc<gpui::TextSystem>, repaint: &Repaint) {
        if self.ready.is_some() || self.pending.is_some() {
            return;
        }
        let (tx, rx) = channel();
        self.pending = Some(rx);
        let repaint = repaint.clone();
        std::thread::spawn(move || {
            let faces = crate::app::fonts::hangul_face_names();
            let families = || text.all_font_names().into_iter().collect::<HashSet<_>>();
            let mut known = families();
            if let Some(unknown) = faces.iter().find(|name| !known.contains(*name)) {
                crate::ui::theme::font_installed(&text, unknown);
                known = families();
            }
            let names: Vec<String> = faces
                .into_iter()
                .filter(|name| known.contains(name))
                .filter(|name| crate::ui::theme::font_installed(&text, name))
                .collect();
            let _ = tx.send(names);
            repaint.request();
        });
    }

    /// 워커가 끝냈으면 결과를 거둔다 — 매 프레임 불러도 된다
    pub fn poll(&mut self) {
        let Some(rx) = self.pending.as_ref() else {
            return;
        };
        match rx.try_recv() {
            Ok(names) => {
                self.pending = None;
                self.ready = Some(names);
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                // 워커가 결과 없이 사라졌다 — 다시 시도할 수 있게 비워 둔다
                self.pending = None;
            }
        }
    }

    /// 준비된 목록. 아직이면 `None`(대화는 그동안 안내 문구를 보인다)
    pub fn names(&self) -> Option<&[String]> {
        self.ready.as_deref()
    }

    #[cfg(test)]
    pub fn set_ready_for_test(&mut self, names: Vec<String>) {
        self.ready = Some(names);
    }

    /// 아직 읽는 중인가 — **시험 전용**이다. 화면은 `names()`가 `None`인 것으로 충분하다
    #[cfg(test)]
    pub fn is_scanning(&self) -> bool {
        self.pending.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 처음에는_목록도_작업도_없다() {
        let scan = FontScan::new();
        assert!(scan.names().is_none());
        assert!(!scan.is_scanning());
    }

    fn wait_names(scan: &mut FontScan) -> Vec<String> {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while scan.names().is_none() && std::time::Instant::now() < deadline {
            scan.poll();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        scan.names().map(<[String]>::to_vec).unwrap_or_default()
    }

    #[test]
    fn 워커가_끝나면_목록이_준비되고_다시_그리기를_청한다() {
        let asked = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = asked.clone();
        let repaint = Repaint::new(move |_| {
            seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        });
        let text = Arc::new(crate::ui::theme::real_text_system());
        let mut scan = FontScan::new();
        scan.ensure_started(text.clone(), &repaint);
        assert!(scan.is_scanning(), "워커가 시작되지 않았다");
        scan.ensure_started(text, &repaint);
        let names = wait_names(&mut scan);
        assert!(!names.is_empty(), "쓸 수 있는 글꼴이 하나도 없다");
        assert!(!scan.is_scanning());
        assert!(asked.load(std::sync::atomic::Ordering::SeqCst) >= 1);
    }

    #[test]
    fn 목록의_모든_글꼴은_한글을_그린다() {
        let text = Arc::new(crate::ui::theme::real_text_system());
        let mut scan = FontScan::new();
        scan.ensure_started(text.clone(), &Repaint::noop());
        let names = wait_names(&mut scan);
        for name in ["맑은 고딕", "굴림", "바탕"] {
            assert!(
                names.iter().any(|n| n == name),
                "{name}이 빠졌다: {names:?}"
            );
        }
        for name in &names {
            assert!(
                crate::ui::theme::font_installed(&text, name),
                "{name}이 대체 글꼴로 풀린다"
            );
        }
        let gdi = crate::app::fonts::hangul_face_names();
        assert!(names.len() <= gdi.len());
    }

    #[test]
    fn 목록을_받은_뒤에는_다시_읽지_않는다() {
        let mut scan = FontScan::new();
        scan.ready = Some(vec!["맑은 고딕".to_owned()]);
        scan.ensure_started(
            Arc::new(crate::ui::theme::real_text_system()),
            &Repaint::noop(),
        );
        assert!(!scan.is_scanning(), "이미 목록이 있는데 다시 읽는다");
    }
}
