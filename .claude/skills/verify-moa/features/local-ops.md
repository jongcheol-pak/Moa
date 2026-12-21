# 로컬 조작 (우클릭·이름 바꾸기·끌기·되돌리기·빠른 이동·미리보기·비교·검색·zip)

사용자는 로컬 폴더 목록에서 항목을 우클릭해 앱 메뉴(아이콘 줄 `잘라내기`·`복사`·`이름 바꾸기`·`삭제`, 셸 항목, `Windows 기본 메뉴`)를 열고, F2 로 이름을 바꾸며(둘 이상이면 일괄 이름 대화), 줄을 다른 패널로 끌어 복사하고, Ctrl+Z 로 되돌린다. Ctrl+P 로 가 본 곳·즐겨찾기·탭·워크스페이스를 찾아 옮기고, Space 로 오른쪽 미리보기 창을 켜고 끄며, 패널 메뉴의 `비교` 로 두 패널을 견주고, 주소창 옆 필터란으로 거르거나 Enter 로 하위 폴더를 찾으며, zip 파일을 두 번 눌러 안을 본다.

## Sub-features

- `context-menu` — 줄·빈 자리 우클릭 → 앱 메뉴(뼈대가 먼저 뜨고 셸 항목이 채워진다) · `Windows 기본 메뉴` 는 Windows 표준 메뉴.
- `tree-favorite-menu` — 트리 드라이브·폴더 줄 우클릭 → `즐겨찾기에 추가` · 사용자가 추가한 즐겨찾기 줄 우클릭 → `즐겨찾기에서 제거`(고정 즐겨찾기 줄은 메뉴 없음).
- `rename` — 하나 고르고 F2 → 줄 안 편집 · 둘 이상 고르고 F2 → `이름 한꺼번에 바꾸기` 대화.
- `drag-copy` — 줄을 다른 패널 목록으로 끌어 복사(Shift 이동) · 워크스페이스 카드 끌어 차례 바꾸기.
- `undo` — Ctrl+Z 로 마지막 이름 바꾸기·만들기·복사를 되돌린다.
- `workspace-delete` — 워크스페이스 카드 우클릭 → `삭제` → 확인 대화.
- `palette` — Ctrl+P → 질의 → Enter.
- `preview` — Space(수식 키 없이)로 미리보기 창 열고 닫기.
- `compare` — 분할 뒤 패널 메뉴 `비교` → 색칠·상태 줄 요약 · `한쪽에만 있는 것 선택`.
- `filter-search` — 필터란 입력 → 거르기 · Enter → 하위 폴더 검색(경로 열).
- `zip-open` — zip 줄 더블클릭 → zip 탭.

## How to get to it (user POV)

- 목록 줄·빈 자리에서 마우스 오른쪽 단추.
- 목록에 포커스가 있을 때 F2 · Ctrl+Z · Ctrl+P · Space.
- 탭 줄 오른쪽 끝 `…` 패널 메뉴 → `비교`(패널이 둘 이상이고 둘 다 로컬일 때 켜짐 · 로컬 패널이 셋 이상이면 `비교` 가 하위 메뉴가 되어 비교 상대를 고른다).
- 주소창 오른쪽 `검색` 입력란.

## Driving it with orca computer

Preconditions:

- `doctor.ps1` 이 `DOCTOR: OK`.
- `run.workDir` 에 시험 파일을 만든다(예: `a.txt`·`b.txt`·`sub\deep.txt`·`other\` 폴더·`pic.png`·`z.zip`). 활성 패널을 `navigate.md` 의 「경로 입력」으로 그 폴더로 옮긴다.

- **우클릭 메뉴.** 줄을 `click --mouse-button right` 한다. 1초 뒤 `shot.ps1`. 메뉴 위쪽 아이콘 줄과 셸 항목, 맨 아래 `Windows 기본 메뉴` 가 보인다. Esc 로 닫는다.
- **일괄 이름.** 줄 하나 클릭 → 다른 줄을 `click --modifiers CmdOrCtrl` → 고른 줄을 `click --mouse-button right` → 메뉴의 `이름 한꺼번에 바꾸기...`(orca `press-key` 는 F2 같은 기능 키를 받지 않는다 — 아래 Gotchas). 대화의 `찾을 글자`·`바꿀 글자` 를 클릭해 입력하면 `새 이름` 열이 바뀌고 `적용` 이 켜진다(이름 목록이 오기 전·충돌이면 흐림 — 확장자는 `확장자도 바꾸기` 를 켜야 걸린다). `적용` 뒤 `Get-ChildItem` 으로 이름을 확인한다.
- **끌기.** `hotkey --key CmdOrCtrl+Alt+Right` 로 분할하고 오른쪽 주소창으로 다른 폴더를 연다. 왼쪽 줄을 눌러 오른쪽 목록까지 끌어 놓는다(끄는 중 미리보기·대상 패널 테두리). 오른쪽 폴더의 `Get-ChildItem` 에 같은 이름이 생긴다.
- **탭 끌기.** 분할 뒤 탭을 다른 패널 본문 가장자리 띠(본문 폭·높이의 바깥 10%)에 끌어 놓으면 그쪽으로 나뉘어 새 패널에 그 탭 하나가 서고, 가운데에 놓으면 그 패널로 옮겨 가며, 탭 줄 위 탭의 오른쪽 절반에 놓으면 그 뒤에 끼워진다. 탭 제목이 모두 같으면(새 탭은 같은 폴더) 결과를 가를 수 없으니 한 탭을 먼저 다른 폴더로 옮긴다. 탭 오른쪽 끝 ✕ 단추 위에 놓아도 같다.
- **팔레트.** `hotkey --key CmdOrCtrl+P` → `type-text --text` 로 폴더 이름 일부 → Enter. 걸린 후보만 남고 Enter 뒤 활성 패널이 그 폴더를 보인다(한 번 가 본 폴더가 「최근」 후보다).
- **미리보기.** 그림·글 파일 줄 클릭 → `press-key --key Space`. 오른쪽에 이름과 내용이 서고 다시 Space 면 닫힌다.
- **비교.** 분할 뒤 왼쪽 `…` → `비교`. 한쪽에만 있는 줄은 푸른 칠, 크기·시각이 다른 줄은 누런 칠, 두 상태 줄에 `비교 · 한쪽에만 N · 다름 N`. 다시 `…` 를 열면 `비교` 에 체크와 `한쪽에만 있는 것 선택` 이 있다.
- **필터·검색.** 필터란 클릭 → `type-text --text txt` → 거른 목록 → Enter → 하위 폴더 결과와 `경로` 열.
- **zip.** zip 줄을 `click --click-count 2` 로 두 번 누른다 → 탭 제목이 zip 이름이 되고 안 항목이 선다.
- **증명.** 단계마다 캡처와 `Get-ChildItem` 출력을 `evidence\<n>-<기능 ID>` 로 남긴다.

## Gotchas

- `Windows 기본 메뉴` 로 여는 Windows 표준 메뉴는 앱 창 밖의 별도 창이라 `shot.ps1`(앱 창 PrintWindow)에 찍히지 않는다 — 그 상태는 화면 복사로 찍는다.
- `Windows 기본 메뉴`(Windows 표준 메뉴)는 모달이라 떠 있는 동안 다른 조작이 앱에 닿지 않는다 — Esc 로 닫고 다음 단계로 간다.
- 대화가 떠 있으면 바깥 누름은 대화를 닫는다(아래 사이드바·목록에 닿지 않는다).
- 더블클릭(zip 열기·폴더 열기)은 `click --click-count 2` 한 번으로 한다 — `click` 을 두 번 부르면 두 누름 사이가 벌어져 더블클릭으로 묶이지 않을 수 있다.
- orca `press-key` 는 `Return`·`Escape`·`Tab`·`Space`·`Backspace`·`Delete`·방향키 등과 글자 하나만 받고 F2 같은 기능 키는 `invalid_argument Unsupported key: F2` 로 거부한다(단독 `hotkey --key F2` 도 수식 키가 없다고 거부, 2026-12-16 실측). 기능 키로 여는 동작은 우클릭 메뉴로 연다.
- 탐색기에서 앱으로 끌어 놓기는 합성 입력으로 끝까지 재현되지 않아 사람이 확인한다. 드롭 효과 커서도 캡처에 담기지 않는다.
- **앱에서 탐색기 창으로 끌어내기(OLE)는 재현된다** — `orca computer drag` 가 아니라 user32 `mouse_event`(왼쪽 버튼 누름 → `SetCursorPos` 로 40단계 이동해 앱 창 밖 탐색기 창 안까지 → 놓음)로 한다. 받을 탐색기 창은 `Shell.Application` 의 `Explore(<폴더>)` 로 열고 `SetWindowPos(HWND_TOPMOST)` 로 앞에 둬야 화면 복사에 보인다(다른 앱 오버레이 뒤에 가린다). 판정은 받은 폴더의 `Get-ChildItem` 이다. 끌기 전에 `Show-MainWindow`(`helpers/common.ps1`)로 앱 창을 앞으로 올리고, 끌어낼 창 밖 지점이 주 모니터 안이어야 한다 — 음수 좌표(왼쪽 보조 모니터)로 넘기면 끌어내기가 시작되지 않았다(앱 창을 `SetWindowPos` 로 x=500 처럼 안쪽으로 옮겨 둔다). 같은 끌기로 나갔다가 자기 창 패널로 돌아와 놓을 수도 있다(놓기 강조·복사가 없어야 정상). PowerShell 에서 함수 이름 `mv` 는 별칭과 겹쳐 쓸 수 없다. 버튼을 누른 채 끄는 동안 `shot.ps1` 은 앱 창이 아니라 끌기 그림 창(약 386x96)을 찍으므로 그 구간은 주 모니터 전체 화면 복사로 남긴다.
- `Windows 기본 메뉴` 는 우클릭 메뉴 맨 아래 줄이다 — 2026-12-21 실측 창 기준 약 (420,490). 메뉴를 띄운 채 폴더에 파일을 만들어 앱 생존을 재는 시나리오는 이벤트 로그(`Get-WinEvent -FilterHashtable @{LogName='Application'; Id=1000}` 의 moa 줄)로 크래시를 읽는다.
- 2026-12-21 증명(모달 렌더 밖 회차): 표준 메뉴 중 파일 생성 생존·창 밖 탐색기로 끌어내기 복사 통과 — 위 `mouse_event`·`TOPMOST`.
- 2026-12-15 증명(plan 2 GPUI 이식): 위 단계 전부 통과 — OS 끌기·드롭 커서만 사람 확인.
- 끌기는 `orca computer drag --app pid:<pid> --window-id <id> --restore-window --from-x … --from-y … --to-x … --to-y …`(창 기준 좌표)로 놓기까지 한 번에 한다(`--restore-window` 없이는 `background_unavailable` 로 거부). 놓기까지 한 번에 하므로 끄는 도중(강조 박스·가이드 선) 화면은 찍지 못한다 — 창 시험(`ui::window::tab_drag`)이 그 요소를 잰다.
- 2026-12-16 증명(탭 끌기 회차): 탭 끌기의 놓은 뒤 화면 두 장(분할·순서 바꾸기) 통과 — `orca computer drag --restore-window`, 끄는 도중 화면은 사람 확인.
