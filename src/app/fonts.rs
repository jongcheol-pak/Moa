//! 설치된 글꼴 조회 (FR-48).
//!
//! 파일시스템 열거(`fs`)도 화면(`ui`)도 아닌 **앱 환경 조회**라 여기에 둔다
//! (`app::theme`이 `DwmSetWindowAttribute`를 쓰는 것과 같은 자리).
use windows::Win32::Foundation::LPARAM;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DEFAULT_PITCH, DeleteDC, ENUMLOGFONTEXW, EnumFontFamiliesExW, FF_DONTCARE,
    HANGUL_CHARSET, LOGFONTW, TEXTMETRICW,
};

/// `LOGFONTW.lfFaceName`의 칸 수 — Win32가 정한 상한(널 종단 포함 32)
const FACE_NAME_LEN: usize = 32;

/// 한글 문자셋을 가진 글꼴 이름을 가나다순으로 — 한글 글리프가 없는 글꼴(`Wingdings` 등)을
/// 고르면 파일명과 화면 문구가 통째로 두부(□)가 된다 (사용자 결정)
pub fn hangul_face_names() -> Vec<String> {
    let mut names = enumerate_hangul_faces();
    names.sort();
    names.dedup();
    names
}

/// 한글 문자셋을 가진 글꼴 이름을 모은다 — "이 글꼴로 한글을 그릴 수 있는가"의 판정은
/// OS가 이미 해 두었으므로 그대로 쓴다 (1ms)
fn enumerate_hangul_faces() -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    // 안전성: DC는 이 함수 안에서 만들고 지운다. 콜백은 열거가 끝나기 전에만 불리므로
    // `names`를 가리키는 포인터가 그 사이에 무효가 되지 않는다
    unsafe {
        let hdc = CreateCompatibleDC(None);
        if hdc.is_invalid() {
            return names;
        }
        let request = LOGFONTW {
            lfCharSet: HANGUL_CHARSET,
            lfPitchAndFamily: DEFAULT_PITCH.0 | FF_DONTCARE.0,
            ..Default::default()
        };
        EnumFontFamiliesExW(
            hdc,
            &request,
            Some(collect_face),
            LPARAM(&mut names as *mut Vec<String> as isize),
            0,
        );
        let _ = DeleteDC(hdc);
    }
    names
}

/// `EnumFontFamiliesExW` 콜백 — 글꼴 하나마다 불린다.
///
/// # 안전성
/// `lparam`은 `enumerate_hangul_faces`가 넘긴 `&mut Vec<String>`이어야 하고,
/// 그 열거가 도는 동안에만 불린다
unsafe extern "system" fn collect_face(
    logfont: *const LOGFONTW,
    _metric: *const TEXTMETRICW,
    _font_type: u32,
    lparam: LPARAM,
) -> i32 {
    unsafe {
        let (Some(logfont), Some(names)) = (
            logfont.cast::<ENUMLOGFONTEXW>().as_ref(),
            (lparam.0 as *mut Vec<String>).as_mut(),
        ) else {
            // 계속 열거한다 — 항목 하나를 못 읽었다고 나머지를 버릴 이유가 없다
            return 1;
        };
        let face = &logfont.elfLogFont.lfFaceName;
        let len = face
            .iter()
            .position(|&ch| ch == 0)
            .unwrap_or(FACE_NAME_LEN.min(face.len()));
        let name = String::from_utf16_lossy(&face[..len]);
        // `@`로 시작하는 것은 세로쓰기용 이름이다 — 같은 글꼴이 두 벌로 보이고
        // 가로쓰기 화면에서 고를 이유가 없다
        if !name.is_empty() && !name.starts_with('@') {
            names.push(name);
        }
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 한글_글꼴만_목록에_담긴다() {
        let fonts = hangul_face_names();
        assert!(
            fonts.iter().any(|name| name == "맑은 고딕"),
            "맑은 고딕이 없다: {fonts:?}"
        );
        for excluded in ["Wingdings", "Webdings", "Marlett"] {
            assert!(
                !fonts.iter().any(|name| name == excluded),
                "한글이 없는 {excluded}이 목록에 있다"
            );
        }
        assert!(
            !fonts.iter().any(|name| name.starts_with('@')),
            "세로쓰기 이름이 남아 있다"
        );
    }

    #[test]
    fn 모음_글꼴도_목록에_남는다() {
        let fonts = hangul_face_names();
        for name in ["굴림", "굴림체", "돋움", "바탕"] {
            assert!(
                fonts.iter().any(|font| font == name),
                "모음 글꼴 {name}이 목록에서 빠졌다"
            );
        }
    }

    #[test]
    fn 이름은_가나다순이고_겹치지_않는다() {
        let fonts = hangul_face_names();
        let mut sorted = fonts.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(fonts, sorted);
    }
}
