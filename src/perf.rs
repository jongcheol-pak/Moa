use std::io::Write;
use std::sync::OnceLock;
use std::sync::mpsc::{Sender, channel};
use std::time::Instant;

pub struct Recorder {
    sink: Option<Sender<String>>,
    start: Instant,
}

impl Recorder {
    pub fn disabled() -> Recorder {
        Recorder {
            sink: None,
            start: Instant::now(),
        }
    }

    fn with_sink(sink: Sender<String>, start: Instant) -> Recorder {
        Recorder {
            sink: Some(sink),
            start,
        }
    }

    pub fn is_on(&self) -> bool {
        self.sink.is_some()
    }

    pub fn record(&self, kind: &str, value_ms: f64, extra: &str) {
        let Some(sink) = &self.sink else {
            return;
        };
        let since = self.start.elapsed().as_secs_f64();
        let _ = sink.send(format!("{since:.3} {kind} {value_ms:.3} {extra}"));
    }
}

static RECORDER: OnceLock<Recorder> = OnceLock::new();

pub fn install() {
    let on =
        std::env::var_os("MOA_PERF_LOG").is_some_and(|value| value != "0" && !value.is_empty());
    let recorder = if on { spawn_writer() } else { None };
    let _ = RECORDER.set(recorder.unwrap_or_else(Recorder::disabled));
}

fn spawn_writer() -> Option<Recorder> {
    let path = std::env::current_exe().ok()?.parent()?.join("perf.log");
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .ok()?;
    let (tx, rx) = channel::<String>();
    std::thread::spawn(move || {
        while let Ok(line) = rx.recv() {
            let _ = writeln!(file, "{line}");
        }
    });
    Some(Recorder::with_sink(tx, Instant::now()))
}

pub fn is_on() -> bool {
    RECORDER.get().is_some_and(Recorder::is_on)
}

pub fn record(kind: &str, value_ms: f64, extra: &str) {
    if let Some(recorder) = RECORDER.get() {
        recorder.record(kind, value_ms, extra);
    }
}

pub struct Span {
    kind: &'static str,
    start: Option<Instant>,
}

impl Span {
    pub fn start(kind: &'static str) -> Span {
        Span {
            kind,
            start: is_on().then(Instant::now),
        }
    }
}

impl Drop for Span {
    fn drop(&mut self) {
        if let Some(start) = self.start {
            record(self.kind, start.elapsed().as_secs_f64() * 1000.0, "");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 꺼진_기록기는_아무것도_보내지_않는다() {
        let recorder = Recorder::disabled();
        assert!(!recorder.is_on());
        recorder.record("render", 1.0, "");
    }

    #[test]
    fn 켜진_기록기는_종류와_값을_한_줄로_보낸다() {
        let (tx, rx) = channel();
        let recorder = Recorder::with_sink(tx, Instant::now());
        assert!(recorder.is_on());
        recorder.record("dirsize_done", 1234.5678, "count=40");
        let line = rx.try_recv().expect("한 줄");
        let parts: Vec<&str> = line.split(' ').collect();
        assert_eq!(parts.len(), 4, "{line}");
        assert!(parts[0].parse::<f64>().is_ok(), "{line}");
        assert_eq!(parts[1], "dirsize_done");
        assert_eq!(parts[2], "1234.568");
        assert_eq!(parts[3], "count=40");
        assert!(rx.try_recv().is_err());
    }
}
