param(
    [Parameter(Mandatory)][string]$RunDir,
    [Parameter(Mandatory)][int]$X,
    [Parameter(Mandatory)][int]$Y,
    [Parameter(Mandatory)][int]$Delta,
    [int]$Count = 1
)
. (Join-Path $PSScriptRoot 'common.ps1')

$run = Read-Run -RunDir $RunDir
$hwnd = [IntPtr][int64]$run.windowId
Show-MainWindow -WindowId $run.windowId
Start-Sleep -Milliseconds 200
$rect = New-Object VerifyMoa.WinApi+RECT
if (-not [VerifyMoa.WinApi]::GetWindowRect($hwnd, [ref]$rect)) { throw "GetWindowRect 가 실패했다 (HWND $hwnd)" }
[void][VerifyMoa.WinApi]::SetCursorPos($rect.Left + $X, $rect.Top + $Y)
$data = [BitConverter]::ToUInt32([BitConverter]::GetBytes([int]$Delta), 0)
[VerifyMoa.WinApi]::keybd_event(0x11, 0, 0, [UIntPtr]::Zero)
Start-Sleep -Milliseconds 100
try {
    foreach ($i in 1..$Count) {
        [VerifyMoa.WinApi]::mouse_event(0x0800, 0, 0, $data, [UIntPtr]::Zero)
        Start-Sleep -Milliseconds 200
    }
} finally {
    [VerifyMoa.WinApi]::keybd_event(0x11, 0, 2, [UIntPtr]::Zero)
}
Write-Output "CTRL_WHEEL at=$($rect.Left + $X),$($rect.Top + $Y) delta=$Delta count=$Count"
