//! 공용 위젯 — 여러 화면 요소가 같은 규칙으로 그리는 조각들.
//!
//! 아이콘 버튼은 타이틀바·탭 스트립·주소창이, 디자인 버튼은 원격 단계 화면과 사이트 관리자가,
//! 폼 조각(라벨 96px + 필드 28px)은 사이트 관리자의 세 탭이 같은 규칙으로 쓴다.
//! 이 규칙을 화면마다 각자 구현하면 hover 색·여백·테두리가 조금씩 갈린다.
//!
//! **그리지 않는 공용 판정·치수도 여기 둔다** — 끌어 정렬의
//! 세 조각(`reorder_target`·`DRAG_THRESHOLD`·`INSERT_LINE_HEIGHT`)이 그것이다. 화면마다
//! 사본을 두면 같은 조작이 자리마다 다른 값으로 동작한다.

// ── 끌어 정렬 공용 조각 — 목록을 끌어 차례를 바꾸는 화면들이 함께 쓴다 ──
/// 클릭을 재정렬로 보기 시작하는 이동 거리.
///
/// 이보다 덜 움직이면 그 자리의 클릭(폴더 이동·선택)으로 처리한다. 끌어 정렬을 쓰는
/// 화면이 같은 값을 써야 「끌어서 옮긴다」가 자리마다 다른 손맛이 되지 않는다
pub const DRAG_THRESHOLD: f32 = 8.0;
/// 놓일 자리에 긋는 가로선 굵기
pub const INSERT_LINE_HEIGHT: f32 = 2.0;

/// 삽입 자리를 `reorder`의 목적지 자리로 바꾼다.
///
/// `reorder`는 항목을 **꺼낸 뒤** 넣으므로 자기보다 뒤에 놓을 때는 한 칸 당겨야 한다.
/// 제자리로 놓는 경우(자기 앞·자기 뒤)는 바꿀 것이 없어 `None`이다.
pub fn reorder_target(from: usize, insert_at: usize) -> Option<usize> {
    if insert_at == from || insert_at == from + 1 {
        return None;
    }
    Some(if insert_at > from {
        insert_at - 1
    } else {
        insert_at
    })
}

pub fn insert_index_at(y: f32, spans: &[(f32, f32)]) -> usize {
    spans
        .iter()
        .filter(|(top, bottom)| y > (top + bottom) / 2.0)
        .count()
}

// ── 디자인 버튼 (원본 `FileExplorer-FTP.dc.html:249`·`:409`·`:496-498`) ──

// ── 폼 조각 (원본 `FileExplorer-FTP.dc.html:421-434`) ──

/// 라벨 열 폭 — 사이트 관리자 일반 탭의 모든 행이 이 폭에 맞춰 필드를 시작한다
pub const FORM_LABEL_WIDTH: f32 = 96.0;
/// 입력·드롭다운 필드 높이
pub const FORM_FIELD_HEIGHT: f32 = 28.0;
/// 라벨과 필드 사이 간격
pub const FORM_GAP: f32 = 10.0;
/// 필드 안 좌우 여백
#[allow(dead_code)]
const FORM_FIELD_PAD_X: f32 = 8.0;
/// 라벨·필드 글자 크기
pub const FORM_FONT_PX: f32 = 13.0;
/// 비밀번호 마스킹 문자 — 디자인의 `●`다 (인벤토리 #75)
#[allow(dead_code)]
const MASK_CHAR: char = '●';

// ── 라디오·체크·스피너 (원본 `FileExplorer-FTP.dc.html:446-447`·`:453`·`:458-463`) ──

/// 라디오 원 지름과 안쪽 점 (`:446-447`)
#[allow(dead_code)]
const RADIO_SIZE: f32 = 14.0;
#[allow(dead_code)]
const RADIO_DOT: f32 = 6.0;
/// 체크 사각 한 변과 글리프 (`:453`)
#[allow(dead_code)]
const CHECK_SIZE: f32 = 14.0;
/// 표시와 글자 사이 (`:445`·`:452` `gap:8px`)
#[allow(dead_code)]
const MARK_GAP: f32 = 8.0;
/// 스피너 필드 (`:458-463`)
pub const SPINNER_WIDTH: f32 = 92.0;
pub const SPINNER_HEIGHT: f32 = 26.0;
/// ▲▼ 칸 폭과 글리프 크기
#[allow(dead_code)]
const SPINNER_ARROW_WIDTH: f32 = 16.0;

// ── 토글 스위치 (설정 화면 — FR-47) ──

/// 스위치 트랙의 가로·세로. 세로가 곧 트랙의 지름이라 이 값이 둥글기를 정한다
#[allow(dead_code)]
const TOGGLE_TRACK_W: f32 = 36.0;
const TOGGLE_TRACK_H: f32 = 20.0;
/// 손잡이 반지름 — 트랙 안쪽에 여백(`TOGGLE_PAD`)을 남기고 들어간다
const TOGGLE_KNOB_R: f32 = 7.0;
const TOGGLE_PAD: f32 = 3.0;
// 손잡이가 트랙 두께를 넘으면 위아래가 잘려 보인다. 값을 손볼 때 눈으로 확인하지 않아도
// 되도록 **빌드 자체가 막는다** — 시험으로 두면 상수끼리의 비교라 clippy가 걷어낸다
const _: () = assert!(TOGGLE_KNOB_R + TOGGLE_PAD <= TOGGLE_TRACK_H / 2.0);
/// 손잡이 중심의 x 좌표 — 트랙 왼쪽 끝과 켜짐 여부로 정해진다.
///
/// 그리기와 떼어 둔 이유: 위치 계산은 눈으로 확인하기 어려운데 시험으로는 쉽게 고정된다
#[allow(dead_code)]
fn toggle_knob_x(track_left: f32, on: bool) -> f32 {
    if on {
        track_left + TOGGLE_TRACK_W - TOGGLE_PAD - TOGGLE_KNOB_R
    } else {
        track_left + TOGGLE_PAD + TOGGLE_KNOB_R
    }
}

/// 메뉴 줄 하나에서 이번 프레임에 일어난 일 (FR-8 재개정).
///
/// **누름과 얹힘을 함께 돌려준다** — 하위 메뉴가 있는 줄은 **마우스를 올리기만 해도** 펼쳐야
/// 하는데(2026-08-26 사용자 요청, 이 앱의 패널 메뉴가 이미 그렇다), 누름만 돌려주면 그리는
/// 쪽이 그 신호를 얻을 길이 없다.
///
/// **`hovered`는 비활성 줄에서도 참이 될 수 있다** — 그 줄은 `Sense::hover()`로 잡히기
/// 때문이다. 반면 `clicked`는 활성일 때만 참이다(눌러도 되지 않는 것이 눌리면 안 된다)
///
/// **`Eq`를 파생하지 않는다** — `top`이 `f32`라 그 트레이트를 만족하지 않는다.
/// `PartialEq`는 시험이 값을 견주는 데 쓰므로 남긴다
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct MenuRowHit {
    /// 이번 프레임에 눌렸는가 — 비활성 줄은 언제나 거짓이다
    pub clicked: bool,
    /// 마우스가 얹혀 있는가
    pub hovered: bool,
    /// 이 줄의 **위쪽 화면 좌표** — 하위 메뉴를 그 높이에 띄우는 데 쓴다 (2026-08-26).
    ///
    /// 종전에는 하위 팝업이 부모 메뉴의 맨 위에 붙어, 어느 줄을 펼쳤든 같은 자리에 떴다
    pub top: f32,
}

/// 화면에 보일 글자 — 가릴 것이면 글자 수만큼 `●`로 바꾼다
#[allow(dead_code)]
fn display_text(value: &str, masked: bool) -> String {
    if masked {
        std::iter::repeat_n(MASK_CHAR, value.chars().count()).collect()
    } else {
        value.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 줄_가운데를_지나면_그_아래로_놓는다() {
        let spans = [(0.0, 20.0), (20.0, 40.0), (40.0, 60.0)];
        assert_eq!(insert_index_at(-5.0, &spans), 0, "맨 위보다 위");
        assert_eq!(insert_index_at(5.0, &spans), 0, "첫 줄 위쪽 절반");
        assert_eq!(insert_index_at(15.0, &spans), 1, "첫 줄 아래쪽 절반");
        assert_eq!(insert_index_at(500.0, &spans), 3, "맨 아래보다 아래");
    }

    #[test]
    fn 삽입_자리는_줄_가운데를_기준으로_갈린다() {
        let spans = [(100.0, 136.0), (136.0, 172.0)];
        assert_eq!(insert_index_at(117.0, &spans), 0);
        assert_eq!(insert_index_at(119.0, &spans), 1);
        assert_eq!(insert_index_at(153.0, &spans), 1);
        assert_eq!(insert_index_at(155.0, &spans), 2);
        assert_eq!(insert_index_at(10.0, &spans), 0);
        assert_eq!(insert_index_at(900.0, &spans), 2);
        assert_eq!(insert_index_at(50.0, &[]), 0);
    }

    fn private_glyphs(source: &str) -> usize {
        source
            .split("#[cfg(test)]")
            .next()
            .unwrap_or(source)
            .chars()
            .filter(|c| ('\u{E000}'..='\u{F8FF}').contains(c))
            .count()
    }

    fn ui_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("ui 디렉터리") {
            let path = entry.expect("항목").path();
            if path.is_dir() {
                ui_files(&path, out);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                out.push(path);
            }
        }
    }

    #[test]
    fn 화면_코드는_글꼴_아이콘_글리프를_쓰지_않고_아이콘_열거형을_쓴다() {
        let ui_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui");
        let mut files = Vec::new();
        ui_files(&ui_dir, &mut files);
        assert!(!files.is_empty());
        let 발견: Vec<String> = files
            .iter()
            .filter(|path| {
                private_glyphs(&std::fs::read_to_string(path).expect("소스를 읽지 못했다")) > 0
            })
            .map(|path| path.display().to_string())
            .collect();
        assert!(
            발견.is_empty(),
            "사용자 정의 영역 글리프가 남은 곳: {발견:?}"
        );
    }

    #[test]
    fn 화면_코드에_원본_아이콘_기호가_남아_있지_않다() {
        const 금지: [(char, &str); 11] = [
            ('\u{23F8}', "일시정지"),
            ('\u{2715}', "닫기"),
            ('\u{29C9}', "복사"),
            ('\u{25B2}', "위 캐럿"),
            ('\u{25BC}', "아래 캐럿"),
            ('\u{2713}', "체크"),
            ('\u{27F3}', "새로 고침"),
            ('\u{23F5}', "메뉴 화살표"),
            ('\u{25BE}', "작은 아래 캐럿"),
            ('\u{25B4}', "작은 위 캐럿"),
            ('\u{2022}', "글머리 점"),
        ];
        let ui_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui");
        let mut files = Vec::new();
        ui_files(&ui_dir, &mut files);
        assert!(!files.is_empty());
        let mut 발견 = Vec::new();
        for path in files {
            let text = std::fs::read_to_string(&path).expect("소스를 읽지 못했다");
            for (line_no, line) in text.lines().enumerate() {
                let code = line.split("//").next().unwrap_or("");
                for (glyph, 이름) in 금지 {
                    if code.contains(&format!("\"{glyph}\"")) {
                        발견.push(format!("{}:{} {이름}", path.display(), line_no + 1));
                    }
                }
            }
        }
        assert!(
            발견.is_empty(),
            "아이콘은 아이콘 열거형에서 가져와야 한다 — 원본 기호가 남았다: {발견:?}"
        );
    }

    #[test]
    fn 글리프_검사기는_사용자_정의_영역만_센다() {
        assert_eq!(private_glyphs("let icon = \"\u{E136}\";"), 1);
        assert_eq!(private_glyphs("IconName::Folder · 폴더"), 0);
    }

    #[test]
    fn 제자리에_놓으면_재정렬하지_않는다() {
        // 자기 앞·자기 뒤 어느 쪽으로 놓아도 결과 목록이 같다
        assert_eq!(reorder_target(1, 1), None, "자기 앞");
        assert_eq!(reorder_target(1, 2), None, "자기 뒤");
    }

    #[test]
    fn 뒤로_옮길_때는_한_칸_당겨진다() {
        // 0번을 3번 자리(2번 뒤)에 놓으면 자기가 빠진 목록에서는 인덱스 2다
        assert_eq!(reorder_target(0, 3), Some(2), "아래로 옮긴다");
        // 앞으로 옮길 때는 자기가 뒤에 있어 당길 것이 없다
        assert_eq!(reorder_target(2, 0), Some(0), "위로 옮긴다");
    }

    #[test]
    fn 토글_손잡이는_켜짐_꺼짐에_따라_트랙_양끝에_붙는다() {
        let left = 100.0;
        let off = toggle_knob_x(left, false);
        let on = toggle_knob_x(left, true);
        assert!(off < on, "켜면 손잡이가 오른쪽으로 가야 한다");
        // 양쪽 모두 트랙 안에 완전히 들어가야 한다 — 원이 테두리를 넘으면 잘려 보인다
        assert!(
            off - TOGGLE_KNOB_R >= left,
            "꺼짐 손잡이가 트랙 왼쪽을 넘었다"
        );
        assert!(
            on + TOGGLE_KNOB_R <= left + TOGGLE_TRACK_W,
            "켜짐 손잡이가 트랙 오른쪽을 넘었다"
        );
        // 두 상태가 트랙 중심을 기준으로 대칭이어야 좌우 여백이 같아 보인다
        let center = left + TOGGLE_TRACK_W / 2.0;
        assert!(
            ((center - off) - (on - center)).abs() < f32::EPSILON,
            "좌우 여백이 다르다"
        );
    }

    #[test]
    fn 마스킹은_글자_수만큼_원문자를_만든다() {
        assert_eq!(display_text("abc", true), "●●●");
        assert_eq!(
            display_text("비밀", true),
            "●●",
            "글자 수로 센다(바이트가 아니다)"
        );
        assert_eq!(display_text("", true), "");
        assert_eq!(display_text("abc", false), "abc");
    }

    #[test]
    fn 폼_치수는_원본과_같다() {
        // 원본 `:425-426` — 라벨 96px · 필드 28px · 간격 10px
        assert_eq!(FORM_LABEL_WIDTH, 96.0);
        assert_eq!(FORM_FIELD_HEIGHT, 28.0);
        assert_eq!(FORM_GAP, 10.0);
        assert_eq!(FORM_FIELD_PAD_X, 8.0);
        assert_eq!(FORM_FONT_PX, 13.0);
    }

    #[test]
    fn 라디오_체크_스피너_치수는_원본과_같다() {
        // 원본 `:446-447`(14px 원·6px 점)·`:453`(14px 사각)·`:458-463`(92×26·▲▼ 16px)
        assert_eq!(RADIO_SIZE, 14.0);
        assert_eq!(RADIO_DOT, 6.0);
        assert_eq!(CHECK_SIZE, 14.0);
        assert_eq!(MARK_GAP, 8.0);
        assert_eq!(SPINNER_WIDTH, 92.0);
        assert_eq!(SPINNER_HEIGHT, 26.0);
        assert_eq!(SPINNER_ARROW_WIDTH, 16.0);
    }
}
