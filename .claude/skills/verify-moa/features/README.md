# MOA 검증 지도

이 폴더는 MOA 의 사용자 기능을 검증하는 유지 대상 정본이다. 앱을 조작하기 전에 이 색인을 읽고, 맞는 기능 파일을 조작법으로 쓴다.

## 기본 전제

- `../helpers/launch.ps1 -RepoRoot <레포 루트>` 로 띄운 실행 사본만 조작한다. 다른 MOA 가 떠 있으면 띄우지 않는다(중복 실행 방지 뮤텍스).
- 빈 `settings.json` 에서 시작한다 — 창 캡처 1116x708, 워크스페이스 `워크스페이스 1` 하나, 탭 하나가 사용자 홈 폴더를 연다. 시드 데이터는 없고, 파일 기능은 실행 폴더의 빈 `work\`(`run.json` 의 `workDir`)에서 한다.
- `../helpers/doctor.ps1 -RunDir <실행 폴더>` 가 `DOCTOR: OK` 여야 조작한다.

## 조작 규칙

- 접근성 트리에 이름 있는 요소가 `검색` 입력란 하나뿐이라 모든 조작은 창 기준 좌표다. 좌표는 매번 직전 `shot.ps1` 캡처에서 읽고, 기능 파일에는 자리를 찾는 기준만 적는다.
- 조작은 `orca computer click|hotkey|type-text|press-key --app pid:<PID> --window-id <창 id> --restore-window --no-screenshot --json` 이다(`../SKILL.md` Drive). 조작하는 동안 사용자 화면·포인터를 쓴다.
- 키 입력 전에 대상 영역(목록·입력란)을 한 번 클릭해 포커스를 옮긴다.
- 정리 때 증거 파일은 지우지 않는다(`../helpers/stop.ps1`).

## 증명과 건너뜀 보고

- 조작 전후 캡처(`shot.ps1`)와 부수 효과(파일시스템·`settings.json`)를 함께 남긴다.
- 증거마다 기능 ID 와 쓴 진입 경로를 적는다.
- 닿지 못한 경로는 시도한 명령과 채우지 못한 전제와 함께 보고한다. 건너뛴 경로를 다른 경로로 검증했다고 보고하지 않는다.

## 기능 파일 규칙

H1 제목과 사용자에게 보이는 동작 한 문단 뒤에 H2 넷을 이 순서로 쓴다: `Sub-features` · `How to get to it (user POV)` · `Driving it with orca computer` · `Gotchas`. 구현 세부는 넣지 않는다.

## 기능

| 기능 | 파일 | 닿는 코드 |
|---|---|---|
| 새 폴더·새 파일 만들기 | [create-item.md](./create-item.md) | `src/ui/view/tabs.rs`(패널 메뉴) · `src/ui/menu.rs`(단축키) · `src/ui/app.rs` · `src/fs/create.rs`(이름 번호 규칙) · `src/fs/file_op.rs` · `src/i18n/*` |
| 주소창 탐색 | [navigate.md](./navigate.md) | `src/ui/view/address_bar.rs` · `src/ui/address_bar.rs` · `src/ui/panel.rs` · `src/panel/history.rs` · `src/ui/view/status_bar.rs`(패널 상태 줄) · `src/ui/menu.rs`(Alt+화살표) · `src/ui/window.rs` · `src/fs/*`(열거) · `src/ui/view/file_list.rs`·`src/ui/file_list.rs` |
| 워크스페이스 만들기·이름 | [workspace.md](./workspace.md) | `src/ui/view/sidebar.rs` · `src/ui/sidebar.rs` · `src/ui/view/titlebar.rs` · `src/app/workspace.rs` · `src/app/settings.rs`(세션 스키마) · `src/app/session_saver.rs`(세션 디스크 쓰기·종료 저장) |
| 탭·폴더 트리·보기 모드·분할 | [panes.md](./panes.md) | `src/ui/view/tabs.rs`·`src/ui/tabs.rs` · `src/ui/view/tree.rs`·`src/ui/tree.rs` · `src/ui/view/status_bar.rs`(트리·보기 버튼) · `src/ui/view_mode.rs`·`src/ui/list_grid.rs`·`src/ui/list_details.rs` · `src/ui/view/splitter.rs`·`src/ui/splitter.rs` · `src/ui/window.rs` |
| 로컬 조작(우클릭·이름 바꾸기·끌기·되돌리기·팔레트·미리보기·비교·검색·zip) | [local-ops.md](./local-ops.md) | `src/ui/view/shell_menu.rs`·`src/ui/shell_context_menu.rs`·`src/ui/app/shell_menu.rs` · `src/ui/bulk_rename_dialog.rs` · `src/ui/dialog.rs` · `src/ui/palette.rs` · `src/ui/preview.rs` · `src/ui/app/compare.rs`·`src/ui/splitter.rs`(비교 메뉴)·`src/ui/view/tabs.rs`(비교 줄)·`src/ui/view/file_list.rs`(비교 칠) · `src/ui/view/tree.rs`(트리 메뉴) · `src/ui/window/tab_drag/*` · `src/ui/window.rs` · `src/ui/app.rs` · `src/fs/*`(파일 작업·셸 메뉴 워커·끌기) |
| 원격(사이트 관리자·연결·원격 목록·원격 메뉴·전송 도크·서버 로그) | [remote.md](./remote.md) | `src/ui/view/connections.rs` · `src/ui/view/site_manager.rs`·`src/ui/site_manager.rs`·`src/ui/site_manager/*` · `src/ui/remote_menu.rs` · `src/ui/view/remote.rs` · `src/ui/view/dock.rs`·`src/ui/view/queue.rs`·`src/ui/view/log.rs` · `src/ui/view/status_bar.rs`(앱 상태 줄 `전송`) · `src/ui/queue_panel.rs`·`src/ui/log_panel.rs` · `src/ui/window/remote.rs`·`src/ui/window/site_manager.rs`·`src/ui/window/dock.rs` · `src/ui/app/remote.rs`·`src/ui/app/dock.rs`·`src/ui/app/fake_remote.rs`·`src/ui/app/transfer_conflict.rs` · `src/remote/*` |
| 설정 메뉴·설정 화면·트레이 | [settings-menu.md](./settings-menu.md) | `src/ui/view/titlebar.rs`·`src/ui/titlebar.rs` · `src/ui/menu.rs` · `src/ui/window/app_dialogs.rs` · `src/ui/app/update.rs` · `src/ui/settings_dialog.rs`·`src/ui/font_scan.rs` · `src/ui/about_dialog.rs` · `src/ui/license_dialog.rs` · `src/ui/tray.rs` · `src/i18n/*` |
