use super::*;
use eframe::egui;

/// 실패 키 `count`개를 캐시에 담은 상태를 만든다 (다음 프레임의 재시도 대상이 된다)
pub(super) fn 실패_키를_담는다(
    textures: &mut IconTextures,
    ctx: &egui::Context,
    himl: HIMAGELIST,
    count: i32,
) {
    textures.begin_frame();
    for n in 0..count {
        textures.get(ctx, himl, 실패_인덱스(n));
    }
}

#[test]
pub(super) fn 한_번_실패한_아이콘도_다음_프레임에_다시_시도한다() {
    let ctx = egui::Context::default();
    // 음수 인덱스는 이미지 리스트에 닿기 전에 걸러지므로 핸들이 유효하지 않아도 안전하다
    let himl = HIMAGELIST(1);
    let mut textures = IconTextures::new();

    textures.begin_frame();
    assert!(textures.get(&ctx, himl, 실패_인덱스(0)).is_none());
    assert_eq!(
        textures.retried_this_frame, 0,
        "첫 프레임은 처음 보는 키라 재시도가 아니다"
    );

    textures.begin_frame();
    assert!(textures.get(&ctx, himl, 실패_인덱스(0)).is_none());
    assert_eq!(
        textures.retried_this_frame, 1,
        "실패로 아는 키는 다음 프레임에 다시 시도된다 (종전에는 영영 시도하지 않았다)"
    );
}

#[test]
pub(super) fn 성공한_아이콘은_다시_변환하지_않는다() {
    let ctx = egui::Context::default();
    let icons = crate::fs::icons::IconCache::new();
    let (himl, index) = (icons.himl(), icons.dir_icon());

    let mut probe = IconTextures::inline();
    probe.begin_frame();
    if probe.get(&ctx, himl, index).is_none() {
        // 셸에서 이미지 리스트를 얻지 못하는 환경 — 이 시험은 성립하지 않는다.
        // 조용히 지나가면 "검증했다"와 구분되지 않으므로 건너뛴 사실을 남긴다
        eprintln!("[skip] 성공한_아이콘은_다시_변환하지_않는다 — 이미지 리스트 미가용");
        return;
    }

    let mut textures = IconTextures::inline();
    textures.begin_frame();
    assert!(textures.get(&ctx, himl, index).is_some());
    assert_eq!(textures.created_this_frame, 1);

    textures.begin_frame();
    assert!(textures.get(&ctx, himl, index).is_some());
    assert_eq!(
        textures.created_this_frame, 0,
        "캐시 히트는 변환하지 않는다"
    );
}

#[test]
pub(super) fn 재시도는_프레임당_두_번까지만_한다() {
    let ctx = egui::Context::default();
    let himl = HIMAGELIST(1);
    let mut textures = IconTextures::new();

    실패_키를_담는다(&mut textures, &ctx, himl, 8);

    textures.begin_frame();
    for n in 0..8 {
        textures.get(&ctx, himl, 실패_인덱스(n));
    }
    assert_eq!(
        textures.retried_this_frame, MAX_FAILED_RETRIES_PER_FRAME,
        "재시도가 프레임 예산을 넘지 않는다"
    );
}

#[test]
pub(super) fn 재시도가_처음_보는_아이콘을_굶기지_않는다() {
    let ctx = egui::Context::default();
    let icons = crate::fs::icons::IconCache::new();
    let (himl, index) = (icons.himl(), icons.dir_icon());

    let mut probe = IconTextures::inline();
    probe.begin_frame();
    if probe.get(&ctx, himl, index).is_none() {
        // 셸 미가용 환경 — 성공 변환을 전제로 하는 시험이라 성립하지 않는다
        eprintln!("[skip] 재시도가_처음_보는_아이콘을_굶기지_않는다 — 이미지 리스트 미가용");
        return;
    }

    let mut textures = IconTextures::inline();
    실패_키를_담는다(&mut textures, &ctx, himl, 8);

    textures.begin_frame();
    for n in 0..8 {
        textures.get(&ctx, himl, 실패_인덱스(n)); // 실패 재시도가 **먼저** 온다
    }
    assert!(
        textures.get(&ctx, himl, index).is_some(),
        "재시도는 별도 예산을 쓰므로 처음 보는 아이콘이 같은 프레임에 올라간다"
    );
}

#[test]
pub(super) fn 늘_실패하는_아이콘은_세_번_뒤_재시도를_멈춘다() {
    let ctx = egui::Context::default();
    let himl = HIMAGELIST(1);
    let mut textures = IconTextures::new();
    let index = 실패_인덱스(0);

    textures.begin_frame();
    textures.get(&ctx, himl, index); // 첫 시도 — 재시도가 아니다

    let mut 재시도 = Vec::new();
    for _ in 0..5 {
        textures.begin_frame();
        textures.get(&ctx, himl, index);
        재시도.push(textures.retried_this_frame);
    }
    assert_eq!(
        재시도,
        vec![1, 1, 1, 0, 0],
        "키당 세 번까지만 다시 시도하고 그 뒤로는 예산도 GDI 호출도 쓰지 않는다"
    );
}

#[test]
pub(super) fn 처음_보는_아이콘은_워커가_변환하고_그_프레임에는_기다리지_않는다() {
    // 새 아이콘 변환 한 번이 UI 스레드에서 20~115ms 걸렸다(2026-09-28 실측) —
    // 그 자리에서 기다리지 않고 맡긴 뒤, 결과가 오면 다음 프레임에 올린다
    let ctx = egui::Context::default();
    let icons = crate::fs::icons::IconCache::new();
    let (himl, index) = (icons.himl(), icons.dir_icon());
    let mut textures = IconTextures::new();

    textures.begin_frame();
    assert!(
        textures.get(&ctx, himl, index).is_none(),
        "첫 요청에서 곧바로 변환했다 — UI 스레드가 기다린다"
    );
    assert!(textures.has_pending(), "맡긴 변환이 대기로 잡히지 않았다");

    let deadline = Instant::now() + Duration::from_secs(5);
    let mut ready = false;
    while !ready && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
        textures.begin_frame();
        ready = textures.get(&ctx, himl, index).is_some();
    }
    if !ready {
        // 셸에서 이미지 리스트를 얻지 못하는 환경이면 변환 자체가 실패한다
        let mut probe = IconTextures::inline();
        probe.begin_frame();
        if probe.get(&ctx, himl, index).is_none() {
            eprintln!("[skip] 처음_보는_아이콘은_워커가_변환하고… — 이미지 리스트 미가용");
            return;
        }
    }
    assert!(ready, "5초 안에 워커 변환 결과가 올라오지 않았다");
    assert!(!textures.has_pending(), "올린 뒤에도 대기가 남았다");
}

#[test]
pub(super) fn 변환_중인_아이콘은_다시_맡기지_않는다() {
    let ctx = egui::Context::default();
    let icons = crate::fs::icons::IconCache::new();
    let (himl, index) = (icons.himl(), icons.dir_icon());
    let mut textures = IconTextures::new();

    textures.begin_frame();
    textures.get(&ctx, himl, index);
    textures.get(&ctx, himl, index);

    assert_eq!(textures.requests_sent(), 1, "같은 아이콘을 두 번 맡겼다");
}

/// 이번 프레임에 이미 시도가 있었고 시간 예산을 다 쓴 상태로 만든다
pub(super) fn 예산을_다_쓴다(textures: &mut IconTextures) {
    textures.attempted_this_frame = 1;
    textures.spent_this_frame = MAX_NEW_TEXTURE_TIME;
}

#[test]
pub(super) fn 시간_예산을_넘긴_프레임에는_처음_보는_아이콘을_변환하지_않는다() {
    let ctx = egui::Context::default();
    let himl = HIMAGELIST(1);
    let mut textures = IconTextures::new();
    textures.begin_frame();
    예산을_다_쓴다(&mut textures);

    textures.get(&ctx, himl, 실패_인덱스(0));

    assert!(
        !textures.by_key.contains_key(&(himl.0, 실패_인덱스(0))),
        "예산을 넘겼는데 변환을 시도했다 — 한 프레임에 변환이 몰린다"
    );
}

#[test]
pub(super) fn 시도가_없던_프레임의_첫_변환은_예산과_무관하게_한다() {
    // 변환 한 번이 예산보다 오래 걸려도 매 프레임 하나씩은 나아가야 한다
    let ctx = egui::Context::default();
    let himl = HIMAGELIST(1);
    let mut textures = IconTextures::new();
    textures.begin_frame();
    textures.spent_this_frame = MAX_NEW_TEXTURE_TIME;

    textures.get(&ctx, himl, 실패_인덱스(0));

    assert!(
        textures.by_key.contains_key(&(himl.0, 실패_인덱스(0))),
        "그 프레임의 첫 시도까지 막았다 — 아이콘이 영영 채워지지 않는다"
    );
}

#[test]
pub(super) fn 예산에_밀린_아이콘은_다음_프레임에_변환된다() {
    let ctx = egui::Context::default();
    let himl = HIMAGELIST(1);
    let mut textures = IconTextures::new();
    textures.begin_frame();
    예산을_다_쓴다(&mut textures);
    textures.get(&ctx, himl, 실패_인덱스(0));
    assert!(!textures.by_key.contains_key(&(himl.0, 실패_인덱스(0))));

    textures.begin_frame();
    textures.get(&ctx, himl, 실패_인덱스(0));

    assert!(
        textures.by_key.contains_key(&(himl.0, 실패_인덱스(0))),
        "프레임이 바뀌어도 예산이 풀리지 않았다"
    );
}

#[test]
pub(super) fn 상한을_넘긴_썸네일도_다음_프레임에_올라간다() {
    // 프레임 상한(4)에 걸린 경로가 영영 안 올라가면 폴더 진입 직후 일부가
    // 형식 아이콘인 채로 남는다 — 이 회귀를 막는다
    let ctx = egui::Context::default();
    let cache = filled_cache(10);
    let mut textures = ThumbnailTextures::new();

    textures.sync(&ctx, &cache);
    assert_eq!(
        textures.len(),
        MAX_NEW_THUMBS_PER_FRAME,
        "첫 프레임에 상한만큼만 올라가야 한다"
    );
    textures.sync(&ctx, &cache);
    assert_eq!(
        textures.len(),
        MAX_NEW_THUMBS_PER_FRAME * 2,
        "다음 프레임에 이어 올라가지 않았다"
    );
    // 몇 프레임 더 돌면 전부 올라간다
    for _ in 0..3 {
        textures.sync(&ctx, &cache);
    }
    assert_eq!(textures.len(), 10, "끝내 전부 올라가지 않았다");
}

#[test]
pub(super) fn 픽셀이_축출되면_텍스처도_버린다() {
    // 픽셀은 LRU로 줄어드는데 텍스처만 남으면 같은 폴더에서 스크롤만 해도
    // GPU 메모리가 무제한 는다 (NFR-9가 텍스처 쪽에서 깨진다)
    let ctx = egui::Context::default();
    let mut cache = filled_cache(4);
    let mut textures = ThumbnailTextures::new();
    textures.sync(&ctx, &cache);
    assert_eq!(textures.len(), 4);

    cache.clear(); // 폴더 이동 — 픽셀이 통째로 사라진다
    textures.sync(&ctx, &cache);
    assert!(textures.is_empty(), "픽셀이 사라졌는데 텍스처가 남았다");
}

#[test]
pub(super) fn 같은_썸네일을_두_번_올리지_않는다() {
    let ctx = egui::Context::default();
    let cache = filled_cache(2);
    let mut textures = ThumbnailTextures::new();
    textures.sync(&ctx, &cache);
    textures.sync(&ctx, &cache);
    textures.sync(&ctx, &cache);
    assert_eq!(textures.len(), 2, "중복으로 올라갔다");
}

#[test]
pub(super) fn 같은_경로의_그림이_바뀌면_텍스처도_다시_올린다() {
    // 같은 이름의 파일이 새 내용으로 바뀌어 픽셀이 갈렸다 — 경로만 보면 옛 텍스처가 남는다
    let ctx = egui::Context::default();
    let path = PathBuf::from("사진.png");
    let stamp = |modified| crate::fs::enumerate::FileStamp { size: 1, modified };
    let mut cache = ThumbnailCache::new();
    cache.accept_for_test_stamped(path.clone(), stamp(1), Some(image()));
    let mut textures = ThumbnailTextures::new();
    textures.sync(&ctx, &cache);
    assert_eq!(textures.get(&path).map(|tex| tex.size()), Some([2, 2]));

    cache.accept_for_test_stamped(
        path.clone(),
        stamp(2),
        Some(ThumbnailImage {
            width: 3,
            height: 1,
            rgba: vec![255; 3 * 4],
        }),
    );
    textures.sync(&ctx, &cache);
    assert_eq!(
        textures.get(&path).map(|tex| tex.size()),
        Some([3, 1]),
        "옛 그림의 텍스처가 그대로다"
    );
}
