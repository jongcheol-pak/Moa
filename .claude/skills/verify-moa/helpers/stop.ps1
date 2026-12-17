# launch.ps1 이 띄운 MOA 만 내리고 실행 사본·작업 폴더를 지운다. 증거 폴더는 남긴다.
#
# 사용: pwsh -File stop.ps1 -RunDir <실행 폴더>
param([Parameter(Mandatory)][string]$RunDir)
. (Join-Path $PSScriptRoot 'common.ps1')

$run = Read-Run -RunDir $RunDir
$proc = Get-Process -Id $run.pid -ErrorAction SilentlyContinue
# PID 재사용 대비 — 경로가 우리 사본일 때만 내린다
$children = @()
$ours = $proc -and (Test-SamePath $proc.Path $run.exe)
if ($ours -or -not $proc) {
    $since = [datetime]$run.startedAt
    $all = @(Get-CimInstance Win32_Process | Where-Object { $_.CreationDate -gt $since })
    $parents = @([int]$run.pid)
    while ($parents.Count) {
        $next = @($all | Where-Object { $_.ParentProcessId -in $parents -and $_.ProcessId -notin $children.ProcessId })
        $children += $next
        $parents = @($next | ForEach-Object { $_.ProcessId })
    }
}
if ($ours) {
    # 먼저 창을 닫게 해 종료 저장을 거치게 한다. 트레이 설정이면 숨기만 하므로 기다린 뒤 강제로 내린다.
    # 강제 종료도 끝날 때까지 기다린다 — 아직 exe 를 쥐고 있으면 아래 app\ 삭제가 공유 위반으로 실패한다
    $null = $proc.CloseMainWindow()
    if (-not $proc.WaitForExit(5000)) {
        Stop-Process -Id $run.pid -Force
        if (-not $proc.WaitForExit(10000)) { throw "PID $($run.pid) 를 강제로 내렸지만 10초 안에 끝나지 않았다 — 실행 폴더를 지우지 않는다: $RunDir" }
    }
    Write-Output "STOPPED PID $($run.pid)"
} elseif ($proc) {
    Write-Output "SKIP PID $($run.pid) — 경로가 다르다($($proc.Path)), 남의 프로세스라 건드리지 않는다"
} else {
    Write-Output "PID $($run.pid) 이미 끝남"
}
foreach ($c in $children) {
    $live = Get-Process -Id $c.ProcessId -ErrorAction SilentlyContinue
    if ($live -and [math]::Abs(($live.StartTime - $c.CreationDate).TotalSeconds) -lt 1) {
        Stop-Process -Id $c.ProcessId -Force
        Write-Output "STOPPED CHILD PID $($c.ProcessId) $($c.Name)"
    }
}

# 실행 사본 옆 settings.json 은 세션 부수 효과의 증거라 지우기 전에 증거 폴더로 옮긴다
$settings = Join-Path (Split-Path $run.exe) 'settings.json'
if (Test-Path $settings) { Copy-Item $settings (Join-Path $run.evidenceDir 'settings.final.json') -Force }

foreach ($dir in (Split-Path $run.exe), $run.workDir) {
    for ($try = 1; (Test-Path $dir) -and $try -le 5; $try++) {
        try { Remove-Item -Recurse -Force $dir -ErrorAction Stop }
        catch { if ($try -eq 5) { throw "$dir 를 지우지 못했다 — $_" } else { Start-Sleep -Milliseconds 1000 } }
    }
}
Write-Output "EVIDENCE=$($run.evidenceDir)"
