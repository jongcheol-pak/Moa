use std::path::Path;

const DOC_LINE_CEILING: usize = 7619;

fn doc_lines(dir: &Path) -> usize {
    let mut total = 0;
    for entry in std::fs::read_dir(dir).expect("src 폴더를 읽지 못했다") {
        let path = entry.expect("폴더 항목").path();
        if path.is_dir() {
            total += doc_lines(&path);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            let text = std::fs::read_to_string(&path).expect("소스를 읽지 못했다");
            total += text
                .lines()
                .map(str::trim_start)
                .filter(|line| line.starts_with("///") && !line.starts_with("////"))
                .count();
        }
    }
    total
}

#[test]
fn 소스의_doc_주석_줄이_늘지_않는다() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let count = doc_lines(&src);
    assert!(
        count <= DOC_LINE_CEILING,
        "src 의 `///` doc 줄이 {count}줄로 상한 {DOC_LINE_CEILING}줄을 넘었다 — 바이너리 crate 라 공개 API doc 예외가 없다. 이름·시그니처가 말하는 것을 옮긴 doc 이나 결정 해명 doc 을 새로 달았으면 지우고 이유는 커밋 본문에 적는다. doc 을 지워 줄이 줄었으면 이 상수를 그 값으로 낮춘다"
    );
}
