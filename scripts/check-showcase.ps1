$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class ShowcaseTest {
    [StructLayout(LayoutKind.Sequential)]
    public struct Rect { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out Rect r);
    [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h, int attr, out Rect r, int size);
    [DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
}
'@
[void][ShowcaseTest]::SetProcessDPIAware()
$folder = New-Item -ItemType Directory -Force previews
function Save-ShowcaseFrame {
    param([IntPtr]$Handle, [string]$Name)
    $rect = New-Object ShowcaseTest+Rect
    if ([ShowcaseTest]::DwmGetWindowAttribute($Handle, 9, [ref]$rect, 16) -ne 0) {
        if (![ShowcaseTest]::GetWindowRect($Handle, [ref]$rect)) { throw 'No bounds' }
    }
    $width = $rect.Right - $rect.Left
    $height = $rect.Bottom - $rect.Top
    $bitmap = New-Object System.Drawing.Bitmap($width, $height)
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    try {
        $graphics.CopyFromScreen($rect.Left, $rect.Top, 0, 0, $bitmap.Size)
        $bitmap.Save((Join-Path $folder.FullName "$Name.png"), [Drawing.Imaging.ImageFormat]::Png)
        $sum = 0.0
        $count = 0
        for ($x = 260; $x -lt $width - 30; $x += 12) {
            for ($y = 100; $y -lt $height - 50; $y += 12) {
                $sum += $bitmap.GetPixel($x, $y).GetBrightness()
                $count++
            }
        }
        return $sum / $count
    } finally {
        $graphics.Dispose()
        $bitmap.Dispose()
    }
}
function Send-ShowcaseKey([byte]$Key) {
    if ([ShowcaseTest]::GetForegroundWindow() -ne $handle) { throw 'Showcase lost focus' }
    [ShowcaseTest]::keybd_event($Key, 0, 0, [UIntPtr]::Zero)
    try { Start-Sleep -Milliseconds 70 } finally {
        [ShowcaseTest]::keybd_event($Key, 0, 2, [UIntPtr]::Zero)
    }
    Start-Sleep -Milliseconds 500
}
$process = Start-Process 'target/debug/examples/showcase.exe' -PassThru
try {
    for ($i = 0; $i -lt 150; $i++) {
        $process.Refresh()
        if ($process.HasExited) { throw "Early exit: $($process.ExitCode)" }
        $handle = $process.MainWindowHandle
        if ($handle -ne [IntPtr]::Zero) { break }
        Start-Sleep -Milliseconds 100
    }
    if ($handle -eq [IntPtr]::Zero) { throw 'Showcase window did not appear' }
    [void][ShowcaseTest]::SetForegroundWindow($handle)
    Start-Sleep -Seconds 2
    $dark = Save-ShowcaseFrame $handle 'dark'
    if ([ShowcaseTest]::GetForegroundWindow() -ne $handle) { throw 'Showcase is not focused' }
    Send-ShowcaseKey 9  # Tab
    $null = Save-ShowcaseFrame $handle 'focus'
    Send-ShowcaseKey 13 # Enter
    Start-Sleep -Seconds 1
    $light = Save-ShowcaseFrame $handle 'light'
    if ($dark -gt 0.4 -or $light -lt 0.6) { throw "Expected a theme change: $dark to $light" }
    Send-ShowcaseKey 32 # Space
    $again = Save-ShowcaseFrame $handle 'restored'
    if ($again -gt 0.4) { throw 'Space did not restore the dark theme' }
    if (!$process.CloseMainWindow() -or !$process.WaitForExit(5000)) { throw 'Close failed' }
} finally {
    if (!$process.HasExited) { $process.Kill() }
    $process.Dispose()
}
