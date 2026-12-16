param(
    [Parameter(Mandatory)][string]$RunDir,
    [int]$Steps = 60,
    [int]$StepPx = 8,
    [int]$StepMs = 16,
    [string]$WorstName = '',
    [string]$SnapName = '',
    [int]$Corner = 10
)
. (Join-Path $PSScriptRoot 'common.ps1')
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Drawing.Common, System.Drawing.Primitives -TypeDefinition @'
using System;
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
public static class GapCounter {
    [StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Rt, B; }
    [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int attr, out R r, int size);
    public static R Visible(IntPtr h) {
        R r; DwmGetWindowAttribute(h, 9, out r, Marshal.SizeOf(typeof(R))); return r;
    }
    public static int Magenta(Bitmap bmp, int corner, out int fx, out int fy) {
        fx = -1; fy = -1;
        var rect = new Rectangle(0, 0, bmp.Width, bmp.Height);
        var data = bmp.LockBits(rect, ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
        try {
            int count = 0;
            var row = new byte[data.Stride];
            for (int y = 0; y < data.Height; y++) {
                Marshal.Copy(data.Scan0 + y * data.Stride, row, 0, data.Stride);
                bool edgeRow = y < corner || y >= data.Height - corner;
                for (int x = 0; x < data.Width; x++) {
                    if (edgeRow && (x < corner || x >= data.Width - corner)) continue;
                    int i = x * 4;
                    if (row[i] > 230 && row[i + 1] < 30 && row[i + 2] > 230) { if (count == 0) { fx = x; fy = y; } count++; }
                }
            }
            return count;
        } finally { bmp.UnlockBits(data); }
    }
}
'@

$run = Read-Run -RunDir $RunDir
$hwnd = [IntPtr][int64]$run.windowId
$start = [GapCounter]::Visible($hwnd)

$back = New-Object System.Windows.Forms.Form
$back.FormBorderStyle = 'None'
$back.BackColor = [System.Drawing.Color]::FromArgb(255, 0, 255)
$back.StartPosition = 'Manual'
$back.ShowInTaskbar = $false
$back.Location = New-Object System.Drawing.Point(($start.L - 60), ($start.T - 60))
$back.Size = New-Object System.Drawing.Size((($start.Rt - $start.L) + 900), (($start.B - $start.T) + 600))
Show-MainWindow -WindowId $run.windowId
Start-Sleep -Milliseconds 300
$back.Show()
[System.Windows.Forms.Application]::DoEvents()
[void][VerifyMoa.WinApi]::SetWindowPos($back.Handle, $hwnd, 0, 0, 0, 0, 0x0013)
Start-Sleep -Milliseconds 500
$front = [GapCounter]::Visible($hwnd)
$probe = New-Object System.Drawing.Bitmap 1, 1
$pg = [System.Drawing.Graphics]::FromImage($probe)
$pg.CopyFromScreen([int](($front.L + $front.Rt) / 2), [int](($front.T + $front.B) / 2), 0, 0, $probe.Size)
$pg.Dispose()
$center = $probe.GetPixel(0, 0); $probe.Dispose()
if ($center.R -gt 230 -and $center.G -lt 30 -and $center.B -gt 230) {
    $back.Close()
    throw "배경 창이 MOA 를 덮었다 — Z 순서를 맞추지 못했다(측정 무효)"
}

$frames = 0; $hit = 0; $max = 0; $worst = $null; $at = @()
$minW = [int]::MaxValue; $maxW = 0
try {
    $outer = New-Object VerifyMoa.WinApi+RECT
    [void][VerifyMoa.WinApi]::GetWindowRect($hwnd, [ref]$outer)
    $x0 = $outer.Right - 4; $y0 = $outer.Bottom - 4
    [void][VerifyMoa.WinApi]::SetCursorPos($x0, $y0)
    [VerifyMoa.WinApi]::mouse_event(0x0001, 0, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 300
    [VerifyMoa.WinApi]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 150
    $half = [math]::Floor($Steps / 2)
    foreach ($step in 1..$Steps) {
        $d = if ($step -le $half) { -$StepPx * $step } else { -$StepPx * ($Steps - $step) }
        [void][VerifyMoa.WinApi]::SetCursorPos($x0 + $d, $y0 + [int]($d / 2))
        [VerifyMoa.WinApi]::mouse_event(0x0001, 0, 0, 0, [UIntPtr]::Zero)
        Start-Sleep -Milliseconds $StepMs
        $now = [GapCounter]::Visible($hwnd)
        $w = $now.Rt - $now.L; $h = $now.B - $now.T
        if ($w -le 0 -or $h -le 0) { continue }
        if ($w -lt $minW) { $minW = $w }
        if ($w -gt $maxW) { $maxW = $w }
        $bmp = New-Object System.Drawing.Bitmap $w, $h
        $g = [System.Drawing.Graphics]::FromImage($bmp)
        $g.CopyFromScreen($now.L, $now.T, 0, 0, $bmp.Size)
        $g.Dispose()
        $fx = 0; $fy = 0
        $count = [GapCounter]::Magenta($bmp, $Corner, [ref]$fx, [ref]$fy)
        if ($count -gt 0) { $at += "$fx,$fy/${w}x$h" }
        if ($SnapName -and $step -eq [math]::Floor($Steps / 4)) {
            $bmp.Save((Join-Path $run.evidenceDir "$SnapName.png"), [System.Drawing.Imaging.ImageFormat]::Png)
        }
        $frames++
        if ($count -gt 0) { $hit++ }
        if ($count -gt $max) {
            $max = $count
            if ($worst) { $worst.Dispose() }
            $worst = $bmp
        } else { $bmp.Dispose() }
    }
} finally {
    [VerifyMoa.WinApi]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
    $back.Close()
}
if ($worst -and $WorstName) {
    $worst.Save((Join-Path $run.evidenceDir "$WorstName.png"), [System.Drawing.Imaging.ImageFormat]::Png)
}
if ($worst) { $worst.Dispose() }
Write-Output "RESIZE_GAP frames=$frames magenta_frames=$hit max_magenta_px=$max width_min=$minW width_max=$maxW start_width=$($start.Rt - $start.L) corner=$Corner first_px=$($at -join ';')"
