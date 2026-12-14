//! 두 패널 비교의 짝과 다시 견주기 (FR-79) — `WorkspaceView`의 자식 모듈이라 그 필드에 그대로 닿는다.
//!
//! 판정 규칙은 `app::compare`가 갖고, 여기는 **언제 견주고 결과를 어디에 내려 주는가**만 한다.
//! 견주기는 워커가 한다 — 10만 항목 두 벌의 이름 해시는 한 프레임을 넘길 수 있다(AGENTS: UI
//! 스레드 원칙). 두 목록의 판 번호 쌍이 곧 세대라, 그 사이 목록이 바뀌면 늦게 온 답은 버린다
use super::WorkspaceView;
use crate::app::compare::{CompareMarks, compare};
use crate::app::layout::PanelId;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

pub mod egui_view;
#[allow(unused_imports)]
pub use egui_view::*;

/// 두 목록의 판 번호 쌍 — 이 값이 같으면 다시 견줄 것이 없다
type Versions = (u64, u64);

/// 워크스페이스 하나의 비교 짝 — 워크스페이스마다 하나다(새로 켜면 바뀐다)
pub(super) struct ComparePair {
    a: PanelId,
    b: PanelId,
    /// 지금 화면에 내려 준 결과의 판 번호 쌍 — 없으면 표시가 없다
    shown: Option<Versions>,
    /// 워커에 맡긴 판 번호 쌍과 그 답이 올 채널
    pending: Option<(Versions, Receiver<(CompareMarks, CompareMarks)>)>,
    /// 워커를 띄운 횟수 — 판이 그대로면 다시 띄우지 않는다는 것을 시험이 잰다
    #[cfg(test)]
    spawned: usize,
}

impl WorkspaceView {
    /// 지금 비교 중인 두 패널 — 패널 메뉴의 `비교` 줄이 켜짐을 보인다
    pub(super) fn compare_pair(&self) -> Option<(PanelId, PanelId)> {
        self.compare.as_ref().map(|pair| (pair.a, pair.b))
    }

    /// `a`와 `b`를 비교한다 — 종전 짝이 있으면 그 표시를 거두고 바꾼다
    pub(super) fn start_compare(&mut self, a: PanelId, b: PanelId) {
        self.stop_compare();
        if a == b || !self.panels.contains_key(&a) || !self.panels.contains_key(&b) {
            return;
        }
        self.compare = Some(ComparePair {
            a,
            b,
            shown: None,
            pending: None,
            #[cfg(test)]
            spawned: 0,
        });
    }

    /// 비교를 끄고 두 목록의 표시를 거둔다
    pub(super) fn stop_compare(&mut self) {
        if let Some(pair) = self.compare.take() {
            for id in [pair.a, pair.b] {
                if let Some(panel) = self.panels.get_mut(&id) {
                    panel.set_compare_marks(None);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::icons::IconCache;
    use crate::panel::dir_cache::DirCache;
    use crate::remote::types::{RemotePath, SiteId};
    use crate::ui::panel::PanelState;
    use std::path::{Path, PathBuf};

    /// (이름, 내용) 들로 시험 폴더를 만든다
    fn folder(tag: &str, side: &str, files: &[(&str, &str)]) -> PathBuf {
        let dir = std::env::temp_dir()
            .join(format!("moa_compare_{tag}_{}", std::process::id()))
            .join(side);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("시험 폴더");
        for (name, body) in files {
            std::fs::write(dir.join(name), body).expect("시험 파일");
        }
        dir
    }

    mod egui_view;
}
