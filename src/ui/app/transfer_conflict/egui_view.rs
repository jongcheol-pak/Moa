use super::*;
use eframe::egui;

impl ExplorerApp {
    /// 같은 이름 확인 대화를 그리고 고른 대로 처리한다 (FR-55)
    pub(crate) fn show_conflict_dialog(&mut self, ctx: &egui::Context) {
        let Some((check, conflicts)) = self.conflict_dialog.take() else {
            return;
        };
        // 목록에 폴더 표시를 붙이려면 원래 항목에서 종류를 되찾아야 한다
        let names: Vec<(String, bool)> = conflicts
            .iter()
            .map(|name| {
                let is_dir = check
                    .drop
                    .items
                    .iter()
                    .any(|item| item.is_dir() && item.name() == *name);
                (name.clone(), is_dir)
            })
            .collect();
        match remote_menu::show_conflict_dialog(ctx, &names) {
            DialogOutcome::Pending => self.conflict_dialog = Some((check, conflicts)),
            // 취소 — 이 전송은 아무것도 큐에 넣지 않는다 (D6)
            DialogOutcome::Cancelled => {}
            DialogOutcome::Confirmed(choice) => {
                if let Some(drop) = apply_conflict_choice(check.drop, &conflicts, choice.into()) {
                    self.apply_drop(drop);
                }
            }
        }
    }
}
