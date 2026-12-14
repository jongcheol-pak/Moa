use super::*;
use eframe::egui;

impl SiteManager {
    /// 내보내기·가져오기 대화들을 그린다 — 한 번에 하나만 뜬다 (FR-59)
    pub(crate) fn show_exchange(&mut self, ctx: &egui::Context, store: &mut SiteStore) {
        match std::mem::take(&mut self.exchange) {
            Exchange::Idle => {}
            Exchange::ImportAsk {
                document,
                pass,
                error,
            } => self.show_import_ask(ctx, document, pass, error, store),
            Exchange::ImportConflict { plan } => self.show_import_conflict(ctx, plan, store),
            // 파일을 기다리는 동안에는 대화를 그리지 않는다 — 앱이 띄운 파일 대화가 화면을 쥔다
            waiting => self.exchange = waiting,
        }
    }

    /// 가져오기 암호 대화 (FR-59)
    pub(crate) fn show_import_ask(
        &mut self,
        ctx: &egui::Context,
        document: Box<SiteExport>,
        mut pass: String,
        mut error: Option<String>,
        store: &mut SiteStore,
    ) {
        let buttons = [
            dialog::ButtonSpec::strong(crate::i18n::site_import_open()),
            dialog::ButtonSpec::plain(crate::i18n::cancel()),
        ];
        let shell = dialog::show(
            ctx,
            egui::Id::new("사이트 가져오기 암호"),
            EXCHANGE_WIDTH,
            &buttons,
            |ui| {
                ui.label(
                    egui::RichText::new(crate::i18n::site_import_title())
                        .size(DIALOG_TITLE_PX)
                        .color(theme::TEXT),
                );
                ui.add_space(8.0);
                ui.label(crate::i18n::site_import_passphrase_hint());
                ui.add_space(10.0);
                passphrase_row(
                    ui,
                    crate::i18n::site_import_passphrase(),
                    "가져오기 암호",
                    &mut pass,
                );
                if let Some(reason) = &error {
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(reason.as_str()).color(theme::ERROR_TEXT));
                }
            },
        );

        if shell.should_close || shell.clicked == Some(1) {
            return;
        }
        if shell.clicked != Some(0) {
            self.exchange = Exchange::ImportAsk {
                document,
                pass,
                error,
            };
            return;
        }
        if self.settle_import(&document, &pass, store) {
            return;
        }
        // 암호가 맞지 않았다 — 대화를 그대로 두고 사유만 남긴다
        error = Some(crate::i18n::site_import_wrong_passphrase().to_owned());
        self.exchange = Exchange::ImportAsk {
            document,
            pass,
            error,
        };
    }

    /// 겹치는 사이트 확인 (FR-59) — 같은 이름 확인 대화와 같은 구성이다 (plan D4)
    pub(crate) fn show_import_conflict(
        &mut self,
        ctx: &egui::Context,
        plan: Box<ImportPlan>,
        store: &mut SiteStore,
    ) {
        let names = plan.conflict_names();
        let buttons = [
            dialog::ButtonSpec::strong(crate::i18n::site_conflict_overwrite()),
            dialog::ButtonSpec::plain(crate::i18n::site_conflict_skip()),
            dialog::ButtonSpec::plain(crate::i18n::cancel()),
        ];
        let shell = dialog::show(
            ctx,
            egui::Id::new("사이트 가져오기 충돌"),
            EXCHANGE_WIDTH,
            &buttons,
            |ui| {
                ui.label(
                    egui::RichText::new(crate::i18n::site_conflict_title())
                        .size(DIALOG_TITLE_PX)
                        .color(theme::TEXT),
                );
                ui.add_space(8.0);
                ui.label(crate::i18n::dynamic::site_conflict_count(names.len()));
                for name in names.iter().take(CONFLICT_PREVIEW) {
                    ui.label(egui::RichText::new(name.as_str()).color(theme::TEXT_MUTED));
                }
                if names.len() > CONFLICT_PREVIEW {
                    ui.label(egui::RichText::new(OVERFLOW_MARK).color(theme::TEXT_MUTED));
                }
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(crate::i18n::site_conflict_detail())
                        .color(theme::ERROR_TEXT),
                );
            },
        );

        match shell.clicked {
            Some(0) => {
                let summary = site_export::apply_import(store, &plan, true);
                self.report_import(summary);
            }
            Some(1) => {
                let summary = site_export::apply_import(store, &plan, false);
                self.report_import(summary);
            }
            // 취소는 아무것도 하지 않는다 — 절반만 들어오는 일이 없게 한다
            Some(_) => {}
            None => {
                if !shell.should_close {
                    self.exchange = Exchange::ImportConflict { plan };
                }
            }
        }
    }
}

/// 암호 한 줄 — 라벨과 가려진 입력칸. 내보내기·가져오기 대화가 함께 쓴다 (FR-59).
///
/// `id_salt`는 같은 화면의 입력칸끼리 위젯 상태가 섞이지 않게 한다 — 화면 언어를 따르면
/// 언어를 바꿀 때 적던 글자가 사라지므로 **번역하지 않는다** (AGENTS i18n 예외)
pub(crate) fn passphrase_row(ui: &mut egui::Ui, label: &str, id_salt: &str, value: &mut String) {
    ui.horizontal(|ui| {
        widgets::form_inline_label(ui, label, true);
        let width = (ui.available_width() - widgets::FORM_GAP).max(0.0);
        widgets::text_field(
            ui,
            id_salt,
            value,
            egui::vec2(width, widgets::FORM_FIELD_HEIGHT),
            true,
            true,
        );
    });
}
