use super::*;
use eframe::egui;

impl WorkspaceView {
    /// 프레임마다 — 두 목록이 바뀌었으면 워커에 다시 맡기고, 온 답을 내려 준다.
    ///
    /// 한쪽이라도 로컬 폴더 목록이 아니면(원격·zip·검색 결과·읽는 중) 두 표시를 거둔다 —
    /// 짝은 남아 다시 로컬 목록이 서면 저절로 견준다. 짝 패널이 닫혔으면 비교를 끈다
    pub(crate) fn sync_compare(&mut self, ctx: &egui::Context) {
        let Some(pair) = self.compare.as_mut() else {
            return;
        };
        let (a, b) = (pair.a, pair.b);
        if !self.panels.contains_key(&a) || !self.panels.contains_key(&b) {
            self.stop_compare();
            return;
        }
        let snapshots = (
            self.panels[&a].compare_snapshot(),
            self.panels[&b].compare_snapshot(),
        );
        let ((version_a, rows_a), (version_b, rows_b)) = match snapshots {
            (Some(left), Some(right)) => (left, right),
            _ => {
                pair.shown = None;
                pair.pending = None;
                for id in [a, b] {
                    if let Some(panel) = self.panels.get_mut(&id) {
                        panel.set_compare_marks(None);
                    }
                }
                return;
            }
        };
        let versions = (version_a, version_b);
        // 온 답 — 지금 판의 것만 쓴다
        let mut arrived = None;
        if let Some((asked, rx)) = &pair.pending {
            match rx.try_recv() {
                Ok(marks) => {
                    if *asked == versions {
                        arrived = Some(marks);
                    }
                    pair.pending = None;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => pair.pending = None,
            }
        }
        let asked_now = pair.pending.as_ref().map(|(asked, _)| *asked) == Some(versions);
        if arrived.is_none() && pair.shown != Some(versions) && !asked_now {
            let (tx, rx) = channel();
            let (left, right) = (rows_a.to_vec(), rows_b.to_vec());
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                if tx.send(compare(&left, &right)).is_ok() {
                    ctx.request_repaint();
                }
            });
            pair.pending = Some((versions, rx));
            #[cfg(test)]
            {
                pair.spawned += 1;
            }
        }
        let stale = pair.shown.is_some() && pair.shown != Some(versions);
        if let Some((left, right)) = arrived {
            pair.shown = Some(versions);
            if let Some(panel) = self.panels.get_mut(&a) {
                panel.set_compare_marks(Some(Arc::new(left)));
            }
            if let Some(panel) = self.panels.get_mut(&b) {
                panel.set_compare_marks(Some(Arc::new(right)));
            }
        } else if stale {
            // 목록이 바뀌었다 — 옛 결과의 칠이 새 목록의 같은 이름에 남지 않게 거둔다
            pair.shown = None;
            for id in [a, b] {
                if let Some(panel) = self.panels.get_mut(&id) {
                    panel.set_compare_marks(None);
                }
            }
        }
    }
}
