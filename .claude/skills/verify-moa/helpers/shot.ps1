# 검증 중인 MOA 창의 스크린샷을 증거 폴더에 이름 붙여 남긴다.
param(
    [string]$RunDir,
    [string]$Name,
    [string]$Steps = '',
    [int]$WaitMs = 700,
    [string]$Crop = '',
    [string]$Baseline = '',
    [switch]$Help
)
$usage = @'
shot.ps1 — 조작 단계 묶음 → 앱 창 촬영 → (기준선이 있으면) 비교 → JSON 한 줄. 스크린샷 한 장 = 호출 한 번.

인자
  -RunDir <실행 폴더>   launch.ps1 의 RUN_DIR (필수)
  -Name <증거 이름>     evidence\<이름>.png·.json 으로 남는다. 이미 있으면 실패 (필수)
  -Steps '<JSON 배열>'  촬영 전에 차례로 보낼 조작. 생략하면 조작 없이 찍는다
      {"do":"click","x":120,"y":80}            [,"button":"right"] [,"count":2] [,"modifiers":"CmdOrCtrl"]
      {"do":"drag","fromX":680,"fromY":300,"toX":530,"toY":300}
      {"do":"hotkey","key":"CmdOrCtrl+A"}
      {"do":"type","text":"C:\\work"}
      {"do":"key","key":"Return"}
      {"do":"wait","ms":500}
  -WaitMs <ms>          마지막 조작 뒤 촬영까지 기다림 (기본 700, 조작이 없으면 기다리지 않는다)
  -Crop 'x,y,w,h'       통과 조건이 영역을 정했을 때만 — 창 기준 그 영역만 저장
  -Baseline <png>       같은 크기면 달라진 픽셀 수·비율을 낸다

예시
  pwsh -NoProfile -File shot.ps1 -RunDir $R -Name 03-ws-add -Steps '[{"do":"click","x":236,"y":52}]'

출력 (stdout 한 줄 JSON, 조작 하나라도 실패하면 exit 1 — 그래도 찍는다)
  {"ok":true,"name":..,"png":..,"width":..,"height":..,"scale":..,"title":..,
   "steps":[{"do":"click","ok":true,"error":null}],"compare":{"baseline":..,"sameSize":true,"diffPixels":..,"diffRatio":..}}
  SCALE 이 1 이 아니면 창이 다른 배율 모니터에 있다 — 좌표가 맞지 않으니 주 모니터로 되돌린다.
'@
if ($Help -or -not $RunDir -or -not $Name) { Write-Output $usage; if ($Help) { exit 0 } else { exit 2 } }

. (Join-Path $PSScriptRoot 'common.ps1')
Add-Type -AssemblyName System.Drawing
if (-not ('VerifyMoa.PixelDiff' -as [type])) {
    Add-Type -ReferencedAssemblies System.Drawing.Common, System.Drawing.Primitives -TypeDefinition @'
namespace VerifyMoa {
public static class PixelDiff {
    public static long Count(System.Drawing.Bitmap a, System.Drawing.Bitmap b) {
        var r = new System.Drawing.Rectangle(0, 0, a.Width, a.Height);
        var f = System.Drawing.Imaging.PixelFormat.Format32bppArgb;
        var da = a.LockBits(r, System.Drawing.Imaging.ImageLockMode.ReadOnly, f);
        var db = b.LockBits(r, System.Drawing.Imaging.ImageLockMode.ReadOnly, f);
        try {
            int n = a.Width * a.Height;
            var pa = new int[n]; var pb = new int[n];
            System.Runtime.InteropServices.Marshal.Copy(da.Scan0, pa, 0, n);
            System.Runtime.InteropServices.Marshal.Copy(db.Scan0, pb, 0, n);
            long diff = 0;
            for (int i = 0; i < n; i++) if (pa[i] != pb[i]) diff++;
            return diff;
        } finally { a.UnlockBits(da); b.UnlockBits(db); }
    }
}
}
'@
}

$run = Read-Run -RunDir $RunDir
$png = Join-Path $run.evidenceDir "$Name.png"
if (Test-Path $png) { throw "증거가 이미 있다: $png — 다른 -Name 을 준다" }

$stepResults = [System.Collections.Generic.List[object]]::new()
$failed = $false
if ($Steps) {
    foreach ($s in @($Steps | ConvertFrom-Json)) {
        if ($failed) { $stepResults.Add([ordered]@{ do = $s.do; ok = $false; error = 'skipped' }); continue }
        $args_ = switch ($s.do) {
            'click' {
                $a = @('click', '--x', "$($s.x)", '--y', "$($s.y)")
                if ($s.button) { $a += @('--mouse-button', $s.button) }
                if ($s.count) { $a += @('--click-count', "$($s.count)") }
                if ($s.modifiers) { $a += @('--modifiers', $s.modifiers) }
                , $a
            }
            'drag' { , @('drag', '--from-x', "$($s.fromX)", '--from-y', "$($s.fromY)", '--to-x', "$($s.toX)", '--to-y', "$($s.toY)") }
            'hotkey' { , @('hotkey', '--key', $s.key) }
            'type' { , @('type-text', '--text', $s.text) }
            'key' { , @('press-key', '--key', $s.key) }
            'wait' { Start-Sleep -Milliseconds ([int]$s.ms); $null }
            default { throw "모르는 단계 do=$($s.do) — click·drag·hotkey·type·key·wait 중 하나 (-Help)" }
        }
        if ($null -eq $args_) { $stepResults.Add([ordered]@{ do = $s.do; ok = $true; error = $null }); continue }
        $res = Invoke-MoaInput -Run $run -Arguments $args_
        $err = if ($res.ok) { $null } else { "$($res.error.code) $($res.error.message)" }
        $stepResults.Add([ordered]@{ do = $s.do; ok = [bool]$res.ok; error = $err })
        if (-not $res.ok) { $failed = $true }
    }
    Start-Sleep -Milliseconds $WaitMs
}

$window = Find-MainWindow -ProcessId $run.pid
if (-not $window) { throw "PID $($run.pid) 의 주 창을 찾지 못했다 — doctor.ps1 을 돌린다" }
$hwnd = [IntPtr][int64]$window.platform.nativeWindowHandle
$rect = New-Object VerifyMoa.WinApi+RECT
if (-not [VerifyMoa.WinApi]::GetWindowRect($hwnd, [ref]$rect)) { throw "GetWindowRect 가 실패했다 (HWND $hwnd)" }
$width = $rect.Right - $rect.Left
$height = $rect.Bottom - $rect.Top
$scale = [math]::Round($width / [double]$window.width, 3)
$bmp = [System.Drawing.Bitmap]::new($width, $height)
$g = [System.Drawing.Graphics]::FromImage($bmp)
$cropRect = $null
try {
    $hdc = $g.GetHdc()
    try { $ok = [VerifyMoa.WinApi]::PrintWindow($hwnd, $hdc, 2) }
    finally { $g.ReleaseHdc($hdc) }
    if (-not $ok) { throw "PrintWindow 가 실패했다 (HWND $hwnd)" }
    $out = $bmp
    if ($Crop) {
        $c = @($Crop -split ',' | ForEach-Object { [int]$_ })
        $cropRect = [System.Drawing.Rectangle]::Intersect([System.Drawing.Rectangle]::new($c[0], $c[1], $c[2], $c[3]), [System.Drawing.Rectangle]::new(0, 0, $width, $height))
        $out = $bmp.Clone($cropRect, $bmp.PixelFormat)
    }
    $out.Save($png, [System.Drawing.Imaging.ImageFormat]::Png)
    $savedW = $out.Width; $savedH = $out.Height
    if ($out -ne $bmp) { $out.Dispose() }
} finally { $g.Dispose(); $bmp.Dispose() }

$compare = $null
if ($Baseline) {
    $a = [System.Drawing.Bitmap]::new($png); $b = [System.Drawing.Bitmap]::new((Resolve-Path $Baseline).Path)
    try {
        if ($a.Width -eq $b.Width -and $a.Height -eq $b.Height) {
            $d = [VerifyMoa.PixelDiff]::Count($a, $b)
            $compare = [ordered]@{ baseline = $Baseline; sameSize = $true; diffPixels = $d; diffRatio = [math]::Round($d / [double]($a.Width * $a.Height), 5) }
        } else {
            $compare = [ordered]@{ baseline = $Baseline; sameSize = $false; diffPixels = $null; diffRatio = $null }
        }
    } finally { $a.Dispose(); $b.Dispose() }
}

$result = [ordered]@{
    ok = -not $failed; name = $Name; png = $png; width = $savedW; height = $savedH; scale = $scale; title = $window.title
    takenAt = (Get-Date).ToString('o'); pid = $run.pid; windowId = $run.windowId; x = $rect.Left; y = $rect.Top
    crop = if ($cropRect) { "$($cropRect.X),$($cropRect.Y),$($cropRect.Width),$($cropRect.Height)" } else { $null }
    steps = $stepResults; compare = $compare
}
$result | ConvertTo-Json -Depth 5 | Set-Content (Join-Path $run.evidenceDir "$Name.json") -Encoding UTF8
Write-Output ($result | ConvertTo-Json -Depth 5 -Compress)
if ($failed) { exit 1 }
