use super::*;
use eframe::egui;

impl FontScan {
    /// 아직 목록이 없고 만드는 중도 아니면 워커를 띄운다 (있으면 아무 일도 하지 않는다)
    pub fn ensure_started(&mut self, ctx: &egui::Context) {
        if self.ready.is_some() || self.pending.is_some() {
            return;
        }
        let (tx, rx) = channel();
        self.pending = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let names = usable_fonts();
            // 수신부가 이미 버려졌으면(대화를 닫았거나 앱이 끝났으면) 전송 실패는 무해하다
            let _ = tx.send(names);
            ctx.request_repaint();
        });
    }
}

/// 설치된 한글 글꼴 중 **이 앱이 실제로 그릴 수 있는 것**만 (워커 스레드에서 돈다).
///
/// 등록 검증에 쓰는 `egui::Context`는 화면 것과 **별개**다 — 여기서 `set_fonts`를 아무리
/// 불러도 사용자가 보는 글꼴은 바뀌지 않는다
pub(super) fn usable_fonts() -> Vec<String> {
    // 카탈로그를 **한 번만** 만들어 돈다 — 글꼴마다 폴더를 다시 훑으면 파일 160여 개를
    // 그 횟수만큼 읽어 1분이 넘는다(실측)
    let catalog = fonts::FontCatalog::scan();
    let probe = egui::Context::default();
    catalog
        .korean_names()
        .into_iter()
        .filter(|name| draws_hangul(&probe, &catalog, name))
        .collect()
}

/// 그 글꼴을 등록했을 때 한글이 실제로 그려지는가.
///
/// 폭이 0이면 글리프를 찾지 못한 것이다 — 바이트는 멀쩡한데 egui의 글꼴 파서가
/// 읽지 못하는 경우가 실재한다(실측: `D2Coding`)
pub(super) fn draws_hangul(ctx: &egui::Context, catalog: &fonts::FontCatalog, name: &str) -> bool {
    let Some(font) = catalog.load(name) else {
        return false;
    };
    let mut definitions = egui::FontDefinitions::empty();
    definitions.font_data.insert(
        PROBE_SLOT.to_owned(),
        std::sync::Arc::new(egui::FontData {
            font: font.bytes.into(),
            index: font.index,
            tweak: Default::default(),
        }),
    );
    definitions
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .push(PROBE_SLOT.to_owned());
    ctx.set_fonts(definitions);

    // 글꼴은 다음 pass부터 적용된다 — 한 프레임 흘려보내고 나서 재야 한다
    let _ = ctx.run_ui(Default::default(), |_ui| {});
    let mut width = 0.0;
    let _ = ctx.run_ui(Default::default(), |ui| {
        width = ui
            .painter()
            .layout_no_wrap(
                PROBE_TEXT.to_owned(),
                egui::FontId::proportional(PROBE_FONT_PX),
                egui::Color32::WHITE,
            )
            .size()
            .x;
    });
    width > 0.0
}
