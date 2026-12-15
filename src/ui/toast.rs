//! 짧게 떴다 사라지는 알림 (FR-43·인벤토리 #91).
//!
//! 원본 `FileExplorer-FTP.dc.html:348-349`·README §10 — 오른쪽 아래에 34px 높이로 뜨고
//! **3200ms 뒤 스스로 사라진다.** 확인 버튼이 없다: 놓쳐도 되는 알림에만 쓴다
//! (되돌릴 수 없는 일·오류는 대화나 상태 줄이 맡는다).

// ── 시각 토큰 (원본 `:348-349`, README §10) ──
/// 창 오른쪽·아래에서 띄운 거리
const MARGIN_RIGHT: f32 = 16.0;
const MARGIN_BOTTOM: f32 = 44.0;
const HEIGHT: f32 = 34.0;
const PAD_X: f32 = 14.0;
/// 점과 글자 사이
const GAP: f32 = 10.0;
const DOT: f32 = 7.0;
const FONT_PX: f32 = 13.0;
/// 자동 소멸까지 (README §10 — 3200ms)
pub const LIFETIME_SECS: f64 = 3.2;

/// 등록 알림 문구 (인벤토리 #91) — `<host>` 자리에 사이트 호스트가 들어간다
pub fn registered_text(host: &str) -> String {
    crate::i18n::dynamic::site_registered(host)
}

/// 지금 떠 있는 알림 하나.
///
/// **여러 개를 쌓지 않는다** — 연달아 뜨면 마지막 것만 보이고 시계가 다시 간다
/// (plan Edge Case). 겹쳐 쌓으면 화면 오른쪽 아래가 알림으로 덮인다.
#[derive(Debug, Clone, Default)]
pub struct Toast {
    text: String,
    /// 이 시각(초)이 지나면 사라진다
    until: f64,
}

impl Toast {
    pub fn new() -> Toast {
        Toast::default()
    }

    /// 알림을 띄운다. 이미 떠 있으면 문구를 갈고 시계를 다시 센다
    pub fn show(&mut self, text: impl Into<String>, now: f64) {
        self.text = text.into();
        self.until = now + LIFETIME_SECS;
    }

    /// 지금 보이는가
    pub fn is_visible(&self, now: f64) -> bool {
        !self.text.is_empty() && now < self.until
    }

    pub fn shown(&self, now: f64) -> Option<(&str, f64)> {
        self.is_visible(now)
            .then_some((self.text.as_str(), self.until - now))
    }
}

pub fn view(text: &str, cx: &gpui::App) -> gpui::AnyElement {
    use gpui::{InteractiveElement, IntoElement, ParentElement, Styled, div, px};
    use gpui_component::ActiveTheme;
    let theme = cx.theme();
    div()
        .absolute()
        .right(px(MARGIN_RIGHT))
        .bottom(px(MARGIN_BOTTOM))
        .debug_selector(|| "toast".into())
        .h(px(HEIGHT))
        .px(px(PAD_X))
        .flex()
        .items_center()
        .gap(px(GAP))
        .bg(theme.popover)
        .text_color(theme.popover_foreground)
        .border_1()
        .border_color(theme.border)
        .rounded(theme.radius)
        .shadow_md()
        .text_size(px(FONT_PX))
        .child(
            div()
                .size(px(DOT))
                .rounded_full()
                .bg(theme.muted_foreground),
        )
        .child(text.to_owned())
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 문구는_인벤토리_원문_그대로다() {
        // 인벤토리 #91 (`:582`·README §9·§10).
        // **언어를 잠그고 견준다** — 잠그지 않으면 병렬 실행에서 다른 시험이 영어로 바꾼 찰나에
        // 이 단언이 돌아 간헐 실패한다(2026-08-20 실측: 3회 중 1회). 카탈로그 값을 단언하는
        // 시험은 언제나 잠근다는 것이 AGENTS i18n 규약이다
        let _guard =
            crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
        assert_eq!(
            registered_text("example.test"),
            "example.test 등록됨 · 더블클릭하여 연결"
        );
    }

    #[test]
    fn 삼점이초_뒤에_사라진다() {
        // Acceptance ⑥ — README §10이 정한 3200ms
        assert_eq!(LIFETIME_SECS, 3.2);
        let mut toast = Toast::new();
        assert!(!toast.is_visible(0.0), "띄우지 않았는데 보인다");

        toast.show(registered_text("example.test"), 10.0);
        assert!(toast.is_visible(10.0));
        assert!(toast.is_visible(13.1));
        assert!(!toast.is_visible(13.2), "3.2초가 지났는데 남아 있다");
    }

    #[test]
    fn 연달아_띄우면_마지막_것만_보이고_시계가_다시_간다() {
        // plan Edge Case — 겹쳐 쌓으면 화면 오른쪽 아래가 알림으로 덮인다
        let mut toast = Toast::new();
        toast.show("첫 알림", 10.0);
        toast.show("둘째 알림", 12.0);
        assert_eq!(toast.text, "둘째 알림");
        // 첫 알림 기준(13.2)으로는 사라졌을 시각인데 시계를 다시 세어 살아 있다
        assert!(toast.is_visible(15.1));
        assert!(!toast.is_visible(15.2));
    }
}
