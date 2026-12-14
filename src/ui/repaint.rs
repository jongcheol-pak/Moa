use crate::fs::file_op::Wake;
use std::sync::Arc;
use std::time::Duration;

type Request = Arc<dyn Fn(Option<Duration>) + Send + Sync>;

#[derive(Clone)]
pub struct Repaint(Request);

impl Repaint {
    pub fn new(request: impl Fn(Option<Duration>) + Send + Sync + 'static) -> Repaint {
        Repaint(Arc::new(request))
    }

    /// 아무것도 하지 않는 손잡이 — 시험과 화면 없는 경로가 쓴다
    pub fn noop() -> Repaint {
        Repaint::new(|_| {})
    }

    pub fn request(&self) {
        (self.0)(None);
    }

    pub fn request_after(&self, delay: Duration) {
        (self.0)(Some(delay));
    }

    /// 워커 스레드에 넘길 깨우기 콜백 — 곧바로 다시 그리기를 요청한다
    pub fn wake(&self) -> Wake {
        let request = self.0.clone();
        Arc::new(move || request(None))
    }
}

impl std::fmt::Debug for Repaint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Repaint")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn 요청과_지연_요청과_깨우기가_같은_함수로_간다() {
        let seen: Arc<Mutex<Vec<Option<Duration>>>> = Arc::default();
        let sink = seen.clone();
        let repaint =
            Repaint::new(move |delay| sink.lock().map(|mut v| v.push(delay)).unwrap_or(()));
        repaint.request();
        repaint.request_after(Duration::from_millis(50));
        (repaint.wake())();
        let seen = seen.lock().map(|v| v.clone()).unwrap_or_default();
        assert_eq!(seen, vec![None, Some(Duration::from_millis(50)), None]);
    }
}
