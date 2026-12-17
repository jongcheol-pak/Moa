# 「이 MOA 인스턴스를 조작해도 되는가」 읽기 전용 점검. 아무것도 바꾸지 않는다.
#
# 사용: pwsh -File doctor.ps1 -RunDir <실행 폴더>
# 각 줄 OK/FAIL 로 찍고, FAIL 이 하나라도 있으면 exit 1.
param([Parameter(Mandatory)][string]$RunDir)
. (Join-Path $PSScriptRoot 'common.ps1')
$ErrorActionPreference = 'Continue'

$fails = 0
function Report([bool]$ok, [string]$what) {
    if ($ok) { Write-Output "OK   $what" } else { Write-Output "FAIL $what"; $script:fails++ }
}

try { $run = Read-Run -RunDir $RunDir } catch { Report $false "run.json 읽기 — $_"; Write-Output "DOCTOR: FAIL $fails 건 — 조작하지 않는다"; exit 1 }

$cli = $null
try { $cli = Get-OrcaCli } catch { }
Report ([bool]$cli) "Orca CLI: $cli"
if ($cli) {
    try {
        $caps = Invoke-Orca @('capabilities')
        Report ([bool]$caps.ok) "orca computer capabilities$(if ($caps.ok) { " — $($caps.result.provider)" } else { " — $($caps.error.code) $($caps.error.message)" })"
    } catch { Report $false "orca computer capabilities — $_" }
}

# 2. 프로세스가 우리가 띄운 사본인가
$proc = Get-Process -Id $run.pid -ErrorAction SilentlyContinue
Report ([bool]$proc) "PID $($run.pid) 살아 있음"
if ($proc) { Report (Test-SamePath $proc.Path $run.exe) "PID $($run.pid) 경로 = $($proc.Path) (기대 $($run.exe))" }

# 3. 다른 MOA 가 없는가 — 있으면 중복 실행 방지가 입력·세션 저장을 섞는다
$others = Get-OtherMoa -ExceptPid $run.pid
Report (-not $others) "다른 MOA 없음$(if ($others) { ' — ' + (($others | ForEach-Object { "PID $($_.Id) $($_.Path)" }) -join '; ') })"

if (Test-Path $run.exe) {
    $hash = (Get-FileHash $run.exe -Algorithm SHA256).Hash
    Report ($hash -eq $run.exeSha256) "사본 해시가 launch 때와 같음"
}
if ($run.headSha) {
    $head = (git -C $run.repoRoot rev-parse HEAD)
    Report ($head -eq $run.headSha) "build-matches-head — 떠 있는 빌드 $($run.headSha.Substring(0, 9)) · 지금 HEAD $(if ($head) { $head.Substring(0, 9) })"
    $tree = Get-TreeState -RepoRoot $run.repoRoot
    Report ($tree -eq "$($run.treeState)") "tree-unchanged-since-launch$(if ($tree -ne "$($run.treeState)") { ' — launch 뒤 작업 트리가 바뀌었다' })"
} else {
    Write-Output "OK   build-matches-head · tree-unchanged-since-launch — 해당 없음(-Exe 로 띄움)"
}
$builtOk = (Test-Path $run.builtExe) -and ((Get-FileHash $run.builtExe -Algorithm SHA256).Hash -eq $run.exeSha256)
Report $builtOk "exe-not-rebuilt-since-launch — $($run.builtExe) 가 launch 때 복사한 것과 같음"

# 5. 창이 보이고 화면이 잠기지 않았는가 — 스크린샷 한 장으로 본다
if ($proc) {
    $window = $null
    try {
        $window = Find-MainWindow -ProcessId $run.pid
        Report ([bool]$window) "주 창 보임$(if ($window) { " (id $($window.id), $($window.width)x$($window.height))" })"
    } catch { Report $false "주 창 찾기 — $_" }
    if ($window -and $cli) {
        try {
            $state = Invoke-Orca @('get-app-state', '--app', "pid:$($run.pid)", '--window-id', "$($window.id)", '--no-screenshot')
            Report ([bool]$state.ok) "Orca 가 창 상태를 읽음$(if (-not $state.ok) { " — $($state.error.code) $($state.error.message)" })"
        } catch { Report $false "Orca 창 상태 읽기 — $_" }
    }
    if ($window) { Report ($window.id -eq $run.windowId) "창 id 가 launch 때와 같음 ($($run.windowId))" }
}

if ($fails -gt 0) { Write-Output "DOCTOR: FAIL $fails 건 — 조작하지 않는다"; exit 1 }
Write-Output 'DOCTOR: OK'
