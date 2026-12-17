---
name: verify-moa
description: MOA(GPUI·gpui-component 기반 Windows 파일 탐색기 데스크톱 앱)를 레포에서 빌드해 보관 폴더(`%LOCALAPPDATA%\karina-plugin\verify\moa\`)의 격리 사본으로 띄우고, orca computer CLI 로 화면 좌표를 눌러 사용자처럼 조작하고, 화면 캡처·파일시스템·settings.json 으로 증거를 남긴다. 코드 변경을 실제 앱에서 증명할 때(pjc:implement 의 화면 확인, pr-verifier 의 merge 전 검증) 쓴다.
---

# verify-moa

MOA 를 실제로 띄워 사용자 경로로 조작하고 증거를 남기는 절차다. 헬퍼는 모두 `helpers/` 에 있고 `pwsh -NoProfile -File <헬퍼> ...` 로 부른다. 아래에서 `$H` 는 이 스킬 폴더의 `helpers` 절대 경로, `$R` 는 `launch.ps1` 이 마지막 줄 `RUN_DIR=` 로 알려 준 실행 폴더다.

## 이 앱의 성질 — 조작 전에 알아야 할 것

- **표면**: Windows 데스크톱 GUI 하나다(콘솔 창 없음). CLI·HTTP 표면은 없다.
- **접근성 트리로는 조작할 수 없다** — GPUI 창의 UIA 트리는 후손 16개 중 이름 있는 것이 `검색` 입력란 하나뿐이다(2026-12-16 실측). **모든 조작은 창 기준 좌표 클릭·키 입력**이고, 좌표는 매번 직전 캡처에서 읽는다.
- **캡처는 PrintWindow 로 한다** — GPUI(Direct3D 11) 창은 `PrintWindow(PW_RENDERFULLCONTENT)` 로 화면과 같게 잡힌다(화면 복사와 97.8% 일치, 다른 차이는 화면 복사에 섞인 창 밖 배경 — 2026-12-16 실측). `shot.ps1` 이 그것을 쓰므로 창을 앞으로 올리지 않아도 되고 다른 창에 가려도 찍힌다. 앱 안에 그리는 메뉴·대화·토스트는 찍히고, 앱 창 밖의 별도 창(`Windows 기본 메뉴` 의 Windows 표준 메뉴)은 찍히지 않는다.
- **한 로그온 세션에 MOA 는 하나만 뜬다** — `Local\MOA-single-instance` 뮤텍스. 다른 MOA(설치본 `%LOCALAPPDATA%\Programs\MOA\moa.exe` 포함, 트레이에 숨어 있어도)가 떠 있으면 새로 띄운 것은 그 창을 깨우고 스스로 끝난다. **두 인스턴스를 나란히 띄울 수 없다.** `launch.ps1` 은 다른 MOA 가 보이면 띄우지 않고 실패한다 — 사용자에게 그 MOA 를 종료해 달라고 하고, 남의 프로세스를 내리지 않는다.
- **데이터 격리** — 설정·세션은 실행 파일 옆 `settings.json`, SSH 지문은 `known_hosts.json` 이다. `launch.ps1` 이 빌드 산출물을 실행 폴더 `app\` 로 복사해 띄우므로 매 실행이 빈 설정에서 시작하고 개발 빌드·설치본 설정을 건드리지 않는다. 사본 폴더에 언인스톨러가 없어 자동 업데이트 확인도 돌지 않는다.
- **화면 언어**는 빈 설정에서 `시스템 기본`이라 Windows UI 언어를 따른다(한국어 PC 면 한국어). 이 문서와 `features/` 의 라벨은 한국어 기준이고 영어 라벨을 괄호에 함께 적는다.

## Launch

```powershell
pwsh -NoProfile -File "$H\launch.ps1" -RepoRoot <레포 루트> [-Release] [-RunId <이름>]
```

- 실행 폴더는 karina 보관 루트 `%LOCALAPPDATA%\karina-plugin\verify\moa\<RunId>\` 다 — `%TEMP%` 아래는 OS 임시 파일 정리가 기한 전에 지운다. 지난 실행 폴더는 launch 가 지우지 않고 karina 세션 시작 정리가 14일 기한으로 지운다. 같은 `-RunId` 의 폴더가 이미 있으면 띄우지 않고 실패한다 — 다른 실행 증거가 한 폴더에 섞이지 않게 `-RunId` 는 생략(시각)하거나 실행마다 새로 정한다.

- `-RepoRoot` 로 받은 레포에서 `cargo build`(`-Release` 면 `--release`)를 돌리고 `target\<profile>\moa.exe` 를 `%LOCALAPPDATA%\karina-plugin\verify\moa\<RunId>\app\moa.exe` 로 복사해 띄운다. 다른 worktree 에서도 그 worktree 경로를 `-RepoRoot` 로 주면 같게 돈다(동시에는 못 띄운다 — 하나를 `stop.ps1` 로 내린 뒤 띄운다). 빌드 전에 HEAD 와 작업 트리 상태(상태 줄 + 바뀐 파일 해시)를 `run.json` 에 적어 Doctor 가 대조한다.
- **다른 MOA 판정은 앱 자신의 뮤텍스로 한다** — 빌드 전과 띄우기 직전에 `Local\MOA-single-instance` 가 잡혀 있는지 본다. 다른 이름으로 복사해 띄운 MOA 는 프로세스 이름 검사에 안 보이기 때문이다.
- **준비 판정**: 그 PID 의 제목 있는 주 창(`모아`/`MOA`)이 30초 안에 나타나야 한다. 나타나면 `PID=… WINDOW=… SIZE=…` 와 `RUN_DIR=…` 를 찍는다. 창 캡처 크기는 PC 화면마다 다르다(배율 100% 에서 1116x708 · 1672x1061 둘 다 2026-12-17 실측) — 좌표는 늘 직전 캡처에서 읽는다. 빈 설정이라 첫 워크스페이스 `워크스페이스 1` 이 사용자 홈 폴더를 연 상태다.
- 실패 메시지가 「다른 MOA 가 …」이면 사용자에게 종료를 부탁하고 멈춘다. **launch 가 실패한 뒤에는 `orca computer` 명령을 하나도 보내지 않는다** — 그때 떠 있는 것은 남의 MOA 다.
- **종료**는 Cleanup 의 `stop.ps1` 이다.

## Doctor

```powershell
pwsh -NoProfile -File "$H\doctor.ps1" -RunDir $R
```

읽기 전용이다. orca CLI 와 `orca computer capabilities` 의 `ok` · PID 생존과 경로가 실행 사본인지 · 다른 MOA 부재 · 사본 해시가 launch 때와 같은지 · 기대한 빌드인지 셋(`build-matches-head` 떠 있는 빌드의 HEAD = 지금 HEAD · `tree-unchanged-since-launch` launch 뒤 작업 트리 불변 · `exe-not-rebuilt-since-launch` 레포 빌드 산출물이 launch 때 복사한 것과 같음 — 다른 세션이 같은 `target\` 을 다시 빌드했는지; `-Exe` 로 띄웠으면 앞의 둘은 해당 없음) · 주 창 보임 · Orca 가 창 상태를 읽는지 · 창 id 가 launch 때와 같은지를 줄마다 `OK`/`FAIL` 로 찍는다. `DOCTOR: OK` 가 아니면 조작하지 않고 그 출력을 보고한다 — 빌드 셋 가운데 하나가 FAIL 이면 `stop.ps1` 뒤 다시 launch 한다. orca CLI 가 없는 PC 에서는 이 스킬을 쓸 수 없다 — `launch.ps1` 도 빌드 전에 멈춘다. 조작이 이상하게 먹힐 때 가장 먼저 돌린다.

## Drive

조작은 `orca computer` 명령이다. 명령 형식의 정본은 `orca computer <명령> --help` 출력이다. CLI 는 PATH 의 `orca`, 없으면 설치본 `%LOCALAPPDATA%\Programs\orca\resources\bin\orca.exe` 다(`helpers\common.ps1` 의 `Get-OrcaCli`). 이 앱에서 쓰는 형태:

```powershell
$run = Get-Content "$R\run.json" -Raw | ConvertFrom-Json
$a   = @('--app', "pid:$($run.pid)", '--window-id', "$($run.windowId)", '--restore-window', '--no-screenshot', '--json')
orca computer click --x <창 x> --y <창 y> @a
orca computer click --x <창 x> --y <창 y> --mouse-button right @a
orca computer hotkey --key CmdOrCtrl+A @a
orca computer type-text --text "<문자열>" @a
orca computer press-key --key Return @a
```

- **모든 입력에 `--restore-window` 를 붙인다** — GPUI 창은 배경 입력을 받지 않아 빼면 `background_unavailable` 로 거부된다(2026-12-16 실측). 이 옵션은 창을 앞으로 올리고 사용자 화면·포인터를 쓰므로, 조작하는 동안 사용자가 같은 화면에서 다른 일을 하지 않게 알린다.

- **좌표는 창 기준 물리 픽셀**이다. `shot.ps1` 의 캡처가 창 왼쪽 위를 (0,0) 으로 같은 크기로 잡으므로, 캡처 그림의 픽셀 좌표를 그대로 넘긴다. 이 대응은 디스플레이 배율 100% 에서만 실측했다(2026-10-19). **`launch.ps1` 은 창을 주 모니터(100%) 왼쪽 위 (100,100) 으로 옮겨 띄운다** — 배율 150% 모니터에 있는 창은 orca 가 창 크기를 논리 값(1116x708, 실제 1674x1062)으로 주고 `--restore-window` 입력이 `window_not_focused` 로 거듭 거부됐다(2026-12-16 실측). `shot.ps1` 은 `GetWindowRect` 물리 크기로 찍고 JSON 에 `scale` 을 함께 낸다 — `scale` 이 1 이 아니면 창이 다른 배율 모니터로 옮겨진 것이니 조작 전에 주 모니터로 되돌린다.
- 좌표값을 기억해 쓰지 않는다. **매 조작 전 캡처에서 아래 기준으로 자리를 찾는다**:
  - 타이틀바(맨 위 줄): 왼쪽 앱 아이콘 옆 사이드바 토글, 가운데 활성 워크스페이스 이름, 오른쪽 톱니(설정 메뉴)·최소화·최대화·닫기
  - 사이드바(왼쪽 세로 띠): `워크스페이스` 제목 줄 오른쪽 `+`, 그 아래 워크스페이스 항목(이름 줄 오른쪽 끝 접기 아이콘 · 그 아래 탭마다 들여 쓴 경로 줄), 그 아래 `연결` 제목 줄의 새로 고침·`+`
  - 패널(오른쪽): 탭 줄(탭 · `+` · 맨 오른쪽 끝 패널 메뉴 버튼) → 주소 줄(뒤로·앞으로·위로 화살표, 경로 입력란, 오른쪽 `검색` 입력란) → 상태 줄(왼쪽 폴더 트리·보기 버튼, 오른쪽 `폴더 N개 · 파일 N개`) → 목록 머리글(`이름`·`크기`·`종류`·`수정한 날짜`) → 목록
  - 맨 아래: `전송` 줄(캐럿으로 전송 도크를 열고 접는다)
- `click`·`type-text`·`press-key` 응답의 `verification` 은 늘 `state: unverified`·`reason: synthetic_input` 이다. **입력이 먹혔는지는 다음 캡처와 부수 효과로만 판정한다.**
- `--restore-window` 입력이 `window_not_focused`(Windows 가 창을 앞으로 올리기를 거절, 입력은 보내지 않음)로 실패할 수 있다 — 2026-12-16 실측에서 첫 시도가 이렇게 실패하고 같은 명령 재시도는 통과했다. `shot.ps1 -Steps` 는 이때 창을 올리고 한 번 더 보낸다(`common.ps1` 의 `Invoke-MoaInput`). 직접 부른 명령의 재시도도 실패하면 `. "$H\common.ps1"; Show-MainWindow -WindowId $run.windowId`(Alt 한 번 누름 → `ShowWindow` 복원 → `SetForegroundWindow`)로 창을 올린 뒤 다시 보낸다 — 이렇게 올린 뒤 orca 입력이 통과했다(2026-12-16 실측). `launch.ps1` 도 띄운 직후 이것을 한 번 부른다. 그래도 안 되면 사용자에게 MOA 창을 한 번 눌러 앞으로 올려 달라고 한다.
- **Ctrl+휠**은 `orca computer scroll` 이 수정 키를 받지 않아 `pwsh -NoProfile -File "$H\ctrl-wheel.ps1" -RunDir $R -X <창 x> -Y <창 y> -Delta 120|-120 [-Count <노치 수>]` 로 보낸다(user32 `keybd_event` Ctrl + `mouse_event` 휠, 노치 사이 200ms — 2026-12-16 T4 실측으로 목록 보기 전환 확인). 실제 포인터를 그 자리로 옮긴다.
- 우클릭은 `--mouse-button right`, 더블클릭은 `--click-count 2`, Ctrl 누른 채 클릭은 `--modifiers CmdOrCtrl` 이다. `press-key` 는 F2 같은 기능 키를 받지 않는다 — 그 동작은 우클릭 메뉴로 연다(`features/local-ops.md` Gotchas).
- 입력란 글자 입력은 `type-text` 를 쓴다. `paste-text` 는 사용자 클립보드를 거치므로 쓰지 않는다.
- 팝업 메뉴는 `Escape` 로 닫는다.
- **앱을 `launch.ps1` 없이 다시 띄웠으면**(예: 실행 사본 옆 설정을 준비한 뒤 같은 `app\moa.exe` 를 `Start-Process -PassThru` 로 재기동) `Find-MainWindow -ProcessId <새 PID>` 결과의 `.id` 를 `run.json` 의 `windowId` 에, 새 PID 를 `pid` 에 써야 `shot.ps1`·`doctor.ps1`·`stop.ps1` 이 그 창을 찾는다 — 결과 객체를 통째로 넣으면 변환에 실패한다.
- 기능별 조작법은 `features/README.md` 색인에서 고른다.

## Evidence

```powershell
pwsh -NoProfile -File "$H\shot.ps1" -RunDir $R -Name <증거 이름> [-Steps '<JSON 배열>'] [-WaitMs 700] [-Crop 'x,y,w,h'] [-Baseline <png>]
pwsh -NoProfile -File "$H\shot.ps1" -Help
```

- **스크린샷 한 장 = `shot.ps1` 호출 한 번이다** — `-Steps` 의 조작 묶음(`{"do":"click","x":..,"y":..[,"button":"right"][,"count":2][,"modifiers":"CmdOrCtrl"]}` · `{"do":"drag","fromX":..,"fromY":..,"toX":..,"toY":..}` · `{"do":"hotkey","key":..}` · `{"do":"type","text":..}` · `{"do":"key","key":..}` · `{"do":"wait","ms":..}`)을 차례로 보내고 `-WaitMs` 뒤 찍고, `-Baseline` 이 있으면 픽셀 비교까지 해 stdout 에 JSON 한 줄(`ok`·`name`·`png`·`width`·`height`·`scale`·`title`·`steps[]`·`compare`)을 낸다. 조작이 하나라도 실패하면 남은 단계를 건너뛰고 그 상태를 찍은 뒤 exit 1 이다. 직접 `orca computer` 로 조작한 뒤 `-Steps` 없이 찍어도 된다.
- **기준선·비교용 촬영에서 판정 대상이 아닌 목록 영역은 `image-diff.ps1 -Mask` 로 가린다** — 첫 워크스페이스가 사용자 홈 폴더를 연 채라 목록의 실제 폴더 크기가 촬영마다 바뀌고, 포인터 자리의 호버 행·툴팁(`파일 폴더`)도 남는다. 상태 줄 글자를 눌러 포인터를 옮겨도 목록 호버는 걷히지 않았다(2026-12-17 실측 — 트리 기준선이 툴팁으로 123px, HEAD 대조가 목록 영역 64223px 흔들림). `orca computer` 에는 포인터만 옮기는 명령이 없다. 트리를 대조할 때는 촬영 직전에 상태 줄 오른쪽 `폴더 N개 · 파일 N개` 글자를 한 번 `click` 해 트리 줄에 남은 호버 하이라이트를 걷는다(2026-12-17 실측 — 이 단계가 없으면 마지막으로 누른 트리 줄이 11376px 갈리고, 넣으면 트리 열 diff 0).
- 폴더 트리를 크게 내리는 조작은 `orca computer scroll --x <트리 안 x> --y <트리 안 y> --direction down --pages <N> @a` 다(2026-12-17 트리가 스크롤되지 않던 결함을 고친 뒤의 조작이다).
- 촬영은 앱 창 단위다(제목 표시줄 포함). `-Crop` 은 통과 조건이 영역을 정했을 때만 쓴다. 전체 화면은 찍지 않는다.
- 증거는 **레포 밖** `%LOCALAPPDATA%\karina-plugin\verify\moa\<RunId>\evidence\` 에 둔다. `shot.ps1` 은 `<이름>.png` 와 같은 내용의 `<이름>.json`(창 위치·크기·제목·단계 결과·비교)을 남긴다. 같은 이름의 증거가 이미 있으면 덮어쓰지 않고 실패한다.
- `shot.ps1` 은 창을 건드리지 않고 PrintWindow 로 찍으므로 열린 메뉴·대화가 그대로 남는다. PrintWindow 가 실패하면 찍지 않고 실패한다.
- 증거 기준:
  - 조작 전 캡처와 조작 후 캡처를 함께 남긴다. 이름은 `<순번>-<기능 ID>-<단계>` 로 짓는다(예: `12-create-menu-after`).
  - 부수 효과는 앱 밖에서 다시 읽는다 — 파일 작업은 `Get-ChildItem $run.workDir` 결과를 `evidence\<이름>.fs.txt` 로, 세션·설정 변경은 실행 사본 옆 `settings.json` 을 읽는다(`stop.ps1` 이 `evidence\settings.final.json` 으로 복사해 둔다).
  - 내부 상태를 바꾸는 우회로(설정 파일 직접 편집 후 재시작 등)는 조작으로 치지 않는다. 사용자 경로로 조작한다.
  - 사용자 홈 등 실제 사용자 폴더 목록이 증거 그림에 찍히지 않게, 파일 기능은 먼저 `run.workDir` 로 이동한 뒤 조작한다.

## Cleanup

```powershell
pwsh -NoProfile -File "$H\stop.ps1" -RunDir $R
```

- `run.json` 의 PID 가 실행 사본 경로일 때만 내린다(창 닫기 → 5초 뒤 남아 있으면 강제 종료). 경로가 다르면 PID 가 재사용된 남의 프로세스라 건드리지 않는다. 이름으로는 내리지 않는다.
- 앱이 띄운 자식 프로세스(파일 열기로 뜬 프로그램 등)는 부모 PID 가 이번 MOA 이고 launch 뒤에 생긴 것만, 앱을 내린 뒤에도 살아 있으면 내린다(`STOPPED CHILD PID …`).
- `settings.json` 을 `evidence\settings.final.json` 으로 복사한 뒤 `app\`·`work\` 를 지운다. **`evidence\` 와 `run.json` 은 남긴다** — karina 세션 시작 정리가 14일이 지나면 지운다.
- launch 가 준비 판정에서 실패해도 `run.json` 은 이미 있으므로 같은 명령으로 내린다.

## 성능 측정

```powershell
pwsh -NoProfile -File "$H\perf.ps1" -RepoRoot <레포 루트> -Release [-RunId <이름>] [-Case dirsize,frame,memory,resize] [-SizeTarget <폴더>]
```

- `MOA_PERF_LOG=1` 로 띄워 실행 파일 옆 `perf.log`(줄 형식 `경과초 종류 값ms 덧붙임` — 종류 `render`·`frame_gap`·`dirsize_done`)를 읽고, 마지막 줄에 `PERF run=… key=value …` 한 줄을 찍은 뒤 앱을 내린다. `perf.log` 는 `evidence\` 에 복사된다.
- 지표: `dirsize_first_ms`·`dirsize_revisit_ms`(`-SizeTarget` 폴더를 연 시각부터 보이는 폴더 행 크기가 다 찰 때까지 · 재방문은 다른 폴더에 갔다 돌아온 뒤) · `scroll_render_med`(1만 항목 폴더 스크롤 중 렌더 소요 중앙값) · `private_mb`·`ws_mb` · `resize_gap_med`·`resize_gap_max`(창 오른쪽 아래 테두리를 실제로 끄는 동안 프레임 간격).
- 고정물은 `%LOCALAPPDATA%\karina-plugin\verify\moa\perf-fixture\`(`tree\` 하위 폴더 40개·파일 6만 · `flat\` 1만 항목)에 한 번 만들고 재사용한다. 고정물 `tree\` 는 디스크 캐시에 다 올라가 폴더 크기 증상을 재현하지 못한다(47ms · 2026-12-16) — 폴더 크기는 `-SizeTarget "C:\Program Files"` 로 잰다(디버그 빌드 첫 방문 5.3초 · 재방문 1.0초).
- `-Exe <moa.exe>` 를 주면 빌드하지 않고 그 실행 파일로 띄운다(`launch.ps1` 도 같은 인자를 받는다) — BASE 판은 그 판의 릴리즈 exe 를 따로 보관해 두고 이것으로 교대 측정한다. `-Case` 는 쉼표로 잇는다(`-Case dirsize,memory`).
- **창 크기 조정 틈**: `pwsh -NoProfile -File "$H\resize-gap.ps1" -RunDir $R -StepPx -12 -StepMs 10 [-WorstName <이름>] [-SnapName <이름>] [-Corner <px>]` — MOA 바로 아래 Z 순서에 마젠타 창을 깔고(포커스에 기대지 않는다) 오른쪽 아래 바깥 손잡이를 실제로 끌어 키우며, 보이는 창 영역(둥근 모서리 `-Corner` 기본 10px 제외 — 8px 이면 오른쪽 위 모서리 곡선 바깥 `(너비-1, 8)` 1px 이 잡힌다, 2026-12-16 실측)의 마젠타 픽셀을 프레임마다 센다. 출력 `RESIZE_GAP frames=… magenta_frames=… max_magenta_px=… width_min/max=… first_px=<프레임마다 첫 마젠타 x,y/너비x높이>` — 폭이 바뀌지 않았으면 끌기가 안 된 것이라 측정 무효다. 줄였다 되돌리는 끌기는 틈이 나지 않아 키우는 방향(`-StepPx` 음수)으로 잰다(2026-12-16 실측).
- 테두리 끌기는 실제 마우스를 쓰므로 도는 동안 사용자 화면·포인터를 쓴다. BASE/HEAD 는 `-RepoRoot` 를 바꿔 교대로 부른다.

## 변경 검증

코드 변경 하나를 증명할 때 이 순서로 한다.

1. **입력이 있으면 그 시나리오를 그대로 돈다** — 계획의 `**화면**` 줄이나 PR 본문의 `화면 시나리오:` 줄이 오면 Launch → Doctor → 그 시나리오의 조작을 Drive 로 하고, 시나리오가 이름 댄 스크린샷을 그 이름으로 `shot.ps1 -Name` 에 남기고, 판정 전에 그 스크린샷을 Read 로 한 번 열어 시나리오의 통과 조건과 대조해 판정한다 → Cleanup. 시나리오는 지금 작업 트리(HEAD) 한 쪽에서만 돈다.
2. **입력이 없으면 지도로 고른다** — 바뀐 파일(`git diff --name-only <BASE>...HEAD`)이 닿는 기능을 `features/README.md` 색인의 `닿는 코드` 열로 고르고, 고른 기능 파일의 `How to get to it (user POV)` 에 적힌 **모든 진입 경로**를 조작한다. 편한 경로 하나만 조작한 증명은 불완전하다.
3. **바뀐 파일이 화면을 그리지 않을 때만** 어느 기능에도 닿지 않는다는 사실과 근거(바뀐 파일·그 파일이 화면에 닿지 않는 이유)를 적고 앱 조작을 건너뛴다. 화면을 그리는데 색인에 없으면 지도 공백이다 — 그 기능 파일을 더해 조작한다.
4. 보고에는 기능 ID · 쓴 진입 경로 · 증거 파일 경로 · 판정을 적는다. 닿지 못한 경로는 시도한 명령과 채우지 못한 전제와 함께 적고, 다른 경로로 검증했다고 적지 않는다.
