use windows::Win32::Foundation::FreeLibrary;
use windows::Win32::System::LibraryLoader::{
    FindResourceExW, LOAD_LIBRARY_AS_DATAFILE, LOAD_LIBRARY_AS_IMAGE_RESOURCE, LoadLibraryExW,
    LoadResource, LockResource, SizeofResource,
};
use windows::core::{HSTRING, PCWSTR};

const RT_MANIFEST: u16 = 24;
const MANIFEST_ID: u16 = 1;
const LANG_NEUTRAL: u16 = 0;

fn neutral_manifest(exe: &str) -> Option<String> {
    let path = HSTRING::from(exe);
    let flags = LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE;
    // SAFETY: 데이터 파일로만 연 모듈에서 리소스를 읽고 같은 함수 안에서 닫는다
    unsafe {
        let module = LoadLibraryExW(&path, None, flags).ok()?;
        let found = FindResourceExW(
            Some(module),
            PCWSTR(RT_MANIFEST as usize as *const u16),
            PCWSTR(MANIFEST_ID as usize as *const u16),
            LANG_NEUTRAL,
        );
        let text = if found.is_invalid() {
            None
        } else {
            let size = SizeofResource(Some(module), found) as usize;
            LoadResource(Some(module), found).ok().and_then(|data| {
                let ptr = LockResource(data) as *const u8;
                (!ptr.is_null()).then(|| {
                    String::from_utf8_lossy(std::slice::from_raw_parts(ptr, size)).into_owned()
                })
            })
        };
        let _ = FreeLibrary(module);
        text
    }
}

#[test]
fn 실행_파일의_언어_중립_매니페스트는_앱_것이다() {
    let manifest = neutral_manifest(env!("CARGO_BIN_EXE_moa"))
        .expect("RT_MANIFEST id 1 언어 중립 리소스가 없다");
    assert!(manifest.contains("longPathAware"), "{manifest}");
    assert!(manifest.contains("PerMonitorV2"), "{manifest}");
}
