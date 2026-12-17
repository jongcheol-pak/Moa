param(
    [Parameter(Mandatory)][string]$RepoRoot,
    [switch]$Release,
    [string]$RunId = ('perf-' + (Get-Date -Format 'yyyyMMdd-HHmmss')),
    [string[]]$Case = @('dirsize', 'frame', 'memory', 'resize'),
    [string]$Fixture = (Join-Path $env:LOCALAPPDATA 'karina-plugin\verify\moa\perf-fixture'),
    [string]$SizeTarget = '',
    [string]$Exe = ''
)
if (-not $SizeTarget) { $SizeTarget = Join-Path $Fixture 'tree' }
$Case = @($Case | ForEach-Object { $_ -split ',' } | Where-Object { $_ })
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'common.ps1')
Add-Type -Namespace VerifyMoaPerf -Name Input -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[DllImport("user32.dll")] public static extern void mouse_event(uint flags, int dx, int dy, uint data, System.UIntPtr extra);
[DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, System.UIntPtr extra);
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(System.IntPtr hwnd);
'@

function New-PerfFixture {
    param([string]$Root)
    if (Test-Path (Join-Path $Root 'done.txt')) { return }
    if (Test-Path $Root) { Remove-Item -Recurse -Force $Root }
    $tree = Join-Path $Root 'tree'
    $flat = Join-Path $Root 'flat'
    $bytes = [byte[]]::new(1024)
    foreach ($i in 1..40) {
        foreach ($j in 1..5) {
            foreach ($k in 1..5) {
                $dir = Join-Path $tree ("dir{0:D2}\sub{1}\leaf{2}" -f $i, $j, $k)
                [void][IO.Directory]::CreateDirectory($dir)
                foreach ($f in 1..12) { [IO.File]::WriteAllBytes((Join-Path $dir "f$f.bin"), $bytes) }
            }
        }
    }
    [void][IO.Directory]::CreateDirectory($flat)
    foreach ($n in 1..10000) { [IO.File]::WriteAllBytes((Join-Path $flat ("item{0:D5}.txt" -f $n)), $bytes[0..15]) }
    Set-Content (Join-Path $Root 'done.txt') (Get-Date).ToString('o')
}

function Invoke-Input {
    param([string[]]$Arguments)
    for ($try = 1; $try -le 5; $try++) {
        $res = Invoke-Orca ($Arguments + @('--app', "pid:$($script:run.pid)", '--window-id', "$($script:run.windowId)", '--restore-window', '--no-screenshot'))
        if ($res.ok) { return }
        [VerifyMoaPerf.Input]::keybd_event(0x12, 0, 0, [UIntPtr]::Zero)
        [VerifyMoaPerf.Input]::keybd_event(0x12, 0, 2, [UIntPtr]::Zero)
        [void][VerifyMoaPerf.Input]::SetForegroundWindow([IntPtr][int64]$script:run.windowId)
        Start-Sleep -Milliseconds 500
    }
    throw "orca 입력 실패: $($Arguments -join ' ') — $($res.error.code)"
}

function Open-Folder {
    param([string]$Path)
    Invoke-Input @('click', '--x', '600', '--y', '82')
    Invoke-Input @('hotkey', '--key', 'CmdOrCtrl+A')
    Invoke-Input @('type-text', '--text', $Path)
    Invoke-Input @('press-key', '--key', 'Return')
}

function Read-PerfLines {
    param([int]$Skip)
    if (-not (Test-Path $script:log)) { return @() }
    return @(Get-Content $script:log | Select-Object -Skip $Skip | ForEach-Object {
            $p = $_ -split ' ', 4
            [pscustomobject]@{ kind = $p[1]; ms = [double]$p[2]; extra = $p[3] }
        })
}

function Get-LogLength { if (Test-Path $script:log) { @(Get-Content $script:log).Count } else { 0 } }

function Get-Median {
    param([double[]]$Values)
    if (-not $Values -or $Values.Count -eq 0) { return 'na' }
    $sorted = $Values | Sort-Object
    return [math]::Round($sorted[[int][math]::Floor(($sorted.Count - 1) / 2)], 2)
}

New-PerfFixture -Root $Fixture
Get-ChildItem -Recurse -File (Join-Path $Fixture 'tree') | Measure-Object | Out-Null

$env:MOA_PERF_LOG = '1'
$launchArgs = @('-NoProfile', '-File', (Join-Path $PSScriptRoot 'launch.ps1'), '-RepoRoot', $RepoRoot, '-RunId', $RunId)
if ($Release) { $launchArgs += '-Release' }
if ($Exe) { $launchArgs += @('-Exe', $Exe) }
$out = & pwsh @launchArgs 2>&1
$runDirLine = $out | Where-Object { $_ -like 'RUN_DIR=*' } | Select-Object -Last 1
if (-not $runDirLine) { throw "launch 실패:`n$($out -join "`n")" }
$runDir = $runDirLine.ToString().Substring(8)
$script:run = Read-Run -RunDir $runDir
$script:log = Join-Path (Split-Path $script:run.exe) 'perf.log'
$result = [ordered]@{}
try {
    Start-Sleep -Seconds 2
    if ($Case -contains 'dirsize') {
        foreach ($visit in 'first', 'revisit') {
            if ($visit -eq 'revisit') {
                Open-Folder (Join-Path $Fixture 'flat')
                Start-Sleep -Seconds 2
            }
            $mark = Get-LogLength
            Open-Folder $SizeTarget
            $deadline = (Get-Date).AddSeconds(300)
            $done = $null
            while (-not $done -and (Get-Date) -lt $deadline) {
                Start-Sleep -Milliseconds 200
                $done = Read-PerfLines -Skip $mark | Where-Object kind -eq 'dirsize_done' | Select-Object -First 1
            }
            $result["dirsize_${visit}_ms"] = if ($done) { [math]::Round($done.ms, 1) } else { 'none' }
            $result["dirsize_${visit}_extra"] = if ($done) { $done.extra } else { '' }
        }
    }
    if ($Case -contains 'frame' -or $Case -contains 'memory') {
        Open-Folder (Join-Path $Fixture 'flat')
        Start-Sleep -Seconds 3
        $mark = Get-LogLength
        foreach ($i in 1..10) { Invoke-Input @('scroll', '--x', '700', '--y', '400', '--direction', 'down', '--pages', '3') }
        Start-Sleep -Seconds 1
        $lines = Read-PerfLines -Skip $mark
        $result.scroll_render_med = Get-Median ($lines | Where-Object kind -eq 'render' | ForEach-Object ms)
        $result.scroll_cpu_med = Get-Median ($lines | Where-Object kind -eq 'frame_cpu' | ForEach-Object ms)
        $cpu = @($lines | Where-Object kind -eq 'frame_cpu' | ForEach-Object ms)
        $result.scroll_cpu_max = if ($cpu.Count) { [math]::Round(($cpu | Measure-Object -Maximum).Maximum, 2) } else { 'na' }
        $result.scroll_frames = @($lines | Where-Object kind -eq 'render').Count
        $proc = Get-Process -Id $script:run.pid
        $result.private_mb = [math]::Round($proc.PrivateMemorySize64 / 1MB, 1)
        $result.ws_mb = [math]::Round($proc.WorkingSet64 / 1MB, 1)
    }
    if ($Case -contains 'resize') {
        $hwnd = [IntPtr][int64]$script:run.windowId
        $rect = New-Object VerifyMoa.WinApi+RECT
        [void][VerifyMoa.WinApi]::GetWindowRect($hwnd, [ref]$rect)
        Invoke-Input @('click', '--x', '700', '--y', '16')
        $mark = Get-LogLength
        $x = $rect.Right - 3; $y = $rect.Bottom - 3
        [void][VerifyMoaPerf.Input]::SetCursorPos($x, $y)
        Start-Sleep -Milliseconds 200
        [VerifyMoaPerf.Input]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
        foreach ($step in 1..60) {
            $dx = if ($step -le 30) { -8 * $step } else { -8 * (60 - $step) }
            [void][VerifyMoaPerf.Input]::SetCursorPos($x + $dx, $y + [int]($dx / 2))
            Start-Sleep -Milliseconds 16
        }
        [VerifyMoaPerf.Input]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
        Start-Sleep -Seconds 1
        $lines = Read-PerfLines -Skip $mark
        $gaps = @($lines | Where-Object kind -eq 'frame_gap' | ForEach-Object ms)
        $result.resize_render_med = Get-Median ($lines | Where-Object kind -eq 'render' | ForEach-Object ms)
        $result.resize_cpu_med = Get-Median ($lines | Where-Object kind -eq 'frame_cpu' | ForEach-Object ms)
        $result.resize_gap_med = Get-Median $gaps
        $result.resize_gap_max = if ($gaps.Count) { [math]::Round(($gaps | Measure-Object -Maximum).Maximum, 1) } else { 'na' }
        $result.resize_frames = $gaps.Count
    }
} finally {
    Copy-Item $script:log (Join-Path $script:run.evidenceDir 'perf.log') -ErrorAction SilentlyContinue
    & pwsh -NoProfile -File (Join-Path $PSScriptRoot 'stop.ps1') -RunDir $runDir | Out-Null
}
Write-Output ('PERF run=' + $RunId + ' ' + (($result.GetEnumerator() | ForEach-Object { "$($_.Key)=$($_.Value)" }) -join ' '))
