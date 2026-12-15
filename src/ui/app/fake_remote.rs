use crate::remote::testing::{FakeServer, fake_entry};
use std::sync::Arc;

const SWITCH: &str = "--fake-remote";

pub fn fake_remote_requested(args: impl IntoIterator<Item = String>) -> bool {
    args.into_iter().any(|arg| arg == SWITCH)
}

pub(crate) fn sample_server() -> Arc<FakeServer> {
    let server = FakeServer::new();
    server.set_entries(
        "/",
        vec![
            fake_entry("docs", true),
            fake_entry("logs", true),
            fake_entry("readme.txt", false),
            fake_entry("notes.md", false),
            fake_entry("data.bin", false),
        ],
    );
    server.set_entries("/docs", vec![fake_entry("guide.txt", false)]);
    server.set_entries("/logs", Vec::new());
    server
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|arg| (*arg).to_owned()).collect()
    }

    #[test]
    fn 인자에_fake_remote가_있을_때만_켠다() {
        assert!(fake_remote_requested(args(&["moa.exe", "--fake-remote"])));
        assert!(!fake_remote_requested(args(&[
            "moa.exe",
            "--fake-remote=1"
        ])));
    }

    #[test]
    fn 인자가_없으면_진짜_세션을_만든다() {
        assert!(!fake_remote_requested(args(&["moa.exe"])));
        let mut app = crate::ui::app::ExplorerApp::new(
            crate::ui::app::ComStatus::Failed,
            None,
            false,
            &crate::ui::repaint::Repaint::noop(),
        );
        assert!(!app.fake_remote_on());
        app.use_fake_remote();
        assert!(app.fake_remote_on());
    }
}
