# 검증 중인 MOA 창의 스크린샷을 증거 폴더에 이름 붙여 남긴다.
#
# 사용: pwsh -File shot.ps1 -RunDir <실행 폴더> -Name <증거 이름>
# 결과: evidence\<Name>.png 와 evidence\<Name>.json(창 위치·크기).
# 마지막 줄에 SHOT=<png 경로> 를 찍는다 — 다음 클릭 좌표는 이 그림의 픽셀(창 기준)로 읽는다.
param(
    [Parameter(Mandatory)][string]$RunDir,
    [Parameter(Mandatory)][string]$Name
)
. (Join-Path $PSScriptRoot 'common.ps1')
Add-Type -AssemblyName System.Drawing

$run = Read-Run -RunDir $RunDir
$window = Find-MainWindow -ProcessId $run.pid
if (-not $window) { throw "PID $($run.pid) 의 주 창을 찾지 못했다" }

$png = Join-Path $run.evidenceDir "$Name.png"
if (Test-Path $png) { throw "증거가 이미 있다: $png — 다른 -Name 을 준다" }
$bmp = [System.Drawing.Bitmap]::new([int]$window.width, [int]$window.height)
$g = [System.Drawing.Graphics]::FromImage($bmp)
try {
    $hdc = $g.GetHdc()
    try { $ok = [VerifyMoa.WinApi]::PrintWindow([IntPtr][int64]$window.platform.nativeWindowHandle, $hdc, 2) }
    finally { $g.ReleaseHdc($hdc) }
    if (-not $ok) { throw "PrintWindow 가 실패했다 (HWND $($window.platform.nativeWindowHandle))" }
    $bmp.Save($png, [System.Drawing.Imaging.ImageFormat]::Png)
} finally { $g.Dispose(); $bmp.Dispose() }

[ordered]@{
    name = $Name; takenAt = (Get-Date).ToString('o'); pid = $run.pid; windowId = $run.windowId
    x = $window.x; y = $window.y; width = $window.width; height = $window.height; title = $window.title
} | ConvertTo-Json | Set-Content (Join-Path $run.evidenceDir "$Name.json") -Encoding UTF8
Write-Output "SHOT=$png SIZE=$($window.width)x$($window.height) TITLE=$($window.title)"
