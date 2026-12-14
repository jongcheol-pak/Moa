use super::*;

#[test]
pub(super) fn 배지_색은_단계마다_다르다() {
    let ok = badge_colors(&TabPhase::Ok);
    let connecting = badge_colors(&TabPhase::Connecting);
    let new = badge_colors(&TabPhase::New);
    // (점, 글자, 테두리, 채움) — 연결됨만 점과 글자가 다른 색이다 (README `### Colors`)
    assert_eq!((ok.0, ok.1), (theme::OK_DOT, theme::OK_TEXT));
    assert_ne!(ok.0, ok.1, "연결됨 배지의 점이 글자색으로 흐려졌다");
    assert_eq!((connecting.0, connecting.1), (theme::WARN, theme::WARN));
    assert_eq!(new.1, theme::TEXT_MUTED);
    assert_ne!(ok, connecting);
    assert_ne!(ok, new);
}
