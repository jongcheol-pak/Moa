# 검증 중인 MOA 창의 스크린샷을 증거 폴더에 이름 붙여 남긴다.
#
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
$hwnd = [IntPtr][int64]$window.platform.nativeWindowHandle
$rect = New-Object VerifyMoa.WinApi+RECT
if (-not [VerifyMoa.WinApi]::GetWindowRect($hwnd, [ref]$rect)) { throw "GetWindowRect 가 실패했다 (HWND $hwnd)" }
$width = $rect.Right - $rect.Left
$height = $rect.Bottom - $rect.Top
$scale = [math]::Round($width / [double]$window.width, 3)
$bmp = [System.Drawing.Bitmap]::new($width, $height)
$g = [System.Drawing.Graphics]::FromImage($bmp)
try {
    $hdc = $g.GetHdc()
    try { $ok = [VerifyMoa.WinApi]::PrintWindow($hwnd, $hdc, 2) }
    finally { $g.ReleaseHdc($hdc) }
    if (-not $ok) { throw "PrintWindow 가 실패했다 (HWND $hwnd)" }
    $bmp.Save($png, [System.Drawing.Imaging.ImageFormat]::Png)
} finally { $g.Dispose(); $bmp.Dispose() }

[ordered]@{
    name = $Name; takenAt = (Get-Date).ToString('o'); pid = $run.pid; windowId = $run.windowId
    x = $rect.Left; y = $rect.Top; width = $width; height = $height; scale = $scale; title = $window.title
} | ConvertTo-Json | Set-Content (Join-Path $run.evidenceDir "$Name.json") -Encoding UTF8
Write-Output "SHOT=$png SIZE=${width}x$height SCALE=$scale TITLE=$($window.title)"
