//! 패널 테스트 — 탐색·탭·원격·목록 조작을 한자리에서 검증한다.
//!
//! 본체(`ui::panel`)의 자식 모듈이라 그 파일의 비공개 항목에 그대로 닿는다.

use super::*;
use crate::app::layout::PanelId;
use crate::app::workspace::WorkspaceId;
use crate::remote::sites::SiteStore;
use crate::remote::types::{RemotePath, SiteId};

/// 원격 항목 하나 — 여러 테스트가 함께 쓴다
fn remote_entry(name: &str, is_dir: bool) -> RemoteEntry {
    RemoteEntry {
        name: name.to_owned(),
        is_dir,
        is_symlink: false,
        link_target: None,
        size: 0,
        modified: None,
        mode: None,
        owner: None,
    }
}

/// 사이트 하나를 등록하고 그 사이트의 원격 탭을 활성으로 둔 패널.
/// 단계별 화면(README §4·§5)이 실제 렌더 경로를 지나게 하는 준비다
fn remote_panel_in(phase: TabPhase) -> (PanelState, SiteStore) {
    let mut sites = SiteStore::new();
    let site = sites.add("배포 서버");
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\테스트"));
    panel.tabs.add(crate::panel::tabs::TabState::remote(
        site,
        RemotePath::new("/var/www"),
    ));
    panel.attach_conn(ConnectionId(1));
    panel.set_phase_for(ConnectionId(1), &phase);
    (panel, sites)
}

#[test]
fn 폴더를_읽으면_종류_문자열은_워커가_미리_묻고_화면은_셸을_묻지_않는다() {
    // 확장자마다 첫 조회가 3~60ms라(2026-09-28 실측) UI 스레드가 목록을 반영하며 물으면 프레임이 멎는다
    let dir = std::env::temp_dir().join(format!("moa-ext-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("임시 폴더");
    std::fs::write(dir.join("a.zzqa"), b"").expect("파일");
    std::fs::write(dir.join("b.zzqb"), b"").expect("파일");
    let repaint = crate::ui::repaint::Repaint::noop();
    let mut icons = IconCache::new();
    let mut cache = crate::panel::dir_cache::DirCache::new();
    let mut panel = PanelState::new(dir.clone());

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    panel.poll(&repaint, &mut icons, &mut cache);
    while panel.load.is_loading() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(10));
        panel.poll(&repaint, &mut icons, &mut cache);
    }
    let _ = std::fs::remove_dir_all(&dir);

    assert!(!panel.load.is_loading(), "5초 안에 열거가 끝나지 않았다");
    assert_eq!(panel.list.counts(), (0, 2), "두 파일이 목록에 서지 않았다");
    assert_eq!(
        icons.type_queries(),
        0,
        "UI 스레드가 종류 문자열을 셸에 직접 물었다 — 워커가 미리 묻지 않았다"
    );
}

#[test]
fn 같은_열거기로_다시_읽으면_이미_물은_확장자는_다시_묻지_않는다() {
    // 감시 갱신·F5마다 확장자마다 셸을 다시 물으면 첫 조각이 그만큼 늦고 그동안 전역 셸
    // 잠금을 쥔다 — 앞 열거가 이미 받아 온 확장자는 건너뛴다
    let dir = std::env::temp_dir().join(format!("moa-ext-again-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("임시 폴더");
    std::fs::write(dir.join("a.zzqc"), b"").expect("파일");
    std::fs::write(dir.join("b.zzqd"), b"").expect("파일");
    let repaint = crate::ui::repaint::Repaint::noop();
    let mut load = DirLoad::new();

    let drain = |load: &mut DirLoad| -> Vec<String> {
        load.start(dir.clone(), &repaint);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while load.is_loading() && std::time::Instant::now() < deadline {
            if load.poll().is_none() {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
        assert!(!load.is_loading(), "5초 안에 열거가 끝나지 않았다");
        let mut exts: Vec<String> = load
            .take_ext_infos()
            .into_iter()
            .map(|info| info.ext)
            .collect();
        exts.sort();
        exts
    };
    let first = drain(&mut load);
    let second = drain(&mut load);
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(first, vec!["zzqc".to_owned(), "zzqd".to_owned()]);
    assert!(
        second.is_empty(),
        "이미 받은 확장자를 다시 물었다: {second:?}"
    );
}

/// 배치 하나를 만든다 — 이름만 다른 파일 항목
fn batch(names: &[&str]) -> Vec<crate::fs::enumerate::FileEntry> {
    names
        .iter()
        .map(|name| {
            let mut wide: Vec<u16> = name.encode_utf16().collect();
            wide.push(0);
            crate::fs::enumerate::FileEntry {
                name: wide.into(),
                is_dir: false,
                size: 0,
                modified: 0,
                attributes: 0,
                location: None,
            }
        })
        .collect()
}

/// 캐시 적중 시험 한 벌 — 목록 캐시·아이콘 캐시·컨텍스트를 함께 세운다
fn cache_fixture() -> (
    crate::ui::repaint::Repaint,
    IconCache,
    crate::panel::dir_cache::DirCache,
) {
    (
        crate::ui::repaint::Repaint::noop(),
        IconCache::new(),
        crate::panel::dir_cache::DirCache::new(),
    )
}

#[test]
fn 캐시가_있으면_그_자리에서_목록과_경로가_함께_옮겨간다() {
    // FR-68 — 다시 들어간 폴더는 자리표시 없이 즉시 선다
    let (ctx, mut icons, mut cache) = cache_fixture();
    let target = std::path::PathBuf::from(r"C:\캐시곳");
    // 캐시에는 `..` 줄이 포함된 최종 목록이 담긴다(계획 D7)
    cache.put(&target, &batch(&["..", "a.txt"]));

    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\원래곳"));
    panel.start_load(target.clone(), PendingNav::Push, &ctx);
    panel.try_cache_hit(&mut icons, &mut cache);

    assert_eq!(panel.dir(), target, "캐시가 있는데 커밋되지 않았다");
    assert_eq!(panel.list.len(), 2, "`..`를 다시 붙여 목록이 늘었다");
    assert!(panel.optimistic.is_some(), "되돌릴 자리를 챙기지 않았다");
}

#[test]
fn 이미_그_폴더를_그리고_있으면_캐시를_쓰지_않는다() {
    // F5·감시 갱신·숨김 토글이 같은 폴더를 다시 읽는 길 — 그 목적이 최신 상태 확인이다
    let (ctx, mut icons, mut cache) = cache_fixture();
    let target = std::path::PathBuf::from(r"C:\보던곳");
    cache.put(&target, &batch(&["a.txt"]));

    let mut panel = PanelState::new(target.clone());
    panel.pending_dir = target.clone();
    panel.pending_nav = PendingNav::None;
    panel.apply_enumerated(
        EnumOutcome::Ok(batch(&["a.txt", "b.txt"])),
        &mut icons,
        &mut cache,
        &ctx,
    );
    let before = panel.list.len();

    panel.start_load(target.clone(), PendingNav::None, &ctx);
    panel.try_cache_hit(&mut icons, &mut cache);
    assert!(
        panel.optimistic.is_none(),
        "같은 폴더를 다시 읽는데 캐시를 썼다"
    );
    assert_eq!(panel.list.len(), before, "목록이 캐시로 덮였다");
}

#[test]
fn 탭을_전환해_같은_경로를_다시_읽어도_캐시가_적중한다() {
    // `reload_active_tab`은 활성 탭을 **바꾼 뒤** 그 탭의 committed 경로로 다시 읽는다 —
    // 그 순간 `pending_dir == dir()`이 된다. 적중 판정을 커밋된 경로로 재면 이 길이 새고,
    // 그러면 캐시가 가장 잦은 경로(탭 전환)를 놓친다
    let (ctx, mut icons, mut cache) = cache_fixture();
    let other = std::path::PathBuf::from(r"C:\다른탭곳");
    let target = std::path::PathBuf::from(r"C:\돌아올곳");
    cache.put(&target, &batch(&["..", "a.txt"]));

    // 지금 그려져 있는 것은 다른 폴더의 목록이다
    let mut panel = PanelState::new(other.clone());
    panel.pending_dir = other.clone();
    panel.pending_nav = PendingNav::None;
    panel.apply_enumerated(
        EnumOutcome::Ok(batch(&["b.txt", "c.txt", "d.txt"])),
        &mut icons,
        &mut cache,
        &ctx,
    );

    // 탭이 바뀌어 그 탭의 경로가 커밋된 뒤, 같은 경로로 다시 읽는다
    panel.tabs.active_mut().set_committed(target.clone());
    panel.start_load(target.clone(), PendingNav::None, &ctx);
    assert_eq!(
        panel.dir(),
        target,
        "시험 전제 — 커밋된 경로와 대기 경로가 같다"
    );

    panel.try_cache_hit(&mut icons, &mut cache);
    assert!(
        panel.optimistic.is_some(),
        "탭 전환 경로가 캐시를 타지 못했다"
    );
    assert_eq!(panel.list.len(), 2, "캐시 목록이 서지 않았다");
}

#[test]
fn 원격_탭을_거쳐_돌아와도_캐시가_적중한다() {
    // 적중 판정을 `list.dir()`만으로 하면 이 경로가 샌다 — `clear_entries`가 그 필드를
    // 갱신하지 않아 목록이 빈 채 폴더만 남고, 그러면 미적중으로 판정돼 자리표시가 뜬다
    let (ctx, mut icons, mut cache) = cache_fixture();
    let target = std::path::PathBuf::from(r"C:\오갈곳");
    cache.put(&target, &batch(&["..", "a.txt"]));

    let mut panel = PanelState::new(target.clone());
    panel.pending_dir = target.clone();
    panel.pending_nav = PendingNav::None;
    panel.apply_enumerated(
        EnumOutcome::Ok(batch(&["a.txt"])),
        &mut icons,
        &mut cache,
        &ctx,
    );
    // 원격 탭으로 옮겨 간 상태 — 목록은 비지만 그려 둔 폴더 이름은 남는다
    panel.list.clear_entries();

    panel.start_load(target.clone(), PendingNav::None, &ctx);
    panel.try_cache_hit(&mut icons, &mut cache);
    assert!(
        panel.optimistic.is_some(),
        "원격을 거쳐 돌아온 탭이 캐시를 타지 못했다"
    );
    assert_eq!(panel.list.len(), 2);
}

#[test]
fn 캐시로_옮긴_폴더가_없으면_앞으로_가기_목록까지_되돌린다() {
    // FR-68 — `History::push`가 앞으로 가기 목록을 자르므로 스냅샷 복원만이 되살린다
    let (ctx, mut icons, mut cache) = cache_fixture();
    let start = std::path::PathBuf::from(r"C:\처음곳");
    let mut panel = PanelState::new(start.clone());
    panel
        .tabs
        .active_mut()
        .history
        .push(std::path::PathBuf::from(r"C:\뒤곳"));
    panel.tabs.active_mut().history.back();
    assert!(
        panel.tabs.active().history.can_forward(),
        "시험 전제를 잘못 세웠다"
    );

    let ghost = std::path::PathBuf::from(r"C:\사라진곳");
    cache.put(&ghost, &batch(&["a.txt"]));
    panel.start_load(ghost.clone(), PendingNav::Push, &ctx);
    panel.try_cache_hit(&mut icons, &mut cache);
    assert_eq!(panel.dir(), ghost);
    assert!(
        !panel.tabs.active().history.can_forward(),
        "push가 자르지 않았다"
    );

    panel.apply_enumerated(EnumOutcome::NotFound, &mut icons, &mut cache, &ctx);
    assert_eq!(panel.dir(), start, "직전 폴더로 되돌아가지 않았다");
    assert!(
        panel.tabs.active().history.can_forward(),
        "앞으로 가기 목록이 되살아나지 않았다"
    );
    assert!(cache.get(&ghost).is_none(), "없는 폴더의 캐시가 남았다");
}

#[test]
fn 되돌린_뒤_다시_건_열거가_끝나도_빈_경로로_커밋되지_않는다() {
    // 되돌리기는 직전 폴더로 **새 열거를 건다** — 그 요청의 대상이 `pending_dir`인데
    // 되돌린 직후 그것을 비우면, 그 열거가 끝났을 때 `mem::take`가 빈 경로를 꺼내
    // 방금 되돌려 놓은 커밋을 덮는다(리뷰가 잡은 결함의 회귀 시험)
    let (ctx, mut icons, mut cache) = cache_fixture();
    let start = std::path::PathBuf::from(r"C:\돌아갈곳");
    let ghost = std::path::PathBuf::from(r"C:\없어진곳");
    cache.put(&ghost, &batch(&["a.txt"]));

    let mut panel = PanelState::new(start.clone());
    panel.start_load(ghost.clone(), PendingNav::Push, &ctx);
    panel.try_cache_hit(&mut icons, &mut cache);
    panel.apply_enumerated(EnumOutcome::NotFound, &mut icons, &mut cache, &ctx);
    assert_eq!(panel.dir(), start, "되돌아가지 않았다");

    // 되돌리기가 건 열거가 성공해 도착한다
    panel.apply_enumerated(
        EnumOutcome::Ok(batch(&["x.txt"])),
        &mut icons,
        &mut cache,
        &ctx,
    );
    assert_eq!(panel.dir(), start, "재열거 완료가 빈 경로를 커밋했다");
}

#[test]
fn 되돌릴_때_사라진_폴더의_목록을_남기지_않는다() {
    // 경로·히스토리만 되돌리면 되돌아간 폴더 이름 아래 **사라진 폴더의 항목**이 그대로 남아
    // 주소창·트리가 가리키는 곳과 목록이 갈린다 — 이 앱이 결함으로 못 박아 둔 형태다
    let (ctx, mut icons, mut cache) = cache_fixture();
    let start = std::path::PathBuf::from(r"C:\남은곳");
    let ghost = std::path::PathBuf::from(r"C:\지워진곳");
    cache.put(&ghost, &batch(&["..", "유령.txt"]));

    let mut panel = PanelState::new(start.clone());
    panel.start_load(ghost.clone(), PendingNav::Push, &ctx);
    panel.try_cache_hit(&mut icons, &mut cache);
    assert_eq!(panel.list.len(), 2, "캐시 목록이 서지 않았다");

    panel.apply_enumerated(EnumOutcome::NotFound, &mut icons, &mut cache, &ctx);
    assert_eq!(panel.dir(), start);
    assert_eq!(panel.list.len(), 0, "사라진 폴더의 목록이 남았다");
}

#[test]
fn 되돌릴_때_직전_폴더가_캐시에_있으면_그_목록이_즉시_선다() {
    // 되돌아간 자리도 캐시가 있으면 자리표시 없이 바로 그린다
    let (ctx, mut icons, mut cache) = cache_fixture();
    let start = std::path::PathBuf::from(r"C:\담긴곳");
    let ghost = std::path::PathBuf::from(r"C:\없앤곳");
    cache.put(&start, &batch(&["..", "a.txt", "b.txt"]));
    cache.put(&ghost, &batch(&["..", "유령.txt"]));

    let mut panel = PanelState::new(start.clone());
    panel.start_load(ghost.clone(), PendingNav::Push, &ctx);
    panel.try_cache_hit(&mut icons, &mut cache);
    panel.apply_enumerated(EnumOutcome::NotFound, &mut icons, &mut cache, &ctx);

    assert_eq!(panel.dir(), start);
    assert_eq!(
        panel.list.len(),
        3,
        "되돌아간 폴더의 캐시 목록이 서지 않았다"
    );
}

#[test]
fn 캐시로_옮긴_뒤_실제_결과가_와도_히스토리는_한_번만_늘어난다() {
    // 계획 D6 — 이른 커밋이 히스토리를 쌓고, 뒤이어 오는 완료 조각은 `pending_nav`가
    // `None`이라 재적용뿐이어야 한다. 두 번 쌓이면 뒤로 가기를 두 번 눌러야 원래로 돌아간다
    let (ctx, mut icons, mut cache) = cache_fixture();
    let start = std::path::PathBuf::from(r"C:\처음곳");
    let target = std::path::PathBuf::from(r"C:\옮길곳");
    cache.put(&target, &batch(&["..", "a.txt"]));

    let mut panel = PanelState::new(start.clone());
    panel.start_load(target.clone(), PendingNav::Push, &ctx);
    panel.try_cache_hit(&mut icons, &mut cache);
    panel.apply_enumerated(
        EnumOutcome::Ok(batch(&["a.txt"])),
        &mut icons,
        &mut cache,
        &ctx,
    );

    let history = &mut panel.tabs.active_mut().history;
    assert_eq!(
        history.back().cloned(),
        Some(start),
        "뒤로 한 번에 처음 자리로 돌아가지 않았다"
    );
    assert!(!history.can_back(), "히스토리에 같은 이동이 두 번 쌓였다");
}

#[test]
fn 캐시_적중이_끝난_뒤에는_무관한_폴더의_없음이_히스토리를_되감지_않는다() {
    // `optimistic`을 결과 갈래 끝에서 내리지 않으면, 그 상태가 남아 **나중에 다른 폴더가**
    // 없을 때 옛 스냅샷으로 되감긴다
    let (ctx, mut icons, mut cache) = cache_fixture();
    let start = std::path::PathBuf::from(r"C:\맨처음곳");
    let target = std::path::PathBuf::from(r"C:\거쳐간곳");
    cache.put(&target, &batch(&["..", "a.txt"]));

    let mut panel = PanelState::new(start.clone());
    panel.start_load(target.clone(), PendingNav::Push, &ctx);
    panel.try_cache_hit(&mut icons, &mut cache);
    panel.apply_enumerated(
        EnumOutcome::Ok(batch(&["a.txt"])),
        &mut icons,
        &mut cache,
        &ctx,
    );
    assert!(
        panel.optimistic.is_none(),
        "결과를 받고도 낙관 상태가 남았다"
    );

    // 이제 캐시와 무관한 폴더로 가려는데 그것이 없다 — 제자리를 지켜야 한다
    panel.start_load(
        std::path::PathBuf::from(r"C:\생판다른곳"),
        PendingNav::Push,
        &ctx,
    );
    panel.apply_enumerated(EnumOutcome::NotFound, &mut icons, &mut cache, &ctx);
    assert_eq!(
        panel.dir(),
        target,
        "무관한 폴더의 없음이 옛 스냅샷으로 되감았다"
    );
}

#[test]
fn 읽지_못한_폴더는_되돌리지_않되_캐시를_버린다() {
    // 권한·네트워크 실패는 폴더가 실재하는 경우다 — 그 자리에 머물러 사유를 보이는 것이 종전 규칙
    let (ctx, mut icons, mut cache) = cache_fixture();
    let target = std::path::PathBuf::from(r"C:\막힌곳");
    cache.put(&target, &batch(&["a.txt"]));
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\원래곳"));
    panel.start_load(target.clone(), PendingNav::Push, &ctx);
    panel.try_cache_hit(&mut icons, &mut cache);

    panel.apply_enumerated(EnumOutcome::AccessDenied, &mut icons, &mut cache, &ctx);
    assert_eq!(panel.dir(), target, "읽지 못했다고 되돌아갔다");
    assert!(cache.get(&target).is_none(), "낡은 캐시가 남았다");
}

#[test]
fn 확정된_목록만_캐시에_담긴다() {
    // 중간 조각을 담으면 다음 재진입이 잘린 목록으로 즉시 선다
    let (ctx, mut icons, mut cache) = cache_fixture();
    let target = std::path::PathBuf::from(r"C:\담을곳");
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\원래곳"));
    panel.pending_dir = target.clone();
    panel.pending_nav = PendingNav::None;

    panel.apply_partial(batch(&["a.txt"]), &mut icons);
    assert!(cache.get(&target).is_none(), "중간 조각이 캐시에 담겼다");

    panel.apply_enumerated(
        EnumOutcome::Ok(batch(&["b.txt"])),
        &mut icons,
        &mut cache,
        &ctx,
    );
    // `..` + a + b
    assert_eq!(cache.get(&target).map(<[_]>::len), Some(3));
}

#[test]
fn 캐시로_그린_뒤_도착한_배치는_목록을_줄이지_않는다() {
    // 캐시 임계(5000)와 배치 임계(2000) 사이 구간 — 두 기능에 함께 걸린다.
    // 중간 조각을 그대로 반영하면 목록이 줄었다가 다시 늘어난다
    let (ctx, mut icons, mut cache) = cache_fixture();
    let target = std::path::PathBuf::from(r"C:\겹치는곳");
    cache.put(&target, &batch(&["..", "a.txt", "b.txt", "c.txt"]));
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\원래곳"));
    panel.start_load(target.clone(), PendingNav::Push, &ctx);
    panel.try_cache_hit(&mut icons, &mut cache);
    assert_eq!(panel.list.len(), 4);

    // 실제 열거의 첫 배치가 도착 — 그리지 않고 모아 둔다
    panel.apply_partial(batch(&["a.txt", "b.txt"]), &mut icons);
    assert_eq!(panel.list.len(), 4, "배치가 목록을 줄였다");

    // 완료 조각에서 모아 둔 것과 잔여분을 합쳐 한 번에 갈아 끼운다
    panel.apply_enumerated(
        EnumOutcome::Ok(batch(&["c.txt"])),
        &mut icons,
        &mut cache,
        &ctx,
    );
    assert_eq!(panel.list.len(), 4, "합쳐 넣은 목록이 어긋났다");
}

fn sample_thumb() -> crate::fs::thumbnail::ThumbnailImage {
    crate::fs::thumbnail::ThumbnailImage {
        width: 2,
        height: 2,
        rgba: vec![255; 16],
    }
}

#[test]
fn 썸네일을_청한_프레임은_결과를_거둘_다음_프레임을_잡는다() {
    // 같은 프레임의 `poll_thumbnails`는 그리기보다 먼저 돌아 방금 나간 요청을 모른다
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    assert_eq!(panel.thumb_wakeup(), None, "청한 것이 없는데 깨운다");
    panel.thumbs.request_at(
        std::path::Path::new(r"C:\Users\새것.jpg"),
        crate::fs::enumerate::FileStamp::default(),
        std::time::Instant::now(),
    );
    assert_eq!(panel.thumb_wakeup(), Some(THUMB_POLL_INTERVAL));
}

#[test]
fn 열_차례가_세션을_왕복한다() {
    // FR-4 — 이 왕복이 끊기면 재시작할 때마다 기본 차례로 돌아간다
    let saved = crate::ui::session::PanelTabs {
        tabs: vec![crate::ui::session::TabSpec::Local(
            std::path::PathBuf::from(r"C:\"),
        )],
        column_order: vec!["modified".into(), "name".into()],
        ..Default::default()
    };
    let panel = PanelState::from_tabs(&saved).expect("탭이 있으니 되살아난다");
    let round = panel.to_tabs();
    // 빠진 키는 기본 차례대로 뒤에 채워진다
    assert_eq!(
        round.column_order,
        vec![
            "modified",
            "name",
            "size",
            "type",
            "permissions",
            "owner",
            "location"
        ]
    );
}

#[test]
fn 저장된_열_차례가_없으면_기본_차례로_연다() {
    let saved = crate::ui::session::PanelTabs {
        tabs: vec![crate::ui::session::TabSpec::Local(
            std::path::PathBuf::from(r"C:\"),
        )],
        ..Default::default()
    };
    let panel = PanelState::from_tabs(&saved).expect("탭이 있으니 되살아난다");
    assert_eq!(
        panel.to_tabs().column_order,
        vec![
            "name",
            "size",
            "type",
            "modified",
            "permissions",
            "owner",
            "location"
        ]
    );
}

#[test]
fn 정렬_기준과_방향이_세션을_왕복한다() {
    // FR-4 — 이 왕복이 끊기면 재시작할 때마다 이름 오름차순으로 되돌아간다
    let saved = crate::ui::session::PanelTabs {
        tabs: vec![crate::ui::session::TabSpec::Local(
            std::path::PathBuf::from(r"C:\"),
        )],
        active_tab: 0,
        columns: Vec::new(),
        view_mode: "tiles".into(),
        tab_view_modes: Vec::new(),
        sort_key: "size".into(),
        sort_ascending: false,
        column_order: vec!["modified".into(), "name".into()],
    };
    let panel = PanelState::from_tabs(&saved).expect("탭이 있으니 되살아난다");
    let round = panel.to_tabs();
    assert_eq!(round.sort_key, "size");
    assert!(!round.sort_ascending);
    assert_eq!(round.view_mode, "tiles", "보기 모드도 함께 살아 있다");
}

#[test]
fn 저장된_정렬이_없으면_이름_오름차순으로_연다() {
    // 정렬을 한 번도 저장한 적 없는 옛 세션 (FR-4 acceptance ⓒ)
    let saved = crate::ui::session::PanelTabs {
        tabs: vec![crate::ui::session::TabSpec::Local(
            std::path::PathBuf::from(r"C:\"),
        )],
        ..Default::default()
    };
    let panel = PanelState::from_tabs(&saved).expect("탭이 있으니 되살아난다");
    let round = panel.to_tabs();
    assert_eq!(round.sort_key, "name");
    assert!(round.sort_ascending);
}

#[test]
fn 모르는_정렬_키가_담겨_있어도_기본값으로_연다() {
    // 손으로 고친 설정 파일 대비 (FR-4 acceptance ⓓ)
    let saved = crate::ui::session::PanelTabs {
        tabs: vec![crate::ui::session::TabSpec::Local(
            std::path::PathBuf::from(r"C:\"),
        )],
        sort_key: "없는_기준".into(),
        sort_ascending: false,
        ..Default::default()
    };
    let panel = PanelState::from_tabs(&saved).expect("탭이 있으니 되살아난다");
    assert_eq!(panel.to_tabs().sort_key, "name");
}

#[test]
fn 보기_모드를_바꿔도_정렬은_유지된다() {
    // D3 — 정렬은 패널당 하나이고 보기 모드마다 따로 기억하지 않는다 (FR-23)
    let saved = crate::ui::session::PanelTabs {
        tabs: vec![crate::ui::session::TabSpec::Local(
            std::path::PathBuf::from(r"C:\"),
        )],
        sort_key: "modified".into(),
        sort_ascending: false,
        ..Default::default()
    };
    let mut panel = PanelState::from_tabs(&saved).expect("탭이 있으니 되살아난다");
    panel.set_view_mode(ViewMode::LargeIcons);
    let round = panel.to_tabs();
    assert_eq!(round.sort_key, "modified");
    assert!(!round.sort_ascending);
}

#[test]
fn 보기_모드는_패널을_거쳐_목록까지_전달된다() {
    // 상태 줄 보기 팝업에서 고른 모드가 닿는 지점이다 — 여기서 끊기면 팝업에서 골라도
    // 목록은 이전 모드로 그려진다 (FR-23)
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\"));
    assert_eq!(panel.view_mode(), ViewMode::Details);
    panel.set_view_mode(ViewMode::SmallIcons);
    assert_eq!(panel.view_mode(), ViewMode::SmallIcons);
}

#[test]
fn 보기_모드는_패널마다_독립이다() {
    // 한 패널에서 바꾼 모드가 다른 패널에 번지면 "패널마다 독립"(FR-23)이 깨진다
    let mut first = PanelState::new(std::path::PathBuf::from(r"C:\"));
    let second = PanelState::new(std::path::PathBuf::from(r"D:\"));
    first.set_view_mode(ViewMode::Tiles);
    assert_eq!(first.view_mode(), ViewMode::Tiles);
    assert_eq!(
        second.view_mode(),
        ViewMode::Details,
        "다른 패널까지 바뀌었다"
    );
}

#[test]
fn 보기_모드는_탭마다_따로_기억된다() {
    // 탭을 오갈 때마다 보기가 한쪽으로 쏠리면 "탭마다 따로"가 깨진다
    let repaint = crate::ui::repaint::Repaint::noop();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\"));
    panel.set_view_mode(ViewMode::Tiles);
    panel.handle_tab(TabAction::New, &repaint);
    panel.set_view_mode(ViewMode::List);

    panel.handle_tab(TabAction::Switch(0), &repaint);
    assert_eq!(panel.view_mode(), ViewMode::Tiles, "첫 탭의 보기가 아니다");
    panel.handle_tab(TabAction::Switch(1), &repaint);
    assert_eq!(panel.view_mode(), ViewMode::List, "둘째 탭의 보기가 아니다");
}

#[test]
fn 새_탭은_보고_있던_탭의_보기를_잇는다() {
    // 아이콘 보기로 보다가 새 탭을 열 때마다 자세히로 돌아가면 매번 다시 바꿔야 한다
    let repaint = crate::ui::repaint::Repaint::noop();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\"));
    panel.set_view_mode(ViewMode::LargeIcons);
    panel.handle_tab(TabAction::New, &repaint);
    assert_eq!(panel.view_mode(), ViewMode::LargeIcons, "새 탭");

    panel.set_view_mode(ViewMode::Content);
    panel.open_remote_tab(SiteId(1), RemotePath::root());
    assert_eq!(panel.view_mode(), ViewMode::Content, "새 원격 탭");
    // 이은 뒤에는 따로 논다 — 원격 탭에서 바꿔도 앞 탭은 그대로다
    panel.set_view_mode(ViewMode::SmallIcons);
    panel.handle_tab(TabAction::Switch(1), &repaint);
    assert_eq!(panel.view_mode(), ViewMode::Content, "앞 탭까지 바뀌었다");
}

#[test]
fn 보던_탭을_닫으면_남은_탭의_보기로_돌아간다() {
    let repaint = crate::ui::repaint::Repaint::noop();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\"));
    panel.set_view_mode(ViewMode::Tiles);
    panel.handle_tab(TabAction::New, &repaint);
    panel.set_view_mode(ViewMode::List);

    panel.handle_tab(TabAction::Close(1), &repaint);
    assert_eq!(panel.view_mode(), ViewMode::Tiles);
}

#[test]
fn 탭별_보기가_없는_옛_세션은_패널_보기를_모든_탭에_준다() {
    // 탭별 저장 이전의 파일로 재시작해도 지금 보이던 대로 살아나야 한다
    let repaint = crate::ui::repaint::Repaint::noop();
    let saved = crate::ui::session::PanelTabs {
        tabs: vec![
            crate::ui::session::TabSpec::Local(std::path::PathBuf::from(r"C:\")),
            crate::ui::session::TabSpec::Local(std::path::PathBuf::from(r"D:\")),
        ],
        view_mode: "tiles".into(),
        ..Default::default()
    };
    let mut panel = PanelState::from_tabs(&saved).expect("탭이 있으니 되살아난다");
    assert_eq!(panel.view_mode(), ViewMode::Tiles);
    panel.handle_tab(TabAction::Switch(1), &repaint);
    assert_eq!(
        panel.view_mode(),
        ViewMode::Tiles,
        "둘째 탭이 패널 보기를 받지 못했다"
    );
}

#[test]
fn 탭별_보기가_있으면_그것이_이기고_다시_저장된다() {
    let repaint = crate::ui::repaint::Repaint::noop();
    let saved = crate::ui::session::PanelTabs {
        tabs: vec![
            crate::ui::session::TabSpec::Local(std::path::PathBuf::from(r"C:\")),
            crate::ui::session::TabSpec::Local(std::path::PathBuf::from(r"D:\")),
        ],
        active_tab: 1,
        view_mode: "tiles".into(),
        // 둘째 탭은 비었다 — 패널 값으로 대신한다
        tab_view_modes: vec!["list".into(), String::new()],
        ..Default::default()
    };
    let mut panel = PanelState::from_tabs(&saved).expect("탭이 있으니 되살아난다");
    assert_eq!(panel.view_mode(), ViewMode::Tiles, "활성 탭");
    panel.handle_tab(TabAction::Switch(0), &repaint);
    assert_eq!(panel.view_mode(), ViewMode::List, "탭별 값이 이기지 못했다");

    let round = panel.to_tabs();
    assert_eq!(round.tab_view_modes, ["list", "tiles"]);
    assert_eq!(round.view_mode, "list", "패널 값은 활성 탭의 것이다");
}

#[test]
fn 보기를_바꾼_적_없는_탭도_제_보기로_돌아온다() {
    // 첫 탭이 등록되지 않으면 돌아올 때 "지금 목록이 쓰는 모드"(= 다른 탭의 것)를 받는다
    let repaint = crate::ui::repaint::Repaint::noop();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\"));
    let untouched = panel.view_mode();
    panel.handle_tab(TabAction::New, &repaint);
    panel.set_view_mode(ViewMode::List);

    panel.handle_tab(TabAction::Switch(0), &repaint);
    assert_eq!(panel.view_mode(), untouched);
}

#[test]
fn 원격_목록의_첫_줄은_언제나_상위_이동이다() {
    // 서버가 `..`를 주기도 하고 안 주기도 한다 — 화면은 어느 쪽이든 같아야 한다 (plan T9 ③)
    fn entry(name: &str, is_dir: bool) -> RemoteEntry {
        RemoteEntry {
            name: name.to_owned(),
            is_dir,
            is_symlink: false,
            link_target: None,
            size: 0,
            modified: None,
            mode: None,
            owner: None,
        }
    }

    let 없는_경우 = with_parent_first(vec![entry("public_html", true), entry("a.txt", false)]);
    let names: Vec<&str> = 없는_경우.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, vec!["..", "public_html", "a.txt"]);

    let 있는_경우 = with_parent_first(vec![
        entry("..", true),
        entry("public_html", true),
        entry("..", true),
    ]);
    let names: Vec<&str> = 있는_경우.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, vec!["..", "public_html"], "`..`가 둘이 되면 안 된다");

    // 빈 폴더에도 상위 이동은 남는다
    assert_eq!(with_parent_first(Vec::new()).len(), 1);
}

/// 로컬 항목 하나 — 이름은 널 종단 UTF-16이라는 불변식을 지켜 만든다
fn local_entry(name: &str, is_dir: bool) -> FileEntry {
    FileEntry {
        name: name.encode_utf16().chain(std::iter::once(0)).collect(),
        is_dir,
        size: 0,
        modified: 0,
        attributes: 0,
        location: None,
    }
}

#[test]
fn 로컬_목록에도_상위_이동_줄이_붙는다() {
    // 사용자 보고(2026-08-13): 원격 목록에는 `..`가 있는데 로컬 목록에는 없었다
    let 보통_폴더 = with_local_parent_first(
        Path::new(r"C:\Program Files"),
        vec![local_entry("Android", true), local_entry("a.txt", false)],
    );
    let names: Vec<String> = 보통_폴더.iter().map(|e| e.name_string()).collect();
    assert_eq!(names, vec!["..", "Android", "a.txt"]);

    // 드라이브 루트에는 올라갈 곳이 없다 — 눌러도 아무 일 없는 줄을 두지 않는다
    let 루트 = with_local_parent_first(Path::new(r"C:\"), vec![local_entry("Windows", true)]);
    let names: Vec<String> = 루트.iter().map(|e| e.name_string()).collect();
    assert_eq!(names, vec!["Windows"]);

    // 열거가 `..`를 함께 주더라도 둘이 되지 않는다
    let 중복 = with_local_parent_first(
        Path::new(r"C:\Users"),
        vec![local_entry("..", true), local_entry("Public", true)],
    );
    let names: Vec<String> = 중복.iter().map(|e| e.name_string()).collect();
    assert_eq!(names, vec!["..", "Public"]);
}

#[test]
fn 원격_탭에서는_로컬_전용_작업이_일어나지_않는다() {
    // 열거·감시·썸네일·새 파일은 로컬에만 있는 일이다 (plan T9 ②)
    let repaint = crate::ui::repaint::Repaint::noop();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\테스트"));
    panel.tabs.add(crate::panel::tabs::TabState::remote(
        SiteId(1),
        RemotePath::new("/pub"),
    ));
    assert!(panel.is_remote(), "원격 탭이 활성이어야 한다");

    // 새 폴더·새 파일은 아무 일도 하지 않는다
    panel.new_folder(&repaint);
    panel.new_file(&repaint);
    assert!(
        !panel.create.is_running(),
        "원격 탭에서 로컬 생성이 시작됐다"
    );
    // 연결이 없는 원격 탭에서는 목록 요청도 나가지 않는다
    let manager = ConnectionManager::new(std::sync::Arc::new(|| {}));
    assert_eq!(
        panel.request_remote_list(WorkspaceId(0), PanelId(0), &manager),
        None
    );
}

#[test]
fn 한_패널에_로컬_탭과_원격_탭을_섞을_수_있다() {
    // 탭마다 자기 소스로 그려져야 한다 (plan T9 ⑤)
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\테스트"));
    panel.tabs.add(crate::panel::tabs::TabState::remote(
        SiteId(3),
        RemotePath::new("/var/www"),
    ));

    let sources = panel.tabs.sources();
    assert_eq!(sources.len(), 2);
    assert!(!sources[0].is_remote(), "첫 탭은 로컬이어야 한다");
    assert!(sources[1].is_remote(), "둘째 탭은 원격이어야 한다");
    assert_eq!(sources[1].site(), Some(SiteId(3)));
    assert_eq!(
        sources[1].remote_path().map(|p| p.as_str()),
        Some("/var/www")
    );

    // 로컬 탭으로 돌아오면 다시 로컬 전용 일이 열린다
    assert!(panel.tabs.switch(0));
    assert!(!panel.is_remote());
    assert_eq!(panel.dir(), std::path::Path::new(r"C:\테스트"));
}

/// 원격 탭 하나를 더해 활성으로 만든 패널
fn panel_with_remote_tab(path: &str) -> PanelState {
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\테스트"));
    panel.tabs.add(crate::panel::tabs::TabState::remote(
        SiteId(1),
        RemotePath::new(path),
    ));
    assert!(panel.is_remote(), "원격 탭이 활성이어야 한다");
    panel
}

#[test]
fn 원격_탭에서_새로_고침은_로컬_열거를_걸지_않는다() {
    let repaint = crate::ui::repaint::Repaint::noop();
    let mut panel = panel_with_remote_tab("/var/www");
    panel.refresh(&repaint);
    assert!(
        !panel.load.is_loading(),
        "원격 탭에서 로컬 열거 워커가 떴다"
    );
}

#[test]
fn 원격_탭의_상위_이동은_원격_경로로_가고_루트에서_머문다() {
    // plan T9 Edge Case — 루트를 넘어가지 않는다
    let repaint = crate::ui::repaint::Repaint::noop();
    let mut panel = panel_with_remote_tab("/var/www");

    panel.handle_nav(NavAction::Up, &repaint);
    assert_eq!(
        panel.tabs.active().source.remote_path().map(|p| p.as_str()),
        Some("/var")
    );
    panel.handle_nav(NavAction::Up, &repaint);
    assert_eq!(
        panel.tabs.active().source.remote_path().map(|p| p.as_str()),
        Some("/")
    );
    // 루트에서 한 번 더 눌러도 그대로다
    panel.handle_nav(NavAction::Up, &repaint);
    assert_eq!(
        panel.tabs.active().source.remote_path().map(|p| p.as_str()),
        Some("/")
    );
    // 로컬 열거 워커도 뜨지 않았다
    assert!(!panel.load.is_loading());
}

#[test]
fn 원격_탭을_보는_동안_로컬_감시_통지는_무시된다() {
    // 이전 폴더의 감시가 아직 살아 있어도 원격 화면이 로컬 목록으로 덮이면 안 된다
    let repaint = crate::ui::repaint::Repaint::noop();
    let mut panel = panel_with_remote_tab("/var/www");
    let (tx, rx) = std::sync::mpsc::channel();
    panel.watch = Some(DirWatch {
        watcher: crate::fs::watcher::DirWatcher::start(
            std::path::PathBuf::from(r"C:\테스트"),
            tx,
            None,
        ),
        rx,
    });

    panel.poll_watch(&repaint);
    assert!(
        !panel.load.is_loading(),
        "감시 통지로 로컬 열거 워커가 떴다"
    );
}

#[test]
fn 패널의_마지막_원격_탭을_닫으면_연결을_접는다() {
    // FR-32 — 같은 연결을 쓰는 탭이 남아 있으면 접지 않는다 (Acceptance ⑥)
    let repaint = crate::ui::repaint::Repaint::noop();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\테스트"));
    panel.tabs.add(crate::panel::tabs::TabState::remote(
        SiteId(1),
        RemotePath::new("/a"),
    ));
    panel.attach_conn(ConnectionId(5));
    panel.tabs.add(crate::panel::tabs::TabState::remote(
        SiteId(1),
        RemotePath::new("/b"),
    ));
    panel.attach_conn(ConnectionId(5));

    assert_eq!(
        panel.handle_tab(TabAction::Close(2), &repaint),
        None,
        "같은 연결을 쓰는 탭이 남았는데 연결을 접으려 했다"
    );
    assert_eq!(
        panel.handle_tab(TabAction::Close(1), &repaint),
        Some(ConnectionId(5)),
        "마지막 원격 탭을 닫았는데 연결이 남았다"
    );
    // 로컬 탭만 남았으니 더 접을 것이 없다
    assert!(!panel.is_remote());
}

#[test]
fn 연결_단계는_그_연결을_쓰는_모든_탭에_퍼진다() {
    // 배경 탭이 옛 단계로 남으면 그 탭으로 돌아갔을 때 화면이 실제와 어긋난다
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\테스트"));
    panel.tabs.add(crate::panel::tabs::TabState::remote(
        SiteId(1),
        RemotePath::new("/a"),
    ));
    panel.attach_conn(ConnectionId(5));
    panel.tabs.add(crate::panel::tabs::TabState::remote(
        SiteId(1),
        RemotePath::new("/b"),
    ));
    panel.attach_conn(ConnectionId(7)); // 다른 연결을 쓰는 탭

    assert!(panel.set_phase_for(ConnectionId(5), &TabPhase::Ok));
    let phases: Vec<TabPhase> = panel
        .tabs
        .sources()
        .iter()
        .filter_map(|source| match source {
            TabSource::Remote { phase, .. } => Some(phase.clone()),
            TabSource::Local(_) | TabSource::Zip { .. } => None,
        })
        .collect();
    assert_eq!(
        phases,
        vec![TabPhase::Ok, TabPhase::Connecting],
        "다른 연결의 탭까지 바뀌었거나, 대상 탭이 바뀌지 않았다"
    );
    // 없는 연결에는 아무 일도 일어나지 않는다
    assert!(!panel.set_phase_for(ConnectionId(99), &TabPhase::Ok));
}

#[test]
fn 남의_답이나_지난_위치의_목록은_받지_않는다() {
    // 세대만 보면 한 연결을 두 패널이 나눠 쓸 때 남의 답을 제 목록으로 삼는다
    let mut icons = IconCache::new();
    let mut panel = panel_with_remote_tab("/var/www");
    panel.attach_conn(ConnectionId(1));
    let manager = ConnectionManager::new(std::sync::Arc::new(|| {}));
    // 연결이 죽어 있어도 세대는 올라간다 — 여기서는 세대·위치 판정만 본다
    panel.request_remote_list(WorkspaceId(0), PanelId(0), &manager);
    let generation = panel.remote_seq;

    assert!(!panel.awaits_remote_list(generation + 1, &RemotePath::new("/var/www")));
    assert!(!panel.awaits_remote_list(generation, &RemotePath::new("/etc")));
    assert!(panel.awaits_remote_list(generation, &RemotePath::new("/var/www")));
    assert!(!panel.apply_remote_listed(
        generation,
        &RemotePath::new("/etc"),
        Vec::new(),
        &mut icons
    ));
    assert!(panel.apply_remote_listed(
        generation,
        &RemotePath::new("/var/www"),
        Vec::new(),
        &mut icons
    ));
}

#[test]
fn 만드는_중_원격_탭으로_옮겨_가면_로컬_열거를_걸지_않는다() {
    // 새 폴더를 만드는 워커가 도는 사이 원격 탭으로 옮겨 가면, 완료 시점의 활성 탭은
    // 원격이다 — 그때 활성 탭 기준으로 다시 읽으면 빈 경로를 열거하게 된다
    use std::time::{Duration, Instant};

    let repaint = crate::ui::repaint::Repaint::noop();
    let dir = std::env::temp_dir().join(format!("fe_t9_생성_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);

    let mut panel = PanelState::new(dir.clone());
    panel.new_folder(&repaint);
    assert!(panel.create.is_running(), "생성이 시작되지 않았다");

    // 만드는 사이 원격 탭으로 옮겨 간다
    panel.tabs.add(crate::panel::tabs::TabState::remote(
        SiteId(1),
        RemotePath::new("/var/www"),
    ));
    assert!(panel.is_remote());

    let deadline = Instant::now() + Duration::from_secs(3);
    while panel.create.is_running() && Instant::now() < deadline {
        panel.poll_create(&repaint);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!panel.create.is_running(), "생성이 끝나지 않았다");
    // **`load.pending`으로 본다** — `pending_dir`은 원격 탭에서 어차피 빈 경로라
    // 가드 유무를 가리지 못한다. 열거 워커가 떴는지가 유일하게 둘을 가르는 신호다
    assert!(
        !panel.load.is_loading(),
        "원격 탭인데 로컬 열거 워커가 떴다"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn 새_탭에서_열기는_그_폴더를_가리키는_탭을_더한다() {
    // 우클릭 메뉴의 `새 탭에서 열기` (FR-3·FR-8 재개정) — `Ctrl+T`(`new_tab`)와 달리
    // **열 곳을 받는다**. 그쪽은 보고 있는 곳을 복제하는 길이라 대상을 고를 수 없다
    let repaint = crate::ui::repaint::Repaint::noop();
    let mut panel = PanelState::new(PathBuf::from(r"C:\시작"));
    assert_eq!(panel.tabs.len(), 1);

    let 대상 = PathBuf::from(r"D:\작업\하위");
    panel.open_local_tab(대상.clone(), &repaint);

    assert_eq!(panel.tabs.len(), 2, "탭이 하나 늘어야 한다");
    assert_eq!(
        panel.tabs.active().source.local_path(),
        Some(대상.as_path()),
        "새 탭이 그 폴더를 가리켜야 한다"
    );
    // 먼저 있던 탭은 그대로다 — 새 탭이 그 자리를 빼앗지 않는다
    assert_eq!(
        panel.tabs.sources().first().and_then(|s| s.local_path()),
        Some(std::path::Path::new(r"C:\시작"))
    );
}

#[test]
fn 연결이_선_원격_탭만_연결됨으로_본다() {
    // 사용자 보고 2026-09-16 — 자동 재조회가 이 판정으로 갈린다.
    // 끊긴 탭(`New`·`Error`)과 아직 붙는 중(`Connecting`)은 조회 대상이 아니다
    let (연결됨, _) = remote_panel_in(TabPhase::Ok);
    assert!(연결됨.is_remote_connected(), "연결된 탭을 끊긴 것으로 봤다");

    for 끊김 in [
        TabPhase::New,
        TabPhase::Connecting,
        TabPhase::Error {
            message: "연결이 끊어졌습니다".to_owned(),
            kind: crate::remote::types::FailureKind::LinkLost,
        },
    ] {
        let (panel, _) = remote_panel_in(끊김.clone());
        assert!(
            !panel.is_remote_connected(),
            "{끊김:?} 단계를 연결된 것으로 봤다"
        );
    }

    // 로컬 탭은 애초에 대상이 아니다
    let 로컬 = PanelState::new(PathBuf::from(r"C:\"));
    assert!(!로컬.is_remote_connected(), "로컬 탭이 연결됨으로 보인다");
}

#[test]
fn 갓_나뉜_패널은_원격_탭_하나만_갖는다() {
    // 사용자 보고 — 연결을 열면 시작 폴더 탭이 함께 남아 탭이 둘이었다
    let mut panel = PanelState::new(PathBuf::from(r"C:\"));
    assert_eq!(panel.tabs.len(), 1, "새 패널은 탭 하나로 시작한다");

    panel.open_remote_tab_only(SiteId(1), RemotePath::new("/var/www"));
    assert_eq!(panel.tabs.len(), 1, "원격 탭만 남아야 한다");
    assert!(
        matches!(panel.tabs.active().source, TabSource::Remote { .. }),
        "남은 탭이 원격이 아니다"
    );

    // 쓰던 패널에 여는 길(`open_remote_tab`)은 그대로 더한다 — 그 탭들은 사용자가 열었다
    panel.open_remote_tab(SiteId(2), RemotePath::root());
    assert_eq!(panel.tabs.len(), 2, "기존 탭을 지우면 안 된다");
}

#[test]
fn 마지막_탭을_닫으면_패널_닫기를_청한다() {
    // 사용자 보고 — 원격 탭이 홀로 있는 패널에서 ✕가 아무 반응도 하지 않았다
    let repaint = crate::ui::repaint::Repaint::noop();
    let mut alone = PanelState::new(PathBuf::from(r"C:\"));
    alone.open_remote_tab_only(SiteId(1), RemotePath::root());
    alone.handle_tab(TabAction::Close(0), &repaint);
    assert_eq!(alone.tabs.len(), 1, "마지막 탭 자체는 남는다");
    assert!(alone.close_requested, "패널 닫기를 청하지 않았다");

    // 탭이 둘이면 탭만 닫힌다 — 패널은 그대로 둔다
    let mut pair = PanelState::new(PathBuf::from(r"C:\"));
    pair.open_remote_tab(SiteId(1), RemotePath::root());
    pair.handle_tab(TabAction::Close(1), &repaint);
    assert_eq!(pair.tabs.len(), 1);
    assert!(!pair.close_requested, "탭이 남았는데 패널을 닫으려 했다");
}

#[test]
fn 사이트를_지우면_그_사이트_탭만_닫힌다() {
    // 사이드바에서 사이트를 지울 때의 길 (FR-29) — 다른 사이트·로컬 탭은 그대로 둔다
    let repaint = crate::ui::repaint::Repaint::noop();
    let mut panel = PanelState::new(PathBuf::from(r"C:\"));
    panel.open_remote_tab(SiteId(1), RemotePath::new("/a"));
    panel.attach_conn(ConnectionId(7));
    panel.open_remote_tab(SiteId(2), RemotePath::new("/b"));
    panel.attach_conn(ConnectionId(8));
    panel.open_remote_tab(SiteId(1), RemotePath::new("/c"));
    panel.attach_conn(ConnectionId(7));
    // 아직 연결이 붙지 않은 탭(`conn: None`)도 그 사이트의 것이면 닫힌다
    panel.open_remote_tab(SiteId(1), RemotePath::new("/d"));
    assert_eq!(panel.tabs.len(), 5);

    assert!(
        !panel.close_site_tabs(SiteId(1), &repaint),
        "다른 탭이 남았는데 마지막 탭이라고 알렸다"
    );
    assert_eq!(panel.tabs.len(), 2, "사이트 1의 탭 셋이 닫히지 않았다");
    assert_eq!(
        panel.conns(),
        vec![ConnectionId(8)],
        "지운 사이트의 연결이 탭에 남았다"
    );
    assert!(!panel.close_requested, "패널 닫기를 앱 대신 청했다");
    // 없는 사이트를 지우면 아무 일도 없다
    assert!(!panel.close_site_tabs(SiteId(9), &repaint));
    assert_eq!(panel.tabs.len(), 2);
}

#[test]
fn 그_사이트_탭뿐인_패널은_마지막_하나를_남긴다() {
    // 탭 목록은 비울 수 없다 — 패널을 닫을지 로컬 탭으로 되돌릴지는 앱이 정한다(FR-2)
    let repaint = crate::ui::repaint::Repaint::noop();
    let mut panel = PanelState::new(PathBuf::from(r"C:\"));
    panel.open_remote_tab_only(SiteId(1), RemotePath::new("/a"));
    panel.open_remote_tab(SiteId(1), RemotePath::new("/b"));
    assert_eq!(panel.tabs.len(), 2);

    assert!(
        panel.close_site_tabs(SiteId(1), &repaint),
        "마지막 하나가 남았다는 것을 알리지 않았다"
    );
    assert_eq!(panel.tabs.len(), 1, "탭 목록을 비웠다");
    assert!(
        matches!(panel.tabs.active().source, TabSource::Remote { site, .. } if site == SiteId(1)),
        "남은 탭이 그 사이트의 것이 아니다"
    );

    // 앱이 로컬 탭을 열어 주면 그 뒤에는 마저 닫힌다 (T4의 마지막 패널 폴백)
    panel.new_tab(&repaint);
    assert!(!panel.close_site_tabs(SiteId(1), &repaint));
    assert_eq!(panel.tabs.len(), 1);
    assert!(
        matches!(panel.tabs.active().source, TabSource::Local(_)),
        "로컬 탭이 남지 않았다"
    );
}

#[test]
fn 패널이_쓰는_연결은_중복_없이_모인다() {
    // 패널을 닫을 때 회수 대상을 고르는 근거다 (FR-32)
    let mut panel = PanelState::new(PathBuf::from(r"C:\"));
    assert!(panel.conns().is_empty(), "로컬 탭만 있는데 연결이 잡혔다");

    panel.open_remote_tab(SiteId(1), RemotePath::new("/a"));
    panel.attach_conn(ConnectionId(7));
    panel.open_remote_tab(SiteId(1), RemotePath::new("/b"));
    panel.attach_conn(ConnectionId(7));
    assert_eq!(
        panel.conns(),
        vec![ConnectionId(7)],
        "같은 연결이 두 번 담겼다"
    );
}

#[test]
fn 원격_패널의_트리_토글은_원격_트리다() {
    // Acceptance ① (인벤토리 #94) — 같은 자리의 **툴팁**이 소스에 따라 갈린다.
    // 문구는 카탈로그가 정하므로 한국어로 고정하고 원문과 견준다
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let 로컬 = PanelState::new(std::path::PathBuf::from(r"C:\"));
    assert_eq!(로컬.tree_toggle_tooltip(), "폴더 트리");
    let (원격, _) = remote_panel_in(TabPhase::Ok);
    assert_eq!(원격.tree_toggle_tooltip(), "원격 트리");
}

#[test]
fn 자동_재조회로_나간_요청만_조용한_것으로_표시된다() {
    // FR-67 — 그 세대의 실패는 화면 알림을 띄우지 않는다(서버 로그에는 남는다).
    // 표시가 세대에 묶이지 않으면 손으로 부른 조회의 실패까지 함께 삼켜진다
    let (mut panel, _) = remote_panel_in(TabPhase::Ok);
    let manager = ConnectionManager::new(std::sync::Arc::new(|| {}));

    // 세대는 요청을 세울 때 붙는다 — 이 하네스의 가짜 관리자는 실제로 보내지 못하므로
    // 반환값이 아니라 그 세대를 본다(같은 파일의 다른 원격 시험도 같은 방식이다)
    panel.request_remote_list_quiet(WorkspaceId(0), PanelId(0), &manager);
    let 자동 = panel.remote_seq;
    assert!(panel.is_quiet_request(자동));

    // 손으로 부른 조회가 그 자리를 덮는다 — 옛 표시가 남아 알림을 삼키면 안 된다
    panel.request_remote_list(WorkspaceId(0), PanelId(0), &manager);
    let 손으로 = panel.remote_seq;
    assert!(
        !panel.is_quiet_request(손으로),
        "손으로 부른 조회가 조용하다"
    );
    assert!(
        !panel.is_quiet_request(자동),
        "지나간 자동 요청의 표시가 남아 있다"
    );
}

#[test]
fn 트리에서_고른_원격_폴더로_목록이_옮겨간다() {
    // Acceptance ⑤ — 옮기는 것으로 끝나면 화면은 옛 목록 그대로다(spec 리뷰 B1).
    // 옮긴 뒤 **깃발이 서고**, 그 깃발을 거둔 쪽이 실제로 조회를 보내야 한다
    let (mut panel, _) = remote_panel_in(TabPhase::Ok);
    panel.take_remote_dirty();
    panel.navigate_remote(RemotePath::new("/var/www/html"));
    assert_eq!(
        panel.tabs.active().source.remote_path().map(|p| p.as_str()),
        Some("/var/www/html")
    );
    assert!(panel.take_remote_dirty(), "다시 읽어 달라는 표시가 없다");
    assert!(!panel.take_remote_dirty(), "깃발이 한 번에 거둬지지 않았다");

    // 거둔 쪽이 그 위치로 조회를 보낸다 — 세대와 위치가 함께 맞아야 답을 받는다
    let manager = ConnectionManager::new(std::sync::Arc::new(|| {}));
    panel.request_remote_list(WorkspaceId(0), PanelId(0), &manager);
    assert!(panel.awaits_remote_list(panel.remote_seq, &RemotePath::new("/var/www/html")));

    // 상위 이동도 같은 길을 쓴다 — 옮기고 나서 아무도 다시 읽지 않던 자리였다
    let repaint = crate::ui::repaint::Repaint::noop();
    panel.handle_nav(NavAction::Up, &repaint);
    assert_eq!(
        panel.tabs.active().source.remote_path().map(|p| p.as_str()),
        Some("/var/www")
    );
    assert!(panel.take_remote_dirty(), "상위 이동 뒤에 표시가 없다");
}

#[test]
fn 원격_트리의_뿌리는_최상단까지_거슬러_올라간다() {
    // plan Edge Case — 루트가 `/`가 아닌 서버도 있어 `/`로 못 박지 않는다
    let (panel, _) = remote_panel_in(TabPhase::Ok);
    let (conn, root) = panel.remote_tree_root().expect("연결된 원격 탭");
    assert_eq!(conn, ConnectionId(1));
    assert_eq!(root.as_str(), "/");
    // 로컬 탭에는 원격 트리가 없다
    let 로컬 = PanelState::new(std::path::PathBuf::from(r"C:\"));
    assert!(로컬.remote_tree_root().is_none());
}

#[test]
fn 다른_폴더로_옮길_때만_이름_필터가_비워진다() {
    // FR-65·D11 — 이동의 단일 통로가 `start_load`다. 같은 폴더를 다시 읽는 길
    // (변경 감시(FR-10)·F5·숨김 토글)에서 지우면 치던 글자가 예고 없이 사라진다
    let repaint = crate::ui::repaint::Repaint::noop();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    panel.list.set_filter("txt");

    panel.start_load(
        std::path::PathBuf::from(r"C:\Users"),
        PendingNav::None,
        &repaint,
    );
    assert_eq!(
        panel.list.filter(),
        "txt",
        "같은 폴더를 다시 읽었을 뿐인데 필터가 사라졌다"
    );

    panel.start_load(
        std::path::PathBuf::from(r"C:\Windows"),
        PendingNav::Push,
        &repaint,
    );
    assert_eq!(panel.list.filter(), "", "폴더를 옮겼는데 필터가 남았다");
}

#[test]
fn 탭을_바꾸면_이름_필터가_비워진다() {
    // D2 — 옮겨 간 탭에 옛 필터가 걸린 채로 보이면 그 폴더가 비어 보이고 이유를 알 수 없다.
    // 폴더가 같은지로는 가릴 수 없어(두 탭이 같은 곳을 볼 수 있다) 탭 전환은 언제나 비운다
    let repaint = crate::ui::repaint::Repaint::noop();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    panel.list.set_filter("txt");

    panel.open_local_tab(std::path::PathBuf::from(r"C:\Users"), &repaint);
    assert_eq!(panel.list.filter(), "", "탭을 바꿨는데 필터가 남았다");
}

#[test]
fn 원격도_자리를_옮길_때만_이름_필터가_비워진다() {
    // 로컬과 같은 규칙 (D2·D11) — `set_remote_path`가 원격 이동의 단일 통로다
    let (mut panel, _) = remote_panel_in(TabPhase::Ok);
    panel.list.set_filter("log");

    let 제자리 = panel
        .tabs
        .active()
        .source
        .remote_path()
        .cloned()
        .expect("원격 탭이어야 한다");
    panel.set_remote_path(제자리);
    assert_eq!(
        panel.list.filter(),
        "log",
        "같은 자리를 다시 읽었을 뿐인데 필터가 사라졌다"
    );

    panel.set_remote_path(RemotePath::new("/var/log"));
    assert_eq!(
        panel.list.filter(),
        "",
        "원격 자리를 옮겼는데 필터가 남았다"
    );
}

#[test]
fn 성공한_이동은_되돌릴_자리를_남기지_않는다() {
    // F-7 2라운드 B1 — 자리가 남으면 **나중의 무관한 실패**(새로 고침·작업 후 재조회)가
    // 옛 폴더로 경로만 되돌린다
    let mut icons = IconCache::new();
    let manager = ConnectionManager::new(std::sync::Arc::new(|| {}));
    let (mut panel, _) = remote_panel_in(TabPhase::Ok);
    panel.set_remote_path(RemotePath::new("/var/www/html"));
    panel.request_remote_list(WorkspaceId(0), PanelId(0), &manager);
    let moved = panel.remote_seq;
    // 답이 도착해 이동이 섰다
    assert!(panel.apply_remote_listed(
        moved,
        &RemotePath::new("/var/www/html"),
        Vec::new(),
        &mut icons
    ));

    // 그 뒤의 새로 고침이 실패해도 경로는 그대로여야 한다
    panel.request_remote_list(WorkspaceId(0), PanelId(0), &manager);
    let refreshed = panel.remote_seq;
    assert!(
        !panel.revert_remote_path(refreshed),
        "성공한 이동이 되돌려졌다"
    );
    assert_eq!(
        panel.tabs.active().source.remote_path().map(|p| p.as_str()),
        Some("/var/www/html")
    );
}

#[test]
fn 다른_요청의_실패는_경로를_건드리지_않는다() {
    // F-7 2라운드 B2 — 같은 연결을 두 패널이 나눠 쓰면 세대가 겹친다.
    // 되돌리기는 **그 요청의 세대**이면서 **아직 그 자리에 있을 때**만 일어나야 한다
    let manager = ConnectionManager::new(std::sync::Arc::new(|| {}));
    let (mut panel, _) = remote_panel_in(TabPhase::Ok);
    panel.set_remote_path(RemotePath::new("/root"));
    panel.request_remote_list(WorkspaceId(0), PanelId(0), &manager);
    let generation = panel.remote_seq;

    // 남의 세대로는 되돌지 않는다
    assert!(!panel.revert_remote_path(generation + 1));
    assert_eq!(
        panel.tabs.active().source.remote_path().map(|p| p.as_str()),
        Some("/root")
    );

    // 그 사이 다른 곳으로 또 옮겼으면 지난 되돌리기는 무효다
    panel.set_remote_path(RemotePath::new("/etc"));
    assert!(
        !panel.revert_remote_path(generation),
        "지난 요청이 지금 위치를 되돌렸다"
    );
    assert_eq!(
        panel.tabs.active().source.remote_path().map(|p| p.as_str()),
        Some("/etc")
    );
}

#[test]
fn 조회가_실패하면_옮기기를_무른다() {
    // F-7 리뷰 B2 — 주소창은 새 폴더를, 목록은 이전 폴더를 가리킨 채 갈라지면
    // 그 위에서 연 메뉴가 보이는 것과 다른 경로에 삭제·권한 변경을 건다
    let (mut panel, _) = remote_panel_in(TabPhase::Ok);
    assert_eq!(
        panel.tabs.active().source.remote_path().map(|p| p.as_str()),
        Some("/var/www")
    );
    let manager = ConnectionManager::new(std::sync::Arc::new(|| {}));
    panel.set_remote_path(RemotePath::new("/root"));
    panel.request_remote_list(WorkspaceId(0), PanelId(0), &manager);
    let generation = panel.remote_seq;

    assert!(
        panel.revert_remote_path(generation),
        "되돌릴 자리가 없다고 했다"
    );
    assert_eq!(
        panel.tabs.active().source.remote_path().map(|p| p.as_str()),
        Some("/var/www"),
        "이전 폴더로 돌아오지 않았다"
    );
    // 되돌린 뒤에는 다시 청하지 않는다 — 실패·성공이 번갈아 도는 고리를 만들지 않는다
    panel.take_remote_dirty();
    assert!(!panel.take_remote_dirty());
    // 돌아갈 자리는 한 번만 쓴다
    assert!(!panel.revert_remote_path(generation));
}

/// 활성 탭의 원격 경로 — 원격 시험이 되풀이해 쓰는 조회다
fn 원격_경로(panel: &PanelState) -> String {
    panel
        .tabs
        .active()
        .source
        .remote_path()
        .expect("원격 탭이어야 한다")
        .as_str()
        .to_owned()
}

#[test]
fn 원격_탭에서_드나들면_히스토리가_쌓인다() {
    // 사용자 보고 — 원격 탭의 뒤로·앞으로 버튼이 흐린 채 눌리지 않았다.
    // 원인은 그 탭의 히스토리에 아무것도 쌓이지 않았다는 것이다
    let mut panel = panel_with_remote_tab("/");
    assert!(
        !panel.tabs.active().remote_history.can_back(),
        "시작 자리에서 뒤로 갈 곳이 있다고 했다"
    );

    panel.set_remote_path(RemotePath::new("/DB"));
    panel.set_remote_path(RemotePath::new("/DB/sub"));
    assert!(panel.tabs.active().remote_history.can_back());
    assert!(!panel.tabs.active().remote_history.can_forward());

    // 같은 자리를 다시 읽는 길(새로 고침)은 히스토리를 늘리지 않는다
    let 이전 = panel.tabs.active().remote_history.peek_back().cloned();
    panel.set_remote_path(RemotePath::new("/DB/sub"));
    assert_eq!(
        panel.tabs.active().remote_history.peek_back().cloned(),
        이전,
        "같은 자리를 다시 읽었는데 히스토리가 늘었다"
    );
}

#[test]
fn 원격_탭의_뒤로와_앞으로가_히스토리를_오간다() {
    let repaint = crate::ui::repaint::Repaint::noop();
    let mut panel = panel_with_remote_tab("/");
    panel.set_remote_path(RemotePath::new("/DB"));
    panel.set_remote_path(RemotePath::new("/DB/sub"));

    panel.handle_nav(NavAction::Back, &repaint);
    assert_eq!(원격_경로(&panel), "/DB");
    panel.handle_nav(NavAction::Back, &repaint);
    assert_eq!(원격_경로(&panel), "/");
    // 뿌리에서 한 번 더 눌러도 그대로다
    panel.handle_nav(NavAction::Back, &repaint);
    assert_eq!(원격_경로(&panel), "/");

    panel.handle_nav(NavAction::Forward, &repaint);
    assert_eq!(원격_경로(&panel), "/DB");
    panel.handle_nav(NavAction::Forward, &repaint);
    assert_eq!(원격_경로(&panel), "/DB/sub");
    panel.handle_nav(NavAction::Forward, &repaint);
    assert_eq!(원격_경로(&panel), "/DB/sub");

    // 로컬 열거 워커는 뜨지 않았다 — 원격 탭에서 로컬 경로를 열려 하면 안 된다
    assert!(!panel.load.is_loading());
}

#[test]
fn 원격_탭의_새_이동은_앞으로_가기_목록을_자른다() {
    let repaint = crate::ui::repaint::Repaint::noop();
    let mut panel = panel_with_remote_tab("/");
    panel.set_remote_path(RemotePath::new("/DB"));
    panel.handle_nav(NavAction::Back, &repaint);
    assert!(
        panel.tabs.active().remote_history.can_forward(),
        "되돌아왔는데 앞으로 갈 곳이 없다"
    );

    // 여기서 다른 곳으로 가면 `/DB`는 잘린다 (브라우저와 같은 규칙)
    panel.set_remote_path(RemotePath::new("/etc"));
    assert!(!panel.tabs.active().remote_history.can_forward());
    assert_eq!(원격_경로(&panel), "/etc");
}

#[test]
fn 원격_조회가_실패하면_앞으로_가기_목록까지_돌아온다() {
    // 되돌리기를 「히스토리 조작의 역연산」으로 할 수 없다 — `push`가 앞으로 가기 목록을
    // 잘라내므로, 스냅샷을 통째로 돌려야 잘린 항목이 살아난다
    let repaint = crate::ui::repaint::Repaint::noop();
    let manager = ConnectionManager::new(std::sync::Arc::new(|| {}));
    let (mut panel, _) = remote_panel_in(TabPhase::Ok);
    panel.set_remote_path(RemotePath::new("/var/log"));
    panel.handle_nav(NavAction::Back, &repaint);
    assert_eq!(원격_경로(&panel), "/var/www");
    assert!(
        panel.tabs.active().remote_history.can_forward(),
        "되돌아왔는데 앞으로 갈 곳이 없다"
    );

    // 없는 폴더로 낙관적으로 옮긴다 — 여기서 `/var/log`가 잘린다
    panel.set_remote_path(RemotePath::new("/사라진곳"));
    assert!(!panel.tabs.active().remote_history.can_forward());
    panel.request_remote_list(WorkspaceId(0), PanelId(0), &manager);
    let generation = panel.remote_seq;

    assert!(
        panel.revert_remote_path(generation),
        "되돌릴 자리가 없다고 했다"
    );
    assert_eq!(원격_경로(&panel), "/var/www", "이전 폴더로 돌아오지 않았다");
    assert!(
        panel.tabs.active().remote_history.can_forward(),
        "앞으로 가기 목록이 되살아나지 않았다"
    );
    assert_eq!(
        panel
            .tabs
            .active()
            .remote_history
            .peek_forward()
            .map(|p| p.as_str()),
        Some("/var/log")
    );
}

#[test]
fn 원격_탭에서_연_새_탭은_로컬_시작_폴더다() {
    // 사용자 보고 — 원격 탭에서 `+`를 누르면 연결이 없는 원격 탭이 복제돼 목록이 빈 채로 섰다.
    // 새 탭은 로컬 시작 폴더를 가리켜야 한다
    let repaint = crate::ui::repaint::Repaint::noop();
    let (mut panel, _) = remote_panel_in(TabPhase::Ok);

    panel.handle_tab(TabAction::New, &repaint);

    let source = &panel.tabs.active().source;
    assert!(!source.is_remote(), "원격 탭이 그대로 복제됐다");
    let path = source.local_path().expect("로컬 탭이어야 한다");
    assert!(
        !path.as_os_str().is_empty(),
        "새 탭이 열거할 수 없는 빈 경로를 가리킨다"
    );
}

#[test]
fn 원격_탭을_바꾸면_그_탭의_목록을_다시_읽는다() {
    // F-7 3라운드 B1 — 목록은 탭이 아니라 패널 하나가 든다. 탭만 바꾸고 목록을 그대로 두면
    // 주소창은 이 탭을, 목록은 저 탭의 폴더를 보인다 — 그 위에서 연 원격 메뉴가
    // **화면에 없는 경로**에 삭제·권한 변경을 건다
    let repaint = crate::ui::repaint::Repaint::noop();
    let (mut panel, _) = remote_panel_in(TabPhase::Ok);
    // 같은 사이트의 다른 폴더를 원격 탭으로 하나 더 연다
    // (`Ctrl+T`는 원격 위치를 복제하지 않는다 — 로컬 시작 폴더를 연다)
    let site = panel.active_site().expect("원격 탭");
    panel.open_remote_tab(site, RemotePath::new("/var/log"));
    panel.take_remote_dirty();

    // 첫 원격 탭으로 돌아간다 — 그 탭이 보는 곳을 다시 읽어야 한다
    let first = panel
        .tabs
        .sources()
        .iter()
        .position(|source| matches!(source, TabSource::Remote { .. }))
        .expect("원격 탭");
    panel.handle_tab(TabAction::Switch(first), &repaint);
    assert!(
        panel.take_remote_dirty(),
        "원격 탭으로 바꿨는데 목록을 다시 읽지 않는다"
    );
    // 답이 오기 전까지 목록은 비어 있어야 한다 — 옛 탭의 항목이 남으면 그 사이에
    // 연 메뉴가 화면에 없는 경로를 겨눈다 (F-7 4라운드 M1)
    assert_eq!(
        panel
            .list
            .selected_remote(&RemotePath::new("/var/www"))
            .len(),
        0,
        "전환 직후 옛 항목이 남아 있다"
    );

    // 로컬 탭으로 바꾸면 로컬 열거가 도므로 이 깃발은 서지 않는다
    let local = panel
        .tabs
        .sources()
        .iter()
        .position(|source| matches!(source, TabSource::Local(_)))
        .expect("로컬 탭");
    panel.handle_tab(TabAction::Switch(local), &repaint);
    assert!(!panel.take_remote_dirty(), "로컬 탭에 원격 조회를 청했다");
}

#[test]
fn 원격_폴더를_더블클릭하면_그_안으로_들어간다() {
    // 사용자 보고(2026-08-05): 원격 목록에서 폴더를 더블클릭해도 아무 일도 없었다 —
    // 여는 경로가 로컬 경로를 요구해 원격 탭에서는 통째로 빠져나갔기 때문이다
    let repaint = crate::ui::repaint::Repaint::noop();
    let mut icons = IconCache::new();
    let (mut panel, _) = remote_panel_in(TabPhase::Ok);
    let generation = panel.request_remote_list(
        WorkspaceId(0),
        PanelId(0),
        &ConnectionManager::new(std::sync::Arc::new(|| {})),
    );
    let _ = generation;
    panel.list.set_remote_entries(
        RemotePath::root(),
        with_parent_first(vec![
            remote_entry("public_html", true),
            remote_entry("a.txt", false),
        ]),
        &mut icons,
    );
    panel.take_remote_dirty();

    // 폴더(인덱스 1 — 0은 `..`)로 들어간다
    panel.handle_list_action(FileListAction::Open(1), &repaint);
    assert_eq!(
        panel.tabs.active().source.remote_path().map(|p| p.as_str()),
        Some("/var/www/public_html")
    );
    assert!(
        panel.take_remote_dirty(),
        "들어간 폴더의 목록을 청하지 않는다"
    );

    // `..`로 위로 올라간다
    panel.list.set_remote_entries(
        RemotePath::root(),
        with_parent_first(Vec::new()),
        &mut icons,
    );
    panel.handle_list_action(FileListAction::Open(0), &repaint);
    assert_eq!(
        panel.tabs.active().source.remote_path().map(|p| p.as_str()),
        Some("/var/www")
    );

    // 파일은 열지 않는다 — 원격 파일 열기는 범위 밖이다
    panel.list.set_remote_entries(
        RemotePath::root(),
        with_parent_first(vec![remote_entry("a.txt", false)]),
        &mut icons,
    );
    panel.take_remote_dirty();
    panel.handle_list_action(FileListAction::Open(1), &repaint);
    assert_eq!(
        panel.tabs.active().source.remote_path().map(|p| p.as_str()),
        Some("/var/www"),
        "파일을 눌렀는데 위치가 바뀌었다"
    );
    assert!(!panel.take_remote_dirty());
}

#[test]
fn 원격_탭에서는_인라인_이름_바꾸기가_올라가지_않는다() {
    // 원격은 대화로 이름을 묻는다 (FR-39) — 목록에 입력칸이 열리지도 않지만,
    // 열렸다 해도 셸에 로컬 경로로 걸리는 일이 없어야 한다
    let panel = panel_with_remote_tab("/pub");
    assert!(panel.is_remote(), "원격 탭이 활성이어야 한다");
    assert!(
        panel
            .take_rename(&FileListAction::Rename {
                index: 0,
                new_name: "b.txt".to_owned(),
            })
            .is_none()
    );
}

#[test]
fn 원격_탭에서는_로컬_대상_목록이_비어_있다() {
    // 원격 탭의 삭제·클립보드는 로컬 경로를 얻지 못한다 — T11이 원격 기능으로 잇는다
    let panel = panel_with_remote_tab("/pub");
    assert!(panel.selected_local().is_empty());
}

#[test]
fn 한_프레임에_쌓인_배치를_합쳐_반영해도_목록이_온전하다() {
    // 회귀 — `poll_load`가 한 프레임에 쌓인 여러 배치를 **합쳐** 반영해도 항목이
    // 누락·중복·뒤섞이지 않는다. 합치기 이전에는 배치마다 `rebuild_visible`이 돌아
    // (누적 전체 재필터·재정렬·재복제) 워커가 UI보다 빠른 큰 폴더에서 그 한 프레임에
    // 정렬이 수십 번 몰려 앱이 멎었다(10만 항목 ≈ 1초 — 조사 시 실측).
    let dir = std::env::temp_dir().join(format!("moa_coalesce_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("임시 폴더");
    // 여러 배치가 나오도록 임계의 두 배 남짓을 만든다
    let count = crate::ui::panel::workers::PARTIAL_BATCH * 2 + 37;
    for i in 0..count {
        std::fs::write(dir.join(format!("f{i:05}.txt")), b"x").expect("파일");
    }

    let repaint = crate::ui::repaint::Repaint::noop();
    let mut icons = IconCache::new();
    let mut cache = crate::panel::dir_cache::DirCache::new();
    let mut panel = PanelState::new(dir.clone());
    panel.start_load(dir.clone(), PendingNav::None, &repaint);

    // 워커가 여러 배치를 채널에 쌓도록 짧게 기다린 뒤 소비 → 「한 프레임에 합치기」 경로를 태운다
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    while panel.load.is_loading() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(20));
        panel.poll_load(&repaint, &mut icons, &mut cache);
    }
    assert!(!panel.load.is_loading(), "열거가 제때 끝나지 않았다");

    let entries = panel.list.entries().expect("로컬 목록");
    // 맨 위 `..` 줄을 뺀 나머지가 만든 파일 전부여야 한다
    let names: Vec<String> = entries
        .iter()
        .map(|e| e.name_string())
        .filter(|n| n != "..")
        .collect();
    assert_eq!(names.len(), count, "합치기 반영에서 항목이 누락·중복됐다");

    use std::collections::HashSet;
    let unique: HashSet<&String> = names.iter().collect();
    assert_eq!(unique.len(), count, "중복된 항목이 있다");

    // 이름 오름차순으로 정렬돼 있어야 한다(전량 재정렬과 같은 결과)
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(names, sorted, "합쳐 반영한 목록이 정렬돼 있지 않다");

    let _ = std::fs::remove_dir_all(&dir);
}

fn panel_with_local_rows(
    dir: &str,
    rows: Vec<FileEntry>,
) -> (PanelState, crate::ui::repaint::Repaint) {
    let repaint = crate::ui::repaint::Repaint::noop();
    let mut icons = IconCache::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(dir));
    panel.start_load(std::path::PathBuf::from(dir), PendingNav::None, &repaint);
    panel.apply_enumerated(
        EnumOutcome::Ok(rows),
        &mut icons,
        &mut crate::panel::dir_cache::DirCache::new(),
        &repaint,
    );
    (panel, repaint)
}

#[test]
fn 확정된_이름은_폴더_경로와_함께_올라간다() {
    let (panel, _) = panel_with_local_rows(r"C:\테스트", vec![local_entry("보고서.txt", false)]);
    let request = panel
        .take_rename(&FileListAction::Rename {
            index: 1,
            new_name: "새 이름.txt".to_owned(),
        })
        .expect("로컬 탭에서는 요청이 만들어져야 한다");
    assert_eq!(
        request.path,
        std::path::PathBuf::from(r"C:\테스트\보고서.txt")
    );
    assert_eq!(request.new_name, "새 이름.txt");
}

#[test]
fn 없는_행을_가리키면_이름을_걸지_않는다() {
    let (panel, _) = panel_with_local_rows(r"C:\테스트", vec![local_entry("a.txt", false)]);
    assert!(
        panel
            .take_rename(&FileListAction::Rename {
                index: 99,
                new_name: "b.txt".to_owned(),
            })
            .is_none()
    );
}

#[test]
fn 이름_바꾸기가_아닌_조작은_요청이_되지_않는다() {
    let (panel, _) = panel_with_local_rows(r"C:\테스트", vec![local_entry("a.txt", false)]);
    assert!(panel.take_rename(&FileListAction::None).is_none());
    assert!(panel.take_rename(&FileListAction::Open(1)).is_none());
}

#[test]
fn 탭을_옮기면_고치던_이름은_버린다() {
    let (mut panel, repaint) =
        panel_with_local_rows(r"C:\테스트", vec![local_entry("a.txt", false)]);
    assert!(
        !panel.begin_rename_selected(),
        "고른 것이 없으면 열리지 않는다"
    );
    assert!(panel.list.begin_rename(1), "편집이 열려야 한다");
    panel.new_tab(&repaint);
    assert!(!panel.list.is_renaming(), "탭을 옮겼는데 편집이 남아 있다");
}

#[test]
fn 표시_설정을_바꿔도_고치던_이름은_남는다() {
    let (mut panel, repaint) =
        panel_with_local_rows(r"C:\테스트", vec![local_entry("a.txt", false)]);
    assert!(panel.list.begin_rename(1), "편집이 열려야 한다");
    panel.apply_display_rules(
        DisplayRules {
            show_extensions: true,
            show_hidden: false,
            show_system: true,
        },
        &repaint,
    );
    assert!(
        panel.list.is_renaming(),
        "표시 설정을 바꿨다고 편집을 버려서는 안 된다"
    );
}

#[test]
fn 잘라내기_표시는_패널을_거쳐_목록에_닿는다() {
    let (mut panel, _) = panel_with_local_rows(r"C:\테스트", vec![local_entry("a.txt", false)]);
    let 담은것 = [std::path::PathBuf::from(r"C:\테스트\a.txt")];
    panel.set_cut_marks(&담은것);
    assert!(panel.list.is_cut(std::path::Path::new(r"C:\테스트\a.txt")));
    panel.clear_cut_marks();
    assert!(!panel.list.is_cut(std::path::Path::new(r"C:\테스트\a.txt")));
}

#[test]
fn 잘라낸_줄은_흐리게_그린다() {
    let (mut panel, _) = panel_with_local_rows(
        r"C:\테스트",
        vec![local_entry("a.txt", false), local_entry("b.txt", false)],
    );
    let kinds = [crate::ui::list_details::ColumnKind::Name];
    panel.set_cut_marks(&[std::path::PathBuf::from(r"C:\테스트\a.txt")]);
    let dimmed = |panel: &PanelState, index| {
        panel
            .list
            .row_view(index, &kinds)
            .map(|row| row.hidden)
            .expect("줄이 있다")
    };
    assert!(dimmed(&panel, 1), "잘라낸 a.txt 가 흐리지 않다");
    assert!(!dimmed(&panel, 2), "잘라내지 않은 b.txt 까지 흐리다");
    panel.clear_cut_marks();
    assert!(!dimmed(&panel, 1), "표시를 풀었는데 흐리다");
}

#[test]
fn 고른_것이_없으면_파일_대상_명령은_대상을_얻지_못한다() {
    let (mut panel, _) = panel_with_local_rows(r"C:\테스트", vec![local_entry("a.txt", false)]);
    assert!(panel.selected_local().is_empty(), "고른 것이 없다");
    assert!(!panel.begin_rename_selected(), "편집도 열리지 않는다");
}

#[test]
fn 새_폴더를_만들면_경로가_올라온다() {
    use std::time::{Duration, Instant};
    let repaint = crate::ui::repaint::Repaint::noop();
    let dir = std::env::temp_dir().join(format!("moa_undo_created_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("임시 폴더");
    let mut panel = PanelState::new(dir.clone());
    panel.new_folder(&repaint);
    let deadline = Instant::now() + Duration::from_secs(3);
    while panel.create.is_running() && Instant::now() < deadline {
        panel.poll_create(&repaint);
        std::thread::sleep(Duration::from_millis(5));
    }
    let 올라온: Vec<_> = (0..2).filter_map(|_| panel.take_created()).collect();
    let made = 올라온.first().map(|(path, _)| path.exists());
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(올라온.len(), 1, "한 번만 올라온다: {올라온:?}");
    assert_eq!(made, Some(true), "올라온 경로에 폴더가 없다: {올라온:?}");
    assert!(올라온[0].1.is_some(), "도장은 워커가 잰다");
}

#[test]
fn 우클릭_요청은_폴더_여부를_목록과_같은_차례로_싣는다() {
    let dir = std::path::PathBuf::from(r"C:\테스트");
    let repaint = crate::ui::repaint::Repaint::noop();
    let mut icons = IconCache::new();
    let mut panel = PanelState::new(dir.clone());
    panel.list_mut().set_entries(
        dir.clone(),
        vec![
            local_entry("하위", true),
            local_entry("보고서.txt", false),
            local_entry("자료", true),
        ],
        &mut icons,
    );
    let mut ctrl = crate::ui::geom::Modifiers::NONE;
    ctrl.ctrl = true;
    panel
        .list_mut()
        .click_row(0, crate::ui::geom::Modifiers::NONE);
    panel.list_mut().click_row(1, ctrl);
    panel.list_mut().click_row(2, ctrl);
    let 고른것 = panel.selected_local();
    assert_eq!(고른것.len(), 3, "세 줄을 골랐다");

    let request = panel
        .handle_list_action(
            FileListAction::Context {
                index: Some(1),
                pos: crate::ui::geom::Point::default(),
            },
            &repaint,
        )
        .expect("로컬 탭에서는 요청이 만들어져야 한다");
    assert_eq!(request.targets, 고른것);

    let 배경 = panel
        .handle_list_action(
            FileListAction::Context {
                index: None,
                pos: crate::ui::geom::Point::default(),
            },
            &repaint,
        )
        .expect("배경 메뉴도 요청은 만들어진다");
    assert!(배경.targets.is_empty(), "빈 곳 우클릭은 대상이 없다");
}

#[test]
fn 여러_폴더에_걸친_선택의_셸_메뉴는_첫_항목의_폴더로_좁힌다() {
    let (folder, targets) = narrow_to_first_folder(
        std::path::PathBuf::from(r"C:\Docs"),
        vec![
            (std::path::PathBuf::from(r"C:\Docs\sub\a.txt"), false),
            (std::path::PathBuf::from(r"C:\Docs\b.txt"), false),
            (std::path::PathBuf::from(r"C:\Docs\sub\c"), true),
        ],
    );
    assert_eq!(folder, std::path::PathBuf::from(r"C:\Docs\sub"));
    assert_eq!(
        targets,
        vec![
            (std::path::PathBuf::from(r"C:\Docs\sub\a.txt"), false),
            (std::path::PathBuf::from(r"C:\Docs\sub\c"), true),
        ]
    );
}

#[test]
fn 폴더로_옮기면_가_본_곳이_남는다() {
    // FR-75 — 빠른 이동 팔레트의 최근 경로는 실제로 옮겨 간 폴더다. 한 번 거두면 비워진다
    let (ctx, mut icons, mut cache) = cache_fixture();
    let target = std::path::PathBuf::from(r"C:\간곳");
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\처음곳"));
    panel.start_load(target.clone(), PendingNav::Push, &ctx);
    panel.apply_enumerated(
        EnumOutcome::Ok(batch(&["a.txt"])),
        &mut icons,
        &mut cache,
        &ctx,
    );
    assert_eq!(panel.take_visited(), Some(target.clone()));
    assert_eq!(panel.take_visited(), None, "거둔 뒤에도 남았다");

    // 캐시로 먼저 옮긴 이동은 실제 결과가 와서 확정될 때 남는다
    let cached = std::path::PathBuf::from(r"C:\캐시곳");
    cache.put(&cached, &batch(&["..", "b.txt"]));
    panel.start_load(cached.clone(), PendingNav::Push, &ctx);
    panel.try_cache_hit(&mut icons, &mut cache);
    assert_eq!(panel.take_visited(), None, "확정 전에 남겼다");
    panel.apply_enumerated(
        EnumOutcome::Ok(batch(&["b.txt"])),
        &mut icons,
        &mut cache,
        &ctx,
    );
    assert_eq!(panel.take_visited(), Some(cached));
}

#[test]
fn 새로_고침은_가_본_곳을_남기지_않는다() {
    // 같은 폴더를 다시 읽는 길(F5·감시)은 이동이 아니다
    let (ctx, mut icons, mut cache) = cache_fixture();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\처음곳"));
    panel.pending_dir = std::path::PathBuf::from(r"C:\처음곳");
    panel.pending_nav = PendingNav::None;
    panel.apply_enumerated(
        EnumOutcome::Ok(batch(&["a.txt"])),
        &mut icons,
        &mut cache,
        &ctx,
    );
    assert_eq!(panel.take_visited(), None);
}

#[test]
fn 열지_못한_폴더는_가_본_곳이_아니다() {
    let (ctx, mut icons, mut cache) = cache_fixture();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\처음곳"));
    panel.start_load(
        std::path::PathBuf::from(r"C:\막힌곳"),
        PendingNav::Push,
        &ctx,
    );
    panel.apply_enumerated(EnumOutcome::AccessDenied, &mut icons, &mut cache, &ctx);
    assert_eq!(panel.take_visited(), None);
}

#[test]
fn 캐시로_먼저_옮긴_뒤_되돌리면_가_본_곳이_아니다() {
    // FR-68 의 되돌리기 — 없는 폴더로 판명나 직전 폴더로 돌아갔으면 남기지 않는다
    let (ctx, mut icons, mut cache) = cache_fixture();
    let ghost = std::path::PathBuf::from(r"C:\사라진곳");
    cache.put(&ghost, &batch(&["a.txt"]));
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\처음곳"));
    panel.start_load(ghost, PendingNav::Push, &ctx);
    panel.try_cache_hit(&mut icons, &mut cache);
    panel.apply_enumerated(EnumOutcome::NotFound, &mut icons, &mut cache, &ctx);
    assert_eq!(panel.take_visited(), None);
}

#[test]
fn switch_tab_은_그_탭으로_바꾼다() {
    // FR-75 — 팔레트에서 고른 탭으로 간다
    let repaint = crate::ui::repaint::Repaint::noop();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\첫탭"));
    panel.open_local_tab(std::path::PathBuf::from(r"C:\둘째탭"), &repaint);
    assert_eq!(panel.active_tab(), 1);
    panel.switch_tab(0, &repaint);
    assert_eq!(panel.active_tab(), 0, "고른 탭으로 바뀌지 않았다");
}

#[test]
fn navigate_to_는_히스토리에_남는다() {
    // FR-75 — 팔레트에서 고른 경로는 주소창 이동과 같아 뒤로 가기로 돌아올 수 있다
    let (ctx, mut icons, mut cache) = cache_fixture();
    let start = std::path::PathBuf::from(r"C:\처음곳");
    let target = std::path::PathBuf::from(r"C:\고른곳");
    let mut panel = PanelState::new(start.clone());
    panel.navigate_to(target.clone(), &ctx);
    panel.apply_enumerated(
        EnumOutcome::Ok(batch(&["a.txt"])),
        &mut icons,
        &mut cache,
        &ctx,
    );
    assert_eq!(panel.dir(), target);
    assert_eq!(
        panel.tabs.active_mut().history.back().cloned(),
        Some(start),
        "히스토리에 남지 않았다"
    );
}

#[test]
fn 감시_재읽기_뒤에도_포커스_행이_남는다() {
    // FR-77 — 같은 폴더를 다시 읽어도(감시·F5) 화살표는 옮기던 자리에서 잇는다
    let (ctx, mut icons, mut cache) = cache_fixture();
    let docs = std::path::PathBuf::from(r"C:\Docs");
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    panel.pending_dir = docs.clone();
    panel.pending_nav = PendingNav::None;
    panel.apply_enumerated(
        EnumOutcome::Ok(batch(&["b.txt", "c.txt", "d.txt"])),
        &mut icons,
        &mut cache,
        &ctx,
    );
    // `..` 다음 b → c 로 옮긴다
    panel.move_selection(true, false);
    panel.move_selection(true, false);
    panel.move_selection(true, false);
    assert_eq!(panel.selected_local(), vec![(docs.join("c.txt"), false)]);

    // 앞에 새 파일이 생겨 다시 읽힌다
    panel.pending_dir = docs.clone();
    panel.pending_nav = PendingNav::None;
    panel.apply_enumerated(
        EnumOutcome::Ok(batch(&["a.txt", "b.txt", "c.txt", "d.txt"])),
        &mut icons,
        &mut cache,
        &ctx,
    );
    panel.move_selection(true, false);
    assert_eq!(
        panel.selected_local(),
        vec![(docs.join("d.txt"), false)],
        "포커스 행을 잃어 다른 자리에서 시작했다"
    );
}

#[test]
fn 재읽기_뒤에도_미리보기_대상이_남는다() {
    // FR-76 — 쓰이고 있는 파일을 미리보는 동안 감시가 폴더를 다시 읽어도 대상이 사라지지 않는다
    let (ctx, mut icons, mut cache) = cache_fixture();
    let docs = std::path::PathBuf::from(r"C:\Docs");
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    for names in [&["b.txt", "c.txt"][..], &["a.txt", "b.txt", "c.txt"][..]] {
        panel.pending_dir = docs.clone();
        panel.pending_nav = PendingNav::None;
        panel.apply_enumerated(EnumOutcome::Ok(batch(names)), &mut icons, &mut cache, &ctx);
        if names.len() == 2 {
            // `..` 다음 b → c
            for _ in 0..3 {
                panel.move_selection(true, false);
            }
        }
    }
    assert!(
        matches!(
            panel.preview_target(),
            crate::ui::preview::PreviewTarget::File { ref path, .. } if *path == docs.join("c.txt")
        ),
        "{:?}",
        panel.preview_target()
    );
}

/// zip 에 들어간 패널 — 목차 워커를 거치지 않고 탭 모델만 zip 으로 세운다(세션·새 탭 시험용)
fn zipped_panel(inner: &str) -> PanelState {
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\받은 파일"));
    let tab = panel.tabs.active_mut();
    tab.enter_zip(std::path::PathBuf::from(r"C:\받은 파일\자료.zip"));
    if !inner.is_empty() {
        tab.set_zip_inner(inner.to_owned());
    }
    panel
}

#[test]
fn zip_탭은_세션에_zip이_있는_폴더로_저장된다() {
    // FR-78 — 세션 스키마를 바꾸지 않는다: 다시 띄우면 zip 이 있는 폴더의 로컬 탭이다
    let panel = zipped_panel("문서");
    assert_eq!(
        panel.tab_specs(),
        vec![TabSpec::Local(std::path::PathBuf::from(r"C:\받은 파일"))]
    );
}

#[test]
fn zip_탭에서_새_탭은_zip이_있는_폴더다() {
    let repaint = crate::ui::repaint::Repaint::noop();
    let mut panel = zipped_panel("문서");
    panel.new_tab(&repaint);
    assert_eq!(
        panel.tabs.active().source,
        TabSource::Local(std::path::PathBuf::from(r"C:\받은 파일"))
    );
}

/// 시험 zip 이 든 폴더 — `자료.zip`(문서/a.txt · 문서/사진/b.png · top.txt)과 zip 이 아닌 `가짜.zip`
fn zip_fixture(tag: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    use std::io::Write;
    let dir = std::env::temp_dir().join(format!("moa_zip_panel_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("시험 폴더");
    let archive = dir.join("자료.zip");
    let mut writer = zip::ZipWriter::new(std::fs::File::create(&archive).expect("zip"));
    let options = zip::write::SimpleFileOptions::default();
    for (name, body) in [
        ("문서/a.txt", &b"a"[..]),
        ("문서/사진/b.png", &b"b"[..]),
        ("top.txt", &b"top"[..]),
    ] {
        writer.start_file(name, options).expect("항목");
        writer.write_all(body).expect("본문");
    }
    writer.finish().expect("zip 닫기");
    std::fs::write(dir.join("가짜.zip"), b"not a zip").expect("가짜");
    (dir, archive)
}

/// 지금 보이는 행 이름들 — 로컬·zip 목록
fn shown(panel: &PanelState) -> Vec<String> {
    match panel.list.model() {
        crate::ui::file_list::ListModel::Local(rows)
        | crate::ui::file_list::ListModel::Zip(rows) => {
            rows.iter().map(|e| e.name_string()).collect()
        }
        crate::ui::file_list::ListModel::Remote(_) => Vec::new(),
    }
}

#[test]
fn zip_탭은_local_dir이_없어_쓰기_대상이_아니다() {
    // FR-78 — 붙여넣기·OS 드롭·새 폴더가 모두 이 값으로 가른다(앱 층 대입은 리뷰가 지키는 자리)
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\받은 파일"));
    panel.enter_zip_for_test(std::path::PathBuf::from(r"C:\받은 파일\자료.zip"));
    assert_eq!(panel.local_dir(), None);
    assert!(!panel.is_remote());
    assert!(panel.is_zip());
}

#[test]
fn 로컬_탭의_local_dir은_그_폴더다() {
    let panel = PanelState::new(std::path::PathBuf::from(r"C:\테스트"));
    assert_eq!(panel.local_dir(), Some(std::path::Path::new(r"C:\테스트")));
}

#[test]
fn 썸네일을_기다리는_동안은_스스로_깨어난다() {
    // 이 신호가 없으면 사진이 사용자가 마우스를 움직일 때까지 안 나타난다(F-8 실측)
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    panel.thumbs.request(
        std::path::Path::new(r"C:\Users\아직없음.jpg"),
        crate::fs::enumerate::FileStamp::default(),
    );

    assert_eq!(
        panel.poll_thumbnails(),
        Some(THUMB_POLL_INTERVAL),
        "결과를 기다리는데 다시 깨어날 시점을 알리지 않았다"
    );
}

#[test]
fn 내용이_바뀐_썸네일을_기다리는_동안은_만기에_깨어난다() {
    // 파일이 멈춘 뒤에는 감시 통지도 입력도 없다 — 만기에 깨지 않으면 재요청 시점이 오지 않아
    // 새 그림이 사용자가 마우스를 움직일 때까지 안 나온다
    use crate::fs::enumerate::FileStamp;
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    let path = std::path::PathBuf::from(r"C:\Users\받는중.jpg");
    let old = FileStamp {
        size: 1,
        modified: 1,
    };
    panel
        .thumbs
        .accept_for_test_stamped(path.clone(), old, Some(sample_thumb()));
    let changed = FileStamp {
        size: 2,
        modified: 2,
    };
    panel
        .thumbs
        .request_at(&path, changed, std::time::Instant::now());
    let due = panel.poll_thumbnails();
    assert!(
        due.is_some_and(|d| !d.is_zero() && d <= crate::fs::thumbnail::SETTLE),
        "안정 대기 중인데 만기에 깨어날 시점을 알리지 않았다: {due:?}"
    );
}

/// 폴더 열거·zip 목차 워커가 끝날 때까지 돌린다
fn settle(
    panel: &mut PanelState,
    ctx: &crate::ui::repaint::Repaint,
    icons: &mut IconCache,
    cache: &mut crate::panel::dir_cache::DirCache,
) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    panel.poll(ctx, icons, cache);
    while (panel.load.is_loading() || panel.zip_load.is_loading())
        && std::time::Instant::now() < deadline
    {
        std::thread::sleep(std::time::Duration::from_millis(10));
        panel.poll(ctx, icons, cache);
    }
    assert!(
        !panel.load.is_loading() && !panel.zip_load.is_loading(),
        "5초 안에 끝나지 않았다"
    );
}

/// 그 이름의 행을 더블클릭하고 워커가 끝날 때까지 돌린다
fn open_row(
    panel: &mut PanelState,
    name: &str,
    ctx: &crate::ui::repaint::Repaint,
    icons: &mut IconCache,
    cache: &mut crate::panel::dir_cache::DirCache,
) {
    let rows = shown(panel);
    let index = rows
        .iter()
        .position(|row| row == name)
        .unwrap_or_else(|| panic!("{name} 행이 없다: {rows:?}"));
    panel.handle_list_action(FileListAction::Open(index), ctx);
    settle(panel, ctx, icons, cache);
}

/// 시험 폴더를 열고 `자료.zip` 에 들어간 패널
fn entered_zip(
    tag: &str,
) -> (
    PanelState,
    std::path::PathBuf,
    std::path::PathBuf,
    crate::ui::repaint::Repaint,
    IconCache,
    crate::panel::dir_cache::DirCache,
) {
    let (dir, archive) = zip_fixture(tag);
    let (ctx, mut icons, mut cache) = cache_fixture();
    let mut panel = PanelState::new(dir.clone());
    settle(&mut panel, &ctx, &mut icons, &mut cache);
    open_row(&mut panel, "자료.zip", &ctx, &mut icons, &mut cache);
    (panel, dir, archive, ctx, icons, cache)
}

#[test]
fn zip_탭_더블클릭하면_zip_안으로_들어간다() {
    // FR-78 — 목차를 다 읽은 뒤에 zip 탭으로 커밋한다
    let (panel, dir, archive, ..) = entered_zip("enter");
    assert_eq!(
        panel.tabs.active().source.zip_location(),
        Some((archive.as_path(), ""))
    );
    let mut names = shown(&panel);
    names.sort();
    assert_eq!(names, ["..", "top.txt", "문서"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn zip_탭_안_폴더를_열면_그_안으로_간다() {
    let (mut panel, dir, archive, ctx, mut icons, mut cache) = entered_zip("inner");
    open_row(&mut panel, "문서", &ctx, &mut icons, &mut cache);
    assert_eq!(
        panel.tabs.active().source.zip_location(),
        Some((archive.as_path(), "문서"))
    );
    let mut names = shown(&panel);
    names.sort();
    assert_eq!(names, ["..", "a.txt", "사진"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn zip_탭_뿌리의_점점은_zip이_있는_폴더로_나온다() {
    let (mut panel, dir, _archive, ctx, mut icons, mut cache) = entered_zip("parent");
    open_row(&mut panel, "..", &ctx, &mut icons, &mut cache);
    assert_eq!(panel.tabs.active().source, TabSource::Local(dir.clone()));
    assert!(shown(&panel).iter().any(|name| name == "자료.zip"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn zip_탭_뿌리에서_뒤로_가면_zip이_있는_폴더다() {
    let (mut panel, dir, _archive, ctx, mut icons, mut cache) = entered_zip("back_out");
    panel.go_back(&ctx);
    settle(&mut panel, &ctx, &mut icons, &mut cache);
    assert_eq!(panel.tabs.active().source, TabSource::Local(dir.clone()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn zip_탭_안에서_뒤로_앞으로_오간다() {
    let (mut panel, dir, archive, ctx, mut icons, mut cache) = entered_zip("history");
    open_row(&mut panel, "문서", &ctx, &mut icons, &mut cache);
    panel.go_back(&ctx);
    settle(&mut panel, &ctx, &mut icons, &mut cache);
    assert_eq!(
        panel.tabs.active().source.zip_location(),
        Some((archive.as_path(), ""))
    );
    panel.go_forward(&ctx);
    settle(&mut panel, &ctx, &mut icons, &mut cache);
    assert_eq!(
        panel.tabs.active().source.zip_location(),
        Some((archive.as_path(), "문서"))
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn zip_탭_위로_가기는_안의_부모로_간다() {
    let (mut panel, dir, archive, ctx, mut icons, mut cache) = entered_zip("up");
    open_row(&mut panel, "문서", &ctx, &mut icons, &mut cache);
    open_row(&mut panel, "사진", &ctx, &mut icons, &mut cache);
    panel.go_up(&ctx);
    settle(&mut panel, &ctx, &mut icons, &mut cache);
    assert_eq!(
        panel.tabs.active().source.zip_location(),
        Some((archive.as_path(), "문서"))
    );
    panel.go_up(&ctx);
    settle(&mut panel, &ctx, &mut icons, &mut cache);
    panel.go_up(&ctx);
    settle(&mut panel, &ctx, &mut icons, &mut cache);
    assert_eq!(panel.tabs.active().source, TabSource::Local(dir.clone()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn zip_탭_열지_못하면_자리를_지키고_사유를_적는다() {
    let (dir, _archive) = zip_fixture("broken");
    let (ctx, mut icons, mut cache) = cache_fixture();
    let mut panel = PanelState::new(dir.clone());
    settle(&mut panel, &ctx, &mut icons, &mut cache);
    open_row(&mut panel, "가짜.zip", &ctx, &mut icons, &mut cache);
    assert_eq!(panel.tabs.active().source, TabSource::Local(dir.clone()));
    assert!(shown(&panel).iter().any(|name| name == "가짜.zip"));
    assert!(!panel.status.is_empty(), "실패 사유가 상태 줄에 없다");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn zip_탭_새로_고침은_zip을_다시_읽는다() {
    let (mut panel, dir, archive, ctx, mut icons, mut cache) = entered_zip("refresh");
    panel.refresh(&ctx);
    assert!(panel.zip_load.is_loading(), "zip 을 다시 읽지 않았다");
    assert!(!panel.load.is_loading(), "zip 탭에서 로컬 열거가 떴다");
    settle(&mut panel, &ctx, &mut icons, &mut cache);
    assert_eq!(
        panel.tabs.active().source.zip_location(),
        Some((archive.as_path(), ""))
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn zip_탭에서_우클릭은_메뉴를_세우지_않는다() {
    let (mut panel, dir, _archive, ctx, ..) = entered_zip("context");
    for index in [None, Some(1)] {
        let request = panel.context_menu(index, crate::ui::geom::Point::default(), &ctx);
        assert!(request.is_none(), "셸 메뉴를 청했다");
        assert!(panel.remote_menu_at.is_none(), "원격 메뉴 자리를 세웠다");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn zip_탭에서_새_폴더는_만들지_않는다() {
    let (mut panel, dir, _archive, ctx, ..) = entered_zip("new_folder");
    panel.new_folder(&ctx);
    assert!(!panel.create.is_running(), "zip 탭에서 새 폴더를 만들었다");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn zip_탭에서_새_파일은_만들지_않는다() {
    let (mut panel, dir, _archive, ctx, ..) = entered_zip("new_file");
    panel.new_file(&ctx);
    assert!(!panel.create.is_running(), "zip 탭에서 새 파일을 만들었다");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn zip_탭에서_드롭은_받지_않는다() {
    let (panel, dir, ..) = entered_zip("drop");
    assert_eq!(panel.drop_target(None), None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn zip_탭에서_검색은_시작하지_않는다() {
    let (mut panel, dir, _archive, ctx, ..) = entered_zip("search");
    panel.change_filter("a", &ctx);
    panel.start_search(&ctx);
    assert!(
        !panel.search.is_running(),
        "zip 탭에서 하위 폴더 검색이 떴다"
    );
    assert!(!panel.list.is_searching());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn zip_탭에서_감시_통지는_다시_읽지_않는다() {
    let (mut panel, dir, _archive, ctx, ..) = entered_zip("watch");
    assert!(
        panel.watch.is_none(),
        "zip 에 들어가도 옛 폴더 감시가 남았다"
    );
    // 남은 감시가 있다고 해도 zip 화면이 로컬 목록으로 덮이면 안 된다
    let (tx, rx) = std::sync::mpsc::channel();
    tx.send(()).expect("통지");
    panel.watch = Some(DirWatch {
        watcher: crate::fs::watcher::DirWatcher::start(
            dir.clone(),
            std::sync::mpsc::channel().0,
            None,
        ),
        rx,
    });
    panel.poll_watch(&ctx);
    assert!(
        !panel.load.is_loading(),
        "감시 통지로 로컬 열거 워커가 떴다"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn zip_탭에서_미리보기_대상은_없다() {
    let (mut panel, dir, ..) = entered_zip("preview");
    let index = shown(&panel)
        .iter()
        .position(|name| name == "top.txt")
        .expect("top");
    panel.list.toggle_select(index);
    assert!(matches!(
        panel.preview_target(),
        crate::ui::preview::PreviewTarget::Nothing
    ));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn zip_탭의_local_dir은_없다() {
    let (panel, dir, ..) = entered_zip("local_dir");
    assert_eq!(panel.local_dir(), None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn zip_탭에서_고른_것은_로컬_선택이_아니다() {
    // 삭제·클립보드 담기·일괄 이름은 `selected_local()` 을 거친다 — zip 이면 빈 목록이다
    let (mut panel, dir, ..) = entered_zip("selected");
    for index in 0..shown(&panel).len() {
        panel.list.toggle_select(index);
    }
    assert!(panel.selected_local().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

fn enumerated(panel: &mut PanelState, outcome: EnumOutcome, icons: &mut IconCache) {
    panel.apply_enumerated(
        outcome,
        icons,
        &mut crate::panel::dir_cache::DirCache::new(),
        &crate::ui::repaint::Repaint::noop(),
    );
}

fn commit_dir(panel: &mut PanelState, dir: &str, icons: &mut IconCache) {
    panel.pending_dir = std::path::PathBuf::from(dir);
    panel.pending_nav = PendingNav::None;
    enumerated(panel, EnumOutcome::Ok(Vec::new()), icons);
}

fn docs_panel(icons: &mut IconCache) -> PanelState {
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    panel.pending_dir = std::path::PathBuf::from(r"C:\Docs");
    panel.pending_nav = PendingNav::None;
    enumerated(
        &mut panel,
        EnumOutcome::Ok(batch(&["a.txt", "b.txt", "z.txt"])),
        icons,
    );
    assert_eq!(panel.list.len(), 4, "`..` + 항목 셋이어야 한다");
    panel
}

fn panel_after_failure(
    outcome: EnumOutcome,
    icons: &mut IconCache,
) -> (PanelState, std::path::PathBuf) {
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    panel.deferred_start = None;
    commit_dir(&mut panel, r"C:\Users", icons);
    let target = std::path::PathBuf::from(r"Z:\");
    panel.pending_dir = target.clone();
    panel.pending_nav = PendingNav::Push;
    enumerated(&mut panel, outcome, icons);
    (panel, target)
}

#[test]
fn 같은_폴더를_다시_읽어도_뒤쪽_조각의_선택이_남는다() {
    let mut icons = IconCache::new();
    let mut panel = docs_panel(&mut icons);
    panel.list.toggle_select(3);
    let z = vec![std::path::PathBuf::from(r"C:\Docs\z.txt")];
    assert_eq!(panel.list.selected_paths(), z);
    panel.pending_dir = std::path::PathBuf::from(r"C:\Docs");
    panel.apply_partial(batch(&["a.txt"]), &mut icons);
    panel.apply_partial(batch(&["b.txt"]), &mut icons);
    enumerated(&mut panel, EnumOutcome::Ok(batch(&["z.txt"])), &mut icons);
    assert_eq!(panel.list.len(), 4, "다 읽은 뒤 항목이 모자라거나 겹쳤다");
    assert_eq!(
        panel.list.selected_paths(),
        z,
        "뒤쪽 조각에 든 항목의 선택이 사라졌다"
    );
}

#[test]
fn 같은_폴더를_다시_읽으면_첫_조각이_목록을_줄이지_않는다() {
    let mut icons = IconCache::new();
    let mut panel = docs_panel(&mut icons);
    panel.pending_dir = std::path::PathBuf::from(r"C:\Docs");
    panel.apply_partial(batch(&["a.txt"]), &mut icons);
    assert_eq!(panel.list.len(), 4, "첫 조각이 그려 둔 목록을 줄였다");
}

#[test]
fn 다른_폴더로_가는_열거는_첫_조각부터_그린다() {
    let mut icons = IconCache::new();
    let mut panel = docs_panel(&mut icons);
    panel.pending_dir = std::path::PathBuf::from(r"C:\Other");
    panel.pending_nav = PendingNav::Push;
    panel.apply_partial(batch(&["x.txt"]), &mut icons);
    assert_eq!(panel.dir(), std::path::Path::new(r"C:\Other"));
    assert_eq!(panel.list.len(), 2, "새 폴더의 첫 조각이 그려지지 않았다");
}

#[test]
fn 배치를_흘리던_중_끊기면_그린_것을_지우지_않는다() {
    let mut icons = IconCache::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    panel.pending_dir = std::path::PathBuf::from(r"C:\Docs");
    panel.pending_nav = PendingNav::None;
    panel.apply_partial(batch(&["a.txt", "b.txt"]), &mut icons);
    assert_eq!(panel.list.len(), 3);
    enumerated(&mut panel, EnumOutcome::Error { network: true }, &mut icons);
    assert_eq!(panel.list.len(), 3, "부분 목록이 지워졌다");
    assert!(!panel.status.is_empty(), "사유가 상태 줄에 적히지 않았다");
    assert!(
        panel.pending_dir.as_os_str().is_empty(),
        "끝난 요청의 경로가 남았다"
    );
}

#[test]
fn 조각이_없었으면_완료_조각이_종전대로_목록을_갈아_끼운다() {
    let mut icons = IconCache::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    panel.pending_dir = std::path::PathBuf::from(r"C:\Docs");
    panel.pending_nav = PendingNav::None;
    enumerated(
        &mut panel,
        EnumOutcome::Ok(batch(&["a.txt", "b.txt"])),
        &mut icons,
    );
    assert_eq!(panel.dir(), std::path::Path::new(r"C:\Docs"));
    assert_eq!(panel.list.len(), 3, "`..` + 항목 둘이어야 한다");
}

#[test]
fn 첫_배치가_커밋하고_완료_조각이_빈_경로를_덮어쓰지_않는다() {
    let mut icons = IconCache::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    panel.pending_dir = std::path::PathBuf::from(r"C:\Docs");
    panel.pending_nav = PendingNav::Push;
    panel.apply_partial(batch(&["a.txt"]), &mut icons);
    assert_eq!(
        panel.dir(),
        std::path::Path::new(r"C:\Docs"),
        "첫 배치가 커밋하지 않았다"
    );
    assert_eq!(panel.list.len(), 2, "첫 배치가 그려지지 않았다");
    enumerated(&mut panel, EnumOutcome::Ok(batch(&["b.txt"])), &mut icons);
    assert_eq!(
        panel.dir(),
        std::path::Path::new(r"C:\Docs"),
        "완료 조각이 빈 경로를 커밋했다"
    );
    assert_eq!(panel.list.len(), 3, "완료 조각이 앞선 배치를 지웠다");
}

#[test]
fn 검색이_아니면_변경_감시가_종전대로_다시_읽는다() {
    let mut icons = IconCache::new();
    let mut panel = docs_panel(&mut icons);
    let (tx, rx) = std::sync::mpsc::channel();
    let watcher = DirWatcher::start(std::env::temp_dir(), std::sync::mpsc::channel().0, None);
    panel.watch = Some(DirWatch { watcher, rx });
    tx.send(()).expect("감시 통지");
    panel.poll_watch(&crate::ui::repaint::Repaint::noop());
    assert!(panel.load.is_loading());
}

#[test]
fn 다른_폴더로_옮기는_중에_온_감시_통지는_이동을_덮지_않는다() {
    let mut icons = IconCache::new();
    let mut panel = docs_panel(&mut icons);
    let repaint = crate::ui::repaint::Repaint::noop();
    let target = std::env::temp_dir().join("moa-panel-watch-during-nav");
    panel.navigate_to(target.clone(), &repaint);
    let (tx, rx) = std::sync::mpsc::channel();
    let watcher = DirWatcher::start(std::env::temp_dir(), std::sync::mpsc::channel().0, None);
    panel.watch = Some(DirWatch { watcher, rx });
    tx.send(()).expect("감시 통지");
    panel.poll_watch(&repaint);
    assert_eq!(
        panel.pending_dir, target,
        "감시 통지가 옮겨 가던 폴더를 덮었다"
    );
}

#[test]
fn 고른_것이_있으면_상태_줄에_선택_통계가_선다() {
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let mut icons = IconCache::new();
    let mut panel = docs_panel(&mut icons);
    let is_item_count = |text: &str| text.starts_with("폴더 ") && text.contains("파일 ");
    panel.list.toggle_select(1);
    panel.list.toggle_select(2);
    assert_eq!(panel.status_summary(), "2개 선택 · 0.00 KB");
    panel.list.toggle_select(1);
    panel.list.toggle_select(2);
    let 풂 = panel.status_summary();
    assert!(is_item_count(&풂), "선택을 풀었는데 항목 수가 없다: {풂}");
}

#[test]
fn 권한이_없으면_그_폴더로_옮기고_목록_자리에_사유를_적는다() {
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let mut icons = IconCache::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    panel.deferred_start = None;
    commit_dir(&mut panel, r"C:\Users", &mut icons);
    let denied = std::path::PathBuf::from(r"C:\Documents and Settings");
    panel.pending_dir = denied.clone();
    panel.pending_nav = PendingNav::Push;
    enumerated(&mut panel, EnumOutcome::AccessDenied, &mut icons);
    assert_eq!(
        panel.tabs.active().source.local_path(),
        Some(denied.as_path()),
        "권한이 막힌 폴더로 옮기지 않았다"
    );
    assert!(panel.status.is_empty(), "상태 줄에 사유가 남았다");
    assert_eq!(panel.list.counts(), (0, 0), "이전 목록이 남았다");
    assert_eq!(
        panel.blocked_hint(),
        Some("이 폴더를 열 권한이 없어 내용을 표시할 수 없습니다")
    );
    assert!(panel.watch.is_none(), "읽지 못한 폴더를 감시하고 있다");
    commit_dir(&mut panel, r"C:\Users", &mut icons);
    assert!(panel.blocked_hint().is_none(), "안내가 그대로 남았다");
}

#[test]
fn 그_밖의_열기_실패도_같은_자리에_사유를_적는다() {
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let mut icons = IconCache::new();
    let (panel, target) = panel_after_failure(EnumOutcome::Error { network: false }, &mut icons);
    assert_eq!(
        panel.tabs.active().source.local_path(),
        Some(target.as_path())
    );
    assert!(panel.status.is_empty(), "상태 줄에 사유가 남았다");
    assert_eq!(
        panel.blocked_hint(),
        Some("이 폴더를 여는 중 문제가 생겨 내용을 표시할 수 없습니다")
    );
}

#[test]
fn 네트워크가_끊기면_그_경로로_옮기고_목록_자리에_사유를_적는다() {
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let mut icons = IconCache::new();
    let (panel, target) = panel_after_failure(EnumOutcome::Error { network: true }, &mut icons);
    assert_eq!(
        panel.tabs.active().source.local_path(),
        Some(target.as_path())
    );
    assert!(panel.status.is_empty(), "상태 줄에 사유가 남았다");
    assert_eq!(panel.list.counts(), (0, 0), "이전 목록이 남았다");
    assert!(panel.watch.is_none(), "읽지 못한 폴더를 감시하고 있다");
    assert_eq!(
        panel.blocked_hint(),
        Some("네트워크 드라이브에 연결할 수 없어 내용을 표시할 수 없습니다")
    );
}

#[test]
fn 찾을_수_없는_폴더는_현_위치를_지킨다() {
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let mut icons = IconCache::new();
    let (panel, _) = panel_after_failure(EnumOutcome::NotFound, &mut icons);
    assert_eq!(
        panel.tabs.active().source.local_path(),
        Some(std::path::Path::new(r"C:\Users")),
        "없는 폴더로 옮겼다"
    );
    assert!(
        panel.status.contains("찾을 수 없습니다"),
        "{}",
        panel.status
    );
    assert!(panel.blocked_hint().is_none());
}

#[test]
fn 다_읽고_나면_자리표시를_거둔다() {
    let mut icons = IconCache::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    enumerated(&mut panel, EnumOutcome::Ok(Vec::new()), &mut icons);
    assert!(!panel.shows_loading_placeholder());
}

#[test]
fn 처음_읽는_중에는_목록_자리에_자리표시를_세운다() {
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    panel.start_load(
        std::path::PathBuf::from(r"C:\Users"),
        PendingNav::None,
        &crate::ui::repaint::Repaint::noop(),
    );
    assert!(panel.shows_loading_placeholder());
}

#[test]
fn 목록이_있는_폴더에서_옮기는_중에는_이전_목록을_둔다() {
    let mut icons = IconCache::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    panel.pending_dir = std::path::PathBuf::from(r"C:\Users");
    enumerated(
        &mut panel,
        EnumOutcome::Ok(vec![local_entry("Documents", true)]),
        &mut icons,
    );
    assert_eq!(panel.list.len(), 2, "읽은 목록이 서지 않았다");
    panel.start_load(
        std::path::PathBuf::from(r"C:\Users\Public"),
        PendingNav::Push,
        &crate::ui::repaint::Repaint::noop(),
    );
    assert!(!panel.shows_loading_placeholder());
    assert!(panel.list.len() > 1, "이전 폴더의 목록이 사라졌다");
}

#[test]
fn 다른_폴더로_옮기면_폴더_크기를_버린다() {
    let mut icons = IconCache::new();
    let mut panel = docs_panel(&mut icons);
    let repaint = crate::ui::repaint::Repaint::noop();
    let 사진 = || vec![std::path::PathBuf::from(r"C:\Docs\사진")];
    panel.sizes.request(사진(), &repaint);
    assert_eq!(panel.sizes.request(사진(), &repaint), 0);
    commit_dir(&mut panel, r"C:\Other", &mut icons);
    assert_eq!(
        panel.sizes.request(사진(), &repaint),
        1,
        "옮긴 뒤에도 옛 폴더의 요청 기록이 남았다"
    );
}

#[test]
fn 같은_폴더를_다시_읽으면_썸네일을_지킨다() {
    let mut icons = IconCache::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    commit_dir(&mut panel, r"C:\Users", &mut icons);
    panel.thumbs.accept_for_test(
        std::path::PathBuf::from(r"C:\Users\사진.jpg"),
        Some(sample_thumb()),
    );
    commit_dir(&mut panel, r"C:\Users", &mut icons);
    assert_eq!(panel.thumbs.len(), 1, "같은 폴더인데 썸네일을 버렸다");
}

#[test]
fn 폴더를_옮기면_썸네일을_놓는다() {
    let mut icons = IconCache::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    commit_dir(&mut panel, r"C:\Users", &mut icons);
    panel.thumbs.accept_for_test(
        std::path::PathBuf::from(r"C:\Users\사진.jpg"),
        Some(sample_thumb()),
    );
    assert_eq!(panel.thumbs.len(), 1, "사전 준비 실패");
    commit_dir(&mut panel, r"C:\Windows", &mut icons);
    assert_eq!(panel.thumbs.len(), 0);
}

#[test]
fn 탭을_바꿔_폴더가_달라져도_썸네일을_놓는다() {
    let mut icons = IconCache::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    commit_dir(&mut panel, r"C:\Users", &mut icons);
    panel.thumbs.accept_for_test(
        std::path::PathBuf::from(r"C:\Users\사진.jpg"),
        Some(sample_thumb()),
    );
    panel
        .tabs
        .add(crate::panel::tabs::TabState::new(std::path::PathBuf::from(
            r"C:\Windows",
        )));
    commit_dir(&mut panel, r"C:\Windows", &mut icons);
    assert_eq!(panel.thumbs.len(), 0, "이전 폴더의 썸네일이 남았다");
    panel.thumbs.accept_for_test(
        std::path::PathBuf::from(r"C:\Windows\그림.png"),
        Some(sample_thumb()),
    );
    assert!(panel.tabs.switch(0), "첫 탭으로 되돌아가지 못했다");
    commit_dir(&mut panel, r"C:\Users", &mut icons);
    assert_eq!(panel.thumbs.len(), 0, "되돌아가는 전환에서 남았다");
}

#[test]
fn 목록_자리는_읽는_중_자리표시_안내_목록으로_갈린다() {
    let _guard = crate::i18n::LanguageGuard::lock(crate::app::settings::LanguageSetting::Korean);
    let mut icons = IconCache::new();
    let mut panel = docs_panel(&mut icons);
    assert_eq!(panel.list_area(), ListArea::Items);
    commit_dir(&mut panel, r"C:\빈폴더", &mut icons);
    assert_eq!(panel.list_area(), ListArea::Hint("이 폴더는 비어 있습니다"));
    let (blocked, _) = panel_after_failure(EnumOutcome::AccessDenied, &mut icons);
    assert_eq!(
        blocked.list_area(),
        ListArea::Hint("이 폴더를 열 권한이 없어 내용을 표시할 수 없습니다")
    );
    panel.hold_empty_loading_for_test();
    assert_eq!(panel.list_area(), ListArea::Loading);
}

#[test]
fn 관측은_한_번_올리면_비워진다() {
    let mut icons = IconCache::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\"));
    panel.deferred_start = None;
    panel.pending_dir = std::path::PathBuf::from(r"Z:\");
    panel.pending_nav = PendingNav::Push;
    enumerated(&mut panel, EnumOutcome::Error { network: true }, &mut icons);
    assert_eq!(
        panel.take_observed_drive(),
        Some((std::path::PathBuf::from(r"Z:\"), false))
    );
    assert_eq!(
        panel.take_observed_drive(),
        None,
        "한 번 올린 관측이 남았다"
    );
}

#[test]
fn 숨김_항목만_흐려진다() {
    let mut icons = IconCache::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    let mut 숨김 = local_entry("숨김.txt", false);
    숨김.attributes = windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_HIDDEN.0;
    panel.pending_dir = std::path::PathBuf::from(r"C:\Users");
    enumerated(
        &mut panel,
        EnumOutcome::Ok(vec![local_entry("보통.txt", false), 숨김]),
        &mut icons,
    );
    let hidden_of = |name: &str| {
        (0..panel.list.len()).find_map(|index| {
            let row = panel
                .list
                .row_view(index, &[crate::ui::list_details::ColumnKind::Name])?;
            (row.cells.first().map(String::as_str) == Some(name)).then_some(row.hidden)
        })
    };
    assert_eq!(hidden_of("숨김.txt"), Some(true));
    assert_eq!(hidden_of("보통.txt"), Some(false));
}

fn observation_after(
    outcome: EnumOutcome,
    icons: &mut IconCache,
) -> Option<(std::path::PathBuf, bool)> {
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    panel.deferred_start = None;
    commit_dir(&mut panel, r"C:\Users", icons);
    panel.pending_dir = std::path::PathBuf::from(r"Z:\Docs");
    panel.pending_nav = PendingNav::Push;
    enumerated(&mut panel, outcome, icons);
    panel.observed_drive.clone()
}

#[test]
fn 열어_본_결과를_닿았는가로_갈라_올린다() {
    let mut icons = IconCache::new();
    let 경로 = std::path::PathBuf::from(r"Z:\Docs");
    for outcome in [EnumOutcome::Ok(Vec::new()), EnumOutcome::AccessDenied] {
        let 갈래 = format!("{outcome:?}");
        assert_eq!(
            observation_after(outcome, &mut icons),
            Some((경로.clone(), true)),
            "{갈래}"
        );
    }
    for outcome in [
        EnumOutcome::Error { network: true },
        EnumOutcome::Error { network: false },
        EnumOutcome::NotFound,
    ] {
        let 갈래 = format!("{outcome:?}");
        assert_eq!(
            observation_after(outcome, &mut icons),
            Some((경로.clone(), false)),
            "{갈래}"
        );
    }
}

#[test]
fn 썸네일을_올린_프레임은_곧바로_다시_그리라고_알린다() {
    let dir = std::env::temp_dir().join(format!("moa-thumb-arrive-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("시험 폴더");
    let photo = dir.join("그림.png");
    image::RgbaImage::from_pixel(64, 64, image::Rgba([200, 30, 30, 255]))
        .save(&photo)
        .expect("시험 그림");
    let mut panel = PanelState::new(dir.clone());
    panel
        .thumbs
        .request(&photo, crate::fs::enumerate::FileStamp::default());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let mut woke = None;
    while std::time::Instant::now() < deadline {
        woke = panel.poll_thumbnails();
        if woke == Some(std::time::Duration::ZERO) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(
        woke,
        Some(std::time::Duration::ZERO),
        "썸네일이 도착한 프레임에 곧바로 다시 그리라고 알리지 않았다"
    );
    assert!(
        panel.thumbs.has_image(&photo),
        "도착한 썸네일이 캐시에 없다"
    );
}

fn photo_panel(icons: &mut IconCache, mode: ViewMode) -> PanelState {
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    panel.pending_dir = std::path::PathBuf::from(r"C:\Docs");
    panel.pending_nav = PendingNav::None;
    enumerated(
        &mut panel,
        EnumOutcome::Ok(vec![
            local_entry("문서", true),
            local_entry("사진1.jpg", false),
            local_entry("사진2.jpg", false),
        ]),
        icons,
    );
    panel.set_view_mode(mode);
    panel
}

fn thumb_requests(panel: &mut PanelState) -> Vec<std::path::PathBuf> {
    let mut visible = Vec::new();
    for index in 0..panel.list.len() {
        panel.thumbnail(index, &mut visible);
    }
    visible.into_iter().map(|(path, _)| path).collect()
}

#[test]
fn 자세히와_목록에서는_썸네일을_요청하지_않는다() {
    let mut icons = IconCache::new();
    for mode in [ViewMode::Details, ViewMode::List] {
        let mut panel = photo_panel(&mut icons, mode);
        assert!(
            thumb_requests(&mut panel).is_empty(),
            "{mode:?} 가 썸네일을 요청했다"
        );
    }
    let mut panel = photo_panel(&mut icons, ViewMode::MediumIcons);
    assert_eq!(
        thumb_requests(&mut panel).len(),
        2,
        "중간 아이콘이 사진을 요청하지 않았다"
    );
}

#[test]
fn 폴더는_썸네일을_요청하지_않는다() {
    let mut icons = IconCache::new();
    let mut panel = photo_panel(&mut icons, ViewMode::LargeIcons);
    let requested = thumb_requests(&mut panel);
    assert!(
        !requested.iter().any(|path| path.ends_with("문서")),
        "폴더가 썸네일을 요청했다: {requested:?}"
    );
    assert!(requested.iter().any(|path| path.ends_with("사진1.jpg")));
}

#[test]
fn 텍스처가_이미_있어도_보이는_것으로_보고한다() {
    let mut icons = IconCache::new();
    let mut panel = photo_panel(&mut icons, ViewMode::MediumIcons);
    panel.thumbs.accept_for_test(
        std::path::PathBuf::from(r"C:\Docs\사진1.jpg"),
        Some(sample_thumb()),
    );
    let index = (0..panel.list.len())
        .find(|&index| {
            panel
                .list
                .row_view(index, &[crate::ui::list_details::ColumnKind::Name])
                .is_some_and(|row| row.cells[0] == "사진1.jpg")
        })
        .expect("사진1 줄");
    let mut visible = Vec::new();
    assert!(
        panel.thumbnail(index, &mut visible).is_some(),
        "올린 썸네일이 없다"
    );
    assert!(
        visible.iter().any(|(path, _)| path.ends_with("사진1.jpg")),
        "그림이 있다는 이유로 보고에서 빠졌다: {visible:?}"
    );
}

fn sized_rows(panel: &PanelState, wanted: &mut Vec<std::path::PathBuf>) -> Vec<(String, String)> {
    use crate::ui::list_details::ColumnKind;
    (0..panel.list.len())
        .filter_map(|index| {
            let row = panel.details_row(index, &[ColumnKind::Name, ColumnKind::Size], wanted)?;
            Some((row.cells[0].clone(), row.cells[1].clone()))
        })
        .collect()
}

fn docs_with_folder(icons: &mut IconCache) -> PanelState {
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Users"));
    panel.pending_dir = std::path::PathBuf::from(r"C:\Docs");
    panel.pending_nav = PendingNav::None;
    let mut 파일 = local_entry("a.txt", false);
    파일.size = 10;
    enumerated(
        &mut panel,
        EnumOutcome::Ok(vec![local_entry("사진", true), 파일]),
        icons,
    );
    panel
}

#[test]
fn 알려진_폴더_크기가_크기_칸에_선다() {
    let mut icons = IconCache::new();
    let mut panel = docs_with_folder(&mut icons);
    panel.know_folder_size_for_test(std::path::PathBuf::from(r"C:\Docs\사진"), 2048);
    let mut wanted = Vec::new();
    let rows = sized_rows(&panel, &mut wanted);
    assert!(
        rows.iter()
            .any(|(name, size)| name == "사진" && size == "2.00 KB"),
        "폴더 크기가 없다: {rows:?}"
    );
    assert!(
        wanted.is_empty(),
        "이미 아는 폴더를 다시 요청했다: {wanted:?}"
    );
}

#[test]
fn 크기를_모르는_보이는_폴더만_요청에_든다() {
    let mut icons = IconCache::new();
    let panel = docs_with_folder(&mut icons);
    let mut wanted = Vec::new();
    let rows = sized_rows(&panel, &mut wanted);
    assert!(
        rows.iter().any(|(name, _)| name == ".."),
        "상위 이동 줄이 없다: {rows:?}"
    );
    assert_eq!(wanted, vec![std::path::PathBuf::from(r"C:\Docs\사진")]);
}

fn search_hit(name: &str, sub: Option<&str>) -> crate::fs::enumerate::FileEntry {
    let mut row = batch(&[name]).remove(0);
    row.location = sub.map(|sub| std::sync::Arc::from(std::path::Path::new(sub)));
    row
}

fn searching_panel(
    icons: &mut IconCache,
    hits: Vec<crate::fs::enumerate::FileEntry>,
) -> (PanelState, Repaint) {
    let repaint = Repaint::noop();
    let mut panel = docs_panel(icons);
    panel.list.set_filter("a");
    panel.start_search(&repaint);
    assert!(panel.list.is_searching(), "검색이 시작되지 않았다");
    panel.list.append_entries(hits, icons);
    (panel, repaint)
}

#[test]
fn 검색_결과는_폴더_목록으로_캐시에_담기지_않는다() {
    let mut icons = IconCache::new();
    let (mut panel, repaint) = searching_panel(&mut icons, vec![search_hit("a.txt", Some("sub"))]);
    assert!(
        panel.list.entries().is_none(),
        "검색 결과를 폴더 목록으로 내줬다"
    );
    let mut cache = crate::panel::dir_cache::DirCache::new();
    panel.pending_dir = std::path::PathBuf::from(r"C:\Docs");
    panel
        .load
        .start(std::path::PathBuf::from(r"C:\Docs"), &repaint);
    panel.try_cache_hit(&mut icons, &mut cache);
    assert!(cache.get(std::path::Path::new(r"C:\Docs")).is_none());
}

#[test]
fn 검색_중에는_변경_감시가_결과를_덮지_않는다() {
    let mut icons = IconCache::new();
    let (mut panel, repaint) = searching_panel(&mut icons, vec![search_hit("a.txt", Some("sub"))]);
    let (tx, rx) = std::sync::mpsc::channel();
    let watcher = crate::fs::watcher::DirWatcher::start(
        std::env::temp_dir(),
        std::sync::mpsc::channel().0,
        None,
    );
    panel.watch = Some(DirWatch { watcher, rx });
    tx.send(()).unwrap();
    panel.poll_watch(&repaint);
    assert!(
        !panel.load.is_loading(),
        "검색 중에 감시 통지로 폴더를 다시 읽었다"
    );
    assert!(panel.list.is_searching());
}

#[test]
fn 결과를_열면_그_폴더로_옮겨_그_항목을_고른다() {
    let mut icons = IconCache::new();
    let (mut panel, repaint) = searching_panel(&mut icons, vec![search_hit("a.txt", Some("sub"))]);
    panel.handle_list_action(FileListAction::Open(0), &repaint);
    assert_eq!(panel.pending_dir, std::path::PathBuf::from(r"C:\Docs\sub"));
    assert_eq!(panel.list.filter(), "", "필터가 남았다");
    panel.apply_enumerated(
        EnumOutcome::Ok(batch(&["a.txt", "b.txt"])),
        &mut icons,
        &mut crate::panel::dir_cache::DirCache::new(),
        &repaint,
    );
    assert_eq!(panel.dir(), std::path::Path::new(r"C:\Docs\sub"));
    assert_eq!(
        panel.list.selected_paths(),
        vec![std::path::PathBuf::from(r"C:\Docs\sub\a.txt")],
        "옮긴 폴더에서 그 항목이 골라지지 않았다"
    );
}

#[test]
fn 사라진_결과를_열어도_그_폴더로_옮길_뿐이다() {
    let mut icons = IconCache::new();
    let (mut panel, repaint) = searching_panel(&mut icons, vec![search_hit("a.txt", Some("sub"))]);
    panel.handle_list_action(FileListAction::Open(0), &repaint);
    panel.apply_enumerated(
        EnumOutcome::Ok(batch(&["b.txt"])),
        &mut icons,
        &mut crate::panel::dir_cache::DirCache::new(),
        &repaint,
    );
    assert_eq!(panel.dir(), std::path::Path::new(r"C:\Docs\sub"));
    assert!(panel.list.selected_paths().is_empty());
    assert!(
        panel.pending_select.is_none(),
        "고를 이름이 다음 탐색까지 남았다"
    );
}

#[test]
fn 필터를_고치면_검색을_접고_같은_폴더로_돌아온다() {
    let mut icons = IconCache::new();
    let (mut panel, repaint) = searching_panel(&mut icons, vec![search_hit("a.txt", Some("sub"))]);
    panel.list.toggle_select(0);
    panel.change_filter("ab", &repaint);
    assert!(!panel.search.is_running(), "검색이 멈추지 않았다");
    assert_eq!(panel.pending_dir, std::path::PathBuf::from(r"C:\Docs"));
    assert_eq!(panel.list.filter(), "ab");
    panel.change_filter("", &repaint);
    panel.apply_enumerated(
        EnumOutcome::Ok(batch(&["a.txt", "b.txt"])),
        &mut icons,
        &mut crate::panel::dir_cache::DirCache::new(),
        &repaint,
    );
    assert!(!panel.list.is_searching());
    assert!(
        panel.list.selected_paths().is_empty(),
        "검색 결과의 선택이 뿌리의 같은 이름 파일로 옮겨붙었다"
    );
}

#[test]
fn 연결되지_않은_원격_패널은_항목_수를_모른다고_보인다() {
    for phase in [
        TabPhase::New,
        TabPhase::Connecting,
        TabPhase::Error {
            message: "530".to_owned(),
            kind: crate::remote::types::FailureKind::Auth,
        },
    ] {
        let (panel, _) = remote_panel_in(phase.clone());
        assert_eq!(
            panel.status_summary(),
            crate::ui::remote_states::UNKNOWN_COUNT,
            "{phase:?}"
        );
    }
    let (panel, _) = remote_panel_in(TabPhase::Ok);
    assert_ne!(
        panel.status_summary(),
        crate::ui::remote_states::UNKNOWN_COUNT
    );
}

#[test]
fn 로컬_탭에서는_원격_대상_목록이_비어_있다() {
    let (panel, _) = panel_with_local_rows(r"C:\테스트", vec![local_entry("a.txt", false)]);
    assert!(panel.selected_remote().is_empty());
}

#[test]
fn 원격_탭에서는_셸_메뉴를_요청하지_않는다() {
    let repaint = crate::ui::repaint::Repaint::noop();
    let (mut panel, _) = remote_panel_in(TabPhase::Ok);
    assert!(
        panel
            .context_menu(None, crate::ui::geom::Point::new(0.0, 0.0), &repaint)
            .is_none()
    );
    assert!(
        panel
            .handle_list_action(FileListAction::Open(0), &repaint)
            .is_none()
    );
    assert!(!panel.load.is_loading());
}

#[test]
fn 원격_목록의_우클릭은_셸_메뉴를_띄우지_않는다() {
    let repaint = crate::ui::repaint::Repaint::noop();
    let mut local = PanelState::new(std::env::temp_dir());
    let pos = crate::ui::geom::Point::new(120.0, 80.0);
    assert!(
        local.context_menu(None, pos, &repaint).is_some(),
        "로컬 탭에서는 셸 메뉴를 청해야 한다"
    );
    let (mut remote, _) = remote_panel_in(TabPhase::Ok);
    assert!(remote.context_menu(None, pos, &repaint).is_none());
}

#[test]
fn 원격_탭에서는_필터_enter가_검색을_시작하지_않는다() {
    let repaint = crate::ui::repaint::Repaint::noop();
    let (mut panel, _) = remote_panel_in(TabPhase::Ok);
    panel.list.set_filter("a");
    panel.start_search(&repaint);
    assert!(!panel.list.is_searching());
    assert!(!panel.search.is_running());
}

#[test]
fn 원격_탭을_여는_사이_도착한_로컬_열거는_버린다() {
    let repaint = crate::ui::repaint::Repaint::noop();
    let mut icons = IconCache::new();
    let mut panel = PanelState::new(std::env::temp_dir());
    panel.start_load(std::env::temp_dir(), PendingNav::Push, &repaint);
    panel.open_remote_tab(SiteId(1), RemotePath::new("/var/www"));
    assert!(panel.is_remote());
    panel.apply_enumerated(
        crate::fs::enumerate::EnumOutcome::Ok(Vec::new()),
        &mut icons,
        &mut crate::panel::dir_cache::DirCache::new(),
        &repaint,
    );
    assert!(panel.is_remote(), "원격 탭이 로컬 탭으로 둔갑했다");
    assert_eq!(
        panel.tabs.active().source.remote_path().map(|p| p.as_str()),
        Some("/var/www")
    );
}

#[test]
fn 로딩_중이어도_워커_소식이_없는_프레임은_다시_그리기를_청하지_않는다() {
    let mut icons = IconCache::new();
    let mut cache = crate::panel::dir_cache::DirCache::new();
    let mut panel = PanelState::new(std::path::PathBuf::from(r"C:\Windows"));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    panel.poll(&Repaint::noop(), &mut icons, &mut cache);
    while panel.load.is_loading() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(10));
        panel.poll(&Repaint::noop(), &mut icons, &mut cache);
    }
    panel.list.set_filter("zzqq-이런-이름은-없다");
    panel.start_search(&Repaint::noop());
    assert!(panel.search.is_running(), "검색이 시작되지 않았다");

    let requests = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counter = std::sync::Arc::clone(&requests);
    let repaint = Repaint::new(move |delay| {
        if delay.is_none() {
            counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
    });
    for _ in 0..5 {
        panel.poll(&repaint, &mut icons, &mut cache);
    }
    let still_running = panel.search.is_running();
    panel.search.cancel();

    assert!(still_running, "검색이 너무 빨리 끝나 이 시험이 재지 못했다");
    assert_eq!(
        requests.load(std::sync::atomic::Ordering::SeqCst),
        0,
        "소식 없는 프레임마다 다시 그리기를 청했다"
    );
}
