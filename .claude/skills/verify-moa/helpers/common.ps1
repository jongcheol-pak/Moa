# verify-moa 헬퍼가 함께 쓰는 함수 — 다른 헬퍼가 dot-source 한다. 직접 실행하지 않는다.

$ErrorActionPreference = 'Stop'

function Get-OrcaCli {
    $cmd = Get-Command orca -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($cmd) { return $cmd.Source }
    $installed = Join-Path $env:LOCALAPPDATA 'Programs\orca\resources\bin\orca.exe'
    if (Test-Path $installed) { return $installed }
    throw 'orca CLI 를 찾지 못했다 — PATH 에도 설치본(%LOCALAPPDATA%\Programs\orca\resources\bin\orca.exe)에도 없다'
}

function Invoke-Orca {
    param([Parameter(Mandatory)][string[]]$Arguments)
    $cli = Get-OrcaCli
    $errLines = [System.Collections.Generic.List[string]]::new()
    $text = (& $cli computer @Arguments --json 2>&1 | ForEach-Object {
            if ($_ -is [System.Management.Automation.ErrorRecord]) { $errLines.Add("$_") } else { $_ }
        } | Out-String)
    $exit = $LASTEXITCODE
    $stderr = $errLines -join "`n"
    try { $res = $text | ConvertFrom-Json } catch { throw "orca computer 출력이 JSON 이 아니다 (exit $exit): $text$(if ($stderr) { " / stderr: $stderr" })" }
    if ($exit -ne 0 -and $res.ok -ne $false) { throw "orca computer 가 exit $exit 로 끝났다: $text$(if ($stderr) { " / stderr: $stderr" })" }
    return $res
}

# 8.3 짧은 경로(C:\Users\LONGNA~1\...)를 긴 경로로 편다 — %TEMP% 가 짧은 경로인 프로필이 있고,
# Process.Path 는 늘 긴 경로라 그대로 비교하면 우리 사본을 남의 것으로 본다
Add-Type -Namespace VerifyMoa -Name PathApi -MemberDefinition @'
[DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
public static extern uint GetLongPathNameW(string shortPath, System.Text.StringBuilder longPath, uint bufferLength);
'@
function Get-LongPath {
    param([Parameter(Mandatory)][string]$Path)
    $buf = [System.Text.StringBuilder]::new(32768)
    $len = [VerifyMoa.PathApi]::GetLongPathNameW($Path, $buf, [uint32]$buf.Capacity)
    if ($len -eq 0 -or $len -gt $buf.Capacity) { return $Path }   # 없는 경로 등 — 받은 그대로 둔다
    return $buf.ToString()
}

# 두 경로가 같은 파일을 가리키는가 — 짧은 경로·대소문자 차이를 무시한다
function Test-SamePath {
    param([string]$A, [string]$B)
    if (-not $A -or -not $B) { return $false }
    return [string]::Equals((Get-LongPath $A), (Get-LongPath $B), [System.StringComparison]::OrdinalIgnoreCase)
}

# 이 로그온 세션의 다른 MOA 를 찾는다 — 중복 실행 방지 뮤텍스가 Local\ 이라 다른 세션(다른 사용자·RDP)의 MOA 는 충돌하지 않는다
function Get-OtherMoa {
    param([int]$ExceptPid = 0)
    $session = (Get-Process -Id $PID).SessionId
    return Get-Process moa -ErrorAction SilentlyContinue | Where-Object { $_.SessionId -eq $session -and $_.Id -ne $ExceptPid }
}

function Test-MoaMutexHeld {
    $m = $null
    if ([System.Threading.Mutex]::TryOpenExisting('Local\MOA-single-instance', [ref]$m)) { $m.Dispose(); return $true }
    return $false
}

function Get-TreeState {
    param([Parameter(Mandatory)][string]$RepoRoot)
    $lines = @(git -C $RepoRoot -c core.quotepath=off status --porcelain=v1 --untracked-files=all -- src assets Cargo.toml Cargo.lock build.rs app.manifest)
    $out = foreach ($l in $lines) {
        $path = $l.Substring(3) -replace '^.* -> ', ''
        $full = Join-Path $RepoRoot $path
        $hash = if (Test-Path -LiteralPath $full -PathType Leaf) { (Get-FileHash -LiteralPath $full -Algorithm SHA256).Hash } else { '-' }
        "$l $hash"
    }
    return ($out -join "`n")
}

function Invoke-MoaInput {
    param([Parameter(Mandatory)]$Run, [Parameter(Mandatory)][string[]]$Arguments)
    $full = $Arguments + @('--app', "pid:$($Run.pid)", '--window-id', "$($Run.windowId)", '--restore-window', '--no-screenshot')
    $res = Invoke-Orca $full
    if (-not $res.ok -and $res.error.code -eq 'window_not_focused') {
        Show-MainWindow -WindowId $Run.windowId
        Start-Sleep -Milliseconds 300
        $res = Invoke-Orca $full
    }
    return $res
}

# 실행 폴더의 run.json 을 읽는다
function Read-Run {
    param([Parameter(Mandatory)][string]$RunDir)
    $path = Join-Path $RunDir 'run.json'
    if (-not (Test-Path $path)) { throw "run.json 이 없다: $path — launch.ps1 이 만든 실행 폴더인가" }
    return Get-Content $path -Raw -Encoding UTF8 | ConvertFrom-Json
}

Add-Type -Namespace VerifyMoa -Name WinApi -MemberDefinition @'
[DllImport("user32.dll")] public static extern System.IntPtr SetThreadDpiAwarenessContext(System.IntPtr context);
[DllImport("user32.dll")] public static extern bool PrintWindow(System.IntPtr hwnd, System.IntPtr hdc, uint flags);
[DllImport("user32.dll")] public static extern bool GetWindowRect(System.IntPtr hwnd, out RECT rect);
[DllImport("user32.dll")] public static extern bool SetWindowPos(System.IntPtr hwnd, System.IntPtr after, int x, int y, int cx, int cy, uint flags);
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(System.IntPtr hwnd);
[DllImport("user32.dll")] public static extern bool ShowWindow(System.IntPtr hwnd, int cmd);
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, System.UIntPtr extra);
[DllImport("user32.dll")] public static extern void mouse_event(uint flags, int dx, int dy, uint data, System.UIntPtr extra);
public struct RECT { public int Left, Top, Right, Bottom; }
'@
[void][VerifyMoa.WinApi]::SetThreadDpiAwarenessContext([IntPtr](-4))

function Show-MainWindow {
    param([Parameter(Mandatory)][int64]$WindowId)
    $hwnd = [IntPtr]$WindowId
    [VerifyMoa.WinApi]::keybd_event(0x12, 0, 0, [UIntPtr]::Zero)
    [VerifyMoa.WinApi]::keybd_event(0x12, 0, 2, [UIntPtr]::Zero)
    [void][VerifyMoa.WinApi]::ShowWindow($hwnd, 9)
    [void][VerifyMoa.WinApi]::SetForegroundWindow($hwnd)
}

function Find-MainWindow {
    param([Parameter(Mandatory)][int]$ProcessId)
    $res = Invoke-Orca @('list-windows', '--app', "pid:$ProcessId")
    if (-not $res.ok) { return $null }
    return $res.result.windows | Where-Object { $_.title -and $_.width -gt 200 -and -not $_.isMinimized } | Select-Object -First 1
}
