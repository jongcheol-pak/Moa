//! 모달 대화의 공통 껍데기 — 여덟 대화가 같은 모서리·같은 하단 버튼을 쓴다.
//!
//! 종전에는 대화마다 프레임을 따로 세웠다. 기본 `Modal`(여백 6·모서리 6)을 그대로 쓴 것,
//! `Frame::popup`에 여백만 넓힌 것, 손수 구성한 `Frame`(모서리 6과 0) — 셋으로 갈려 같은
//! 자리에서 뜨는 대화가 서로 달라 보였다. 프레임과 하단 버튼을 여기 한 벌만 두고 모두
//! 그것을 거치게 한다.
//!
//! 대화는 높이를 정하는 방식이 둘로 나뉜다. 확인 대화는 **본문이 높이를 정하고**(`show`),
//! 설정·사이트 관리자는 **자기 크기를 스스로 잡는다**(`show_fixed`). 그래서 받는 값도 다르다
//! — 앞은 본문 폭, 뒤는 프레임 크기다. 둘을 하나로 합치면 여섯 대화가 자기 본문 폭을
//! 프레임 폭으로 손수 환산해야 하고, 그 계산이 틀리면 글줄이 접힌다.
//!
//! **새로 만드는 대화도 이 모듈을 거친다** — `Modal`을 직접 쓰면 아래 시험이 잡는다.
use crate::ui::theme;

pub mod egui_view;
#[allow(unused_imports)]
pub use egui_view::*;

/// 프레임 네 모서리 반경 (2026-08-15 사용자 결정)
pub const CORNER_RADIUS: u8 = 12;

/// 하단 버튼 줄 높이.
///
/// 기준 디자인에서 버튼 줄이 팝업 폭의 약 16%였고, 그 비율은 iOS alert의 규격(폭 270pt에
/// 버튼 44pt)과 같다. 종전 값(원격 대화 30 · 설정·사이트 관리자 58)이 제각각이라 하나로 모은다
pub const FOOTER_HEIGHT: f32 = 44.0;

/// 본문과 하단 버튼 줄 사이 — **`show_fixed`가 content 사각형에서 빼 준다**.
///
/// `show`(본문이 높이를 정하는 대화)는 본문 Frame의 `BODY_MARGIN`이 이미 그 자리를 만들지만,
/// `show_fixed`는 대화가 받은 사각형을 바닥까지 채워 쓰기 때문에 셸이 띄워 주지 않으면
/// 목록 웰·표의 아래 테두리가 버튼 줄 구분선에 닿아 **두 선이 한 줄처럼 보인다**
/// (2026-08-19 화면 확인 — 라이선스 대화에서 드러났고 사용자가 모든 팝업에 같은 규칙을 요청했다).
///
/// 여기 두는 이유: 대화마다 각자 빼게 하면 새로 만드는 팝업이 그것을 빠뜨린다
pub const BODY_GAP_BOTTOM: f32 = 12.0;

/// 본문 안쪽 여백 — `show`가 본문에 입힌다. `show_fixed`를 쓰는 대화는 스스로 관리한다
pub const BODY_MARGIN: i8 = 18;

/// 구분선 굵기
const DIVIDER: f32 = 1.0;

/// 굵게 그릴 때 좌우로 벌리는 간격 — 얕게 둔다. 크게 하면 획이 겹쳐 뭉개진다
const FAUX_BOLD_OFFSET: f32 = 0.6;

/// 대화 뒤를 덮는 어둠
const SCRIM_ALPHA: u8 = 140;

/// 프레임 그림자 — 종전 설정·사이트 관리자가 쓰던 값을 그대로 가져왔다
const SHADOW_OFFSET_Y: i8 = 18;
const SHADOW_BLUR: u8 = 60;
const SHADOW_ALPHA: u8 = 153;

/// 하단 버튼 하나
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ButtonSpec<'a> {
    pub label: &'a str,
    /// 굵게 그린다 — 확인·삭제·연결처럼 그 대화의 주 동작인 자리
    pub emphasis: bool,
    /// 누를 수 있는가 — 거짓이면 흐리게 그리고 눌림을 받지 않는다
    pub enabled: bool,
}

impl<'a> ButtonSpec<'a> {
    /// 보통 버튼 (취소·건너뛰기 등)
    pub fn plain(label: &'a str) -> Self {
        Self {
            label,
            emphasis: false,
            enabled: true,
        }
    }

    /// 주 동작 버튼 — 굵게 그린다
    pub fn strong(label: &'a str) -> Self {
        Self {
            label,
            emphasis: true,
            enabled: true,
        }
    }

    /// 지금은 누를 수 없게 한다 — 일괄 이름 바꾸기의 `적용`처럼 막을 사유가 있을 때
    pub fn enabled_if(self, enabled: bool) -> Self {
        Self { enabled, ..self }
    }
}

/// 대화가 이번 프레임에 낸 반응.
///
/// `should_close`는 배경 클릭·`Esc`다 — 종전 대화들이 `ModalResponse::should_close()`로
/// 받던 것과 같은 판정이며, 셸을 거쳐도 그 경로가 사라지지 않게 그대로 돌려준다
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shell {
    /// 눌린 하단 버튼의 자리 번호 (`buttons`에 준 순서)
    pub clicked: Option<usize>,
    /// 배경 클릭·`Esc`로 닫아야 하는가
    pub should_close: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `src/ui` 아래의 `.rs`를 **하위 폴더까지** 모아 온다.
    ///
    /// 비재귀로 훑으면 `ui/app/`·`ui/panel/` 같은 하위가 통째로 빠져 규약이 조용히 샌다
    /// (`ui::theme`의 같은 시험이 그 함정을 먼저 피했고, 2026-08-20에 이쪽도 맞췄다)
    fn ui_sources(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("ui 디렉터리") {
            let path = entry.expect("항목").path();
            if path.is_dir() {
                ui_sources(&path, out);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                out.push(path);
            }
        }
    }

    #[test]
    fn 대화는_모두_이_모듈을_거친다() {
        // 규약: 모달은 `ui::dialog`의 셸을 거친다. 문서로만 두면 다음 작업자가 `Modal`을
        // 곧바로 써도 아무것도 걸리지 않아, 팝업 모양이 다시 제각각이 된다
        let ui_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui");
        // 자기 자신은 견주지 않는다 — **파일 이름이 아니라 전체 경로로** 가른다.
        // 이름만 보면 하위 폴더에 같은 이름이 생겼을 때 그 파일까지 조용히 빠진다
        let 자기 = ui_dir.join("dialog.rs");
        let mut 소스 = Vec::new();
        ui_sources(&ui_dir, &mut 소스);
        let mut 발견 = Vec::new();
        for path in 소스 {
            if path == 자기 || path == ui_dir.join("dialog").join("egui_view.rs") {
                continue;
            }
            let source = std::fs::read_to_string(&path).expect("소스를 읽지 못했다");
            if source.contains("Modal::new") {
                발견.push(
                    path.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                );
            }
        }
        assert!(
            발견.is_empty(),
            "이 모듈을 거치지 않고 Modal을 직접 쓴 곳: {발견:?}"
        );
    }

    mod egui_view;
}
