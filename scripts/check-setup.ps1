# Packs a sample application with native-setup, then installs, updates and removes it.
# On a physical Windows 11 desktop, -VerifyRenderedCorners instead captures and
# closes the sample confirmation without installing. Build the same fixtures as CI.
param([switch]$VerifyRenderedCorners)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class SetupTest {
    [StructLayout(LayoutKind.Sequential)]
    public struct Rect { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out Rect r);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
    [StructLayout(LayoutKind.Sequential)]
    struct Contrast { public uint Size, Flags; public IntPtr Scheme; }
    [DllImport("user32.dll", EntryPoint = "SystemParametersInfoW")]
    static extern bool ReadContrast(uint action, uint size, ref Contrast value, uint flags);
    public static bool HighContrast() {
        var c = new Contrast { Size = (uint)Marshal.SizeOf(typeof(Contrast)) };
        return !ReadContrast(66, c.Size, ref c, 0) || (c.Flags & 1) != 0;
    }
    [DllImport("dwmapi.dll", EntryPoint = "DwmGetWindowAttribute")]
    public static extern int ReadDwmInt(IntPtr h, uint attr, out int value, uint size);
    [DllImport("dwmapi.dll", EntryPoint = "DwmGetWindowAttribute")]
    public static extern int ReadDwmFrame(IntPtr h, uint attr, out Rect bounds, uint size);
    [DllImport("user32.dll")] public static extern bool RedrawWindow(IntPtr h, IntPtr rect, IntPtr region, uint flags);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr LoadLibraryExW(string file, IntPtr reserved, uint flags);
    [DllImport("kernel32.dll")] public static extern IntPtr FindResourceW(IntPtr module, IntPtr name, IntPtr type);
    [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr h, int id);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageTimeout(
        IntPtr h, uint msg, IntPtr wp, IntPtr lp, uint flags, uint timeout, out IntPtr result);
    public static void Click(IntPtr hwnd) {
        IntPtr result;
        if (hwnd == IntPtr.Zero || !IsWindowVisible(hwnd) ||
            SendMessageTimeout(hwnd, 0x00F5, IntPtr.Zero, IntPtr.Zero, 2, 4000, out result) == IntPtr.Zero)
            throw new InvalidOperationException("The visible button did not respond to BM_CLICK");
    }
    public static int Check(IntPtr hwnd) {
        IntPtr result;
        if (hwnd == IntPtr.Zero ||
            SendMessageTimeout(hwnd, 0x00F0, IntPtr.Zero, IntPtr.Zero, 2, 4000, out result) == IntPtr.Zero)
            throw new InvalidOperationException("The checkbox did not respond to BM_GETCHECK");
        return result.ToInt32();
    }
    public static string Text(IntPtr hwnd) {
        if (hwnd == IntPtr.Zero) throw new InvalidOperationException("Missing native control");
        IntPtr result, memory = Marshal.AllocHGlobal(4096);
        try {
            if (SendMessageTimeout(hwnd, 0x000D, (IntPtr)2048, memory, 2, 4000, out result) == IntPtr.Zero)
                throw new InvalidOperationException("The control did not respond to WM_GETTEXT");
            return Marshal.PtrToStringUni(memory, result.ToInt32());
        } finally { Marshal.FreeHGlobal(memory); }
    }
    // The icon group 1 is the one Windows shows for the file and the window.
    public static bool HasIcon(string file) {
        IntPtr module = LoadLibraryExW(file, IntPtr.Zero, 2);
        return module != IntPtr.Zero && FindResourceW(module, (IntPtr)1, (IntPtr)14) != IntPtr.Zero;
    }
}
'@
[void][SetupTest]::SetProcessDPIAware()
$previews = New-Item -ItemType Directory -Force previews
$tempRoot = if ($env:RUNNER_TEMP) { $env:RUNNER_TEMP } else { [IO.Path]::GetTempPath() }
$work = New-Item -ItemType Directory -Force (Join-Path $tempRoot 'native-setup-check')
$tool = Resolve-Path 'target/debug/native-setup.exe'
if (![SetupTest]::HasIcon($tool.Path)) { throw 'native-setup.exe carries no icon' }
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\native.SetupCheck'
$target = Join-Path $env:LOCALAPPDATA 'Programs\native\Setup Check'
$sendTo = Join-Path $env:APPDATA 'Microsoft\Windows\SendTo\Проверка установки.lnk'
$menu = 'HKCU:\Software\Classes\Directory\Background\shell\native.SetupCheck'
$link = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\native.\Проверка установки.lnk'

function New-Setup([string]$Version, [string[]]$Extra, [string]$Id = 'native.setupcheck', [switch]$UnregisterFixture) {
    $payload = Join-Path $work "payload-$Version"
    New-Item -ItemType Directory -Force (Join-Path $payload 'licenses') | Out-Null
    $app = if ($UnregisterFixture) { 'target/debug/examples/unregister_fixture.exe' } else { 'target/debug/examples/template.exe' }
    Copy-Item $app (Join-Path $payload 'Sample.exe')
    Set-Content (Join-Path $payload 'settings.txt') $Version
    foreach ($name in $Extra) { Set-Content (Join-Path $payload $name) $Version }
    $manifest = Join-Path $work "manifest-$Id-$Version.json"
    $recipe = @{
        id = $Id; name = 'Проверка'; version = $Version
        summary = 'Пример приложения для проверки установщика native.'
        exe = 'Sample.exe'; dir = 'native\Setup Check'; arp = 'native.SetupCheck'
        display = 'Проверка установки'
        keep = @('settings.txt'); aumid = 'native.SetupCheck'
        registry = @(@{ key = 'Software\Classes\Directory\Background\shell\native.SetupCheck\command'; value = '"{app}\Sample.exe" "%V"' })
        keys = @('Software\Classes\Directory\Background\shell\native.SetupCheck')
        links = @(@{ place = 'send_to'; name = 'Проверка установки'; arguments = '--send-to' })
    }
    if ($UnregisterFixture) {
        $recipe.unregister = @('--unregister-sample')
        $recipe.commands = @(@{ run = @('--register-sample'); undo = @('--undo-sample') })
    }
    $json = $recipe | ConvertTo-Json -Depth 4
    [IO.File]::WriteAllText($manifest, $json, (New-Object Text.UTF8Encoding $false))
    $out = Join-Path $work "Check-Setup-$Id-$Version.exe"
    & $tool pack --manifest $manifest --payload $payload --out $out --level 1 | Out-Host
    Write-Host "Packed $out"
    if ($LASTEXITCODE) { throw "pack failed: $LASTEXITCODE" }
    $out
}
function Invoke-Wait([string]$File, [string[]]$Arguments, [int]$ExpectedExit = 0) {
    # -Wait would also wait for the application that the setup starts again.
    $p = Start-Process $File -ArgumentList $Arguments -PassThru
    $null = $p.Handle
    if (!$p.WaitForExit(120000)) { $p.Kill(); throw "$File $Arguments did not finish" }
    if ($p.ExitCode -ne $ExpectedExit) { throw "$File $Arguments exited with $($p.ExitCode) (expected $ExpectedExit)" }
}
function Wait-For([scriptblock]$Condition, [string]$Failure, [int]$Attempts = 140) {
    for ($i = 0; $i -lt $Attempts; $i++) {
        if (& $Condition) { return }
        Start-Sleep -Milliseconds 100
    }
    throw $Failure
}
function Open-Window([string]$File, [string]$Relay) {
    $launcher = Start-Process $File -PassThru
    try {
        $process = $launcher
        if ($Relay) {
            # The uninstaller continues from a copy named after its parent's PID.
            $processIdName = "native-uninstall-$($launcher.Id)"
            Wait-For { Get-Process -Name $processIdName -ErrorAction SilentlyContinue } 'No uninstaller copy'
            $process = Get-Process -Name $processIdName
        }
        Wait-For {
            $process.Refresh()
            if ($process.HasExited) { throw "Early exit: $($process.ExitCode)" }
            $process.MainWindowHandle -ne [IntPtr]::Zero
        } 'The setup window did not open'
        if ($process.MainWindowTitle -notlike 'native. / *Проверка') { throw "Title: $($process.MainWindowTitle)" }
        [void][SetupTest]::SetForegroundWindow($process.MainWindowHandle)
        $process
    } catch {
        if (!$launcher.HasExited) { Stop-Process -Id $launcher.Id -Force }
        if ($process.Id -ne $launcher.Id -and !$process.HasExited) { Stop-Process -Id $process.Id -Force }
        throw
    }
}
function Assert-PaintedText($Window, [Drawing.Bitmap]$Bitmap, [SetupTest+Rect]$Crop, [int]$Id, [string]$Expected) {
    $control = [SetupTest]::GetDlgItem($Window, $Id)
    if (![SetupTest]::IsWindowVisible($control)) { throw "Text control $Id is hidden: '$Expected'" }
    $actual = [SetupTest]::Text($control)
    if (!$actual -or $actual -cne $Expected) { throw "Text control $Id reads '$actual', expected '$Expected'" }
    $bounds = New-Object SetupTest+Rect
    if (![SetupTest]::GetWindowRect($control, [ref]$bounds)) { throw "No bounds for text control $Id" }
    $x1 = $bounds.Left - $Crop.Left
    $y1 = $bounds.Top - $Crop.Top
    $x2 = $bounds.Right - $Crop.Left
    $y2 = $bounds.Bottom - $Crop.Top
    if ($x1 -lt 0 -or $y1 -lt 0 -or $x2 -gt $Bitmap.Width -or $y2 -gt $Bitmap.Height -or
        $x2 - $x1 -lt 4 -or $y2 - $y1 -lt 4) { throw "Text control $Id is outside the visible screenshot" }

    # Actual compositor pixels in this HWND only. WM_GETTEXT by itself can
    # read a hidden child and did not catch the all-white V3 header. Contrast
    # against the control's paper works also on dark and high-contrast themes.
    $paper = $Bitmap.GetPixel($x2 - 2, $y2 - 2)
    $ink = 0
    $inkRows = 0
    for ($y = $y1 + 1; $y -lt $y2 - 1; $y++) {
        $rowInk = 0
        for ($x = $x1 + 1; $x -lt $x2 - 1; $x++) {
            $c = $Bitmap.GetPixel($x, $y)
            if (([Math]::Abs($c.R - $paper.R) + [Math]::Abs($c.G - $paper.G) + [Math]::Abs($c.B - $paper.B)) -ge 96) {
                $rowInk++
            }
        }
        if ($rowInk) { $inkRows++; $ink += $rowInk }
        if ($ink -ge 12 -and $inkRows -ge 3) { return $bounds }
    }
    throw "Text control $Id contains '$Expected' but no visible ink: $ink pixels in $inkRows rows"
}
function Assert-CornerPreference([IntPtr]$Window) {
    $hc = [SetupTest]::HighContrast()
    foreach ($case in @(@(33, $(if($hc){0}else{2}), 'corner'), @(34, $(if($hc){-1}else{-2}), 'border'))) {
        [int]$value = 0
        $hr = [SetupTest]::ReadDwmInt($Window, [uint32]$case[0], [ref]$value, 4)
        if ($hr -eq 0) {
            if ($value -ne $case[1]) { throw "DWM $($case[2]) $value; expected $($case[1]), HC=$hc." }
            Write-Host "DWM attribute $($case[2])=$value (high contrast=$hc); this does not prove rendered corners."
        } elseif (($case[0] -eq 34 -or !$VerifyRenderedCorners) -and $hr -eq -2147024809) {
            # Some DWM implementations accept a border SET but do not expose its GET.
            Write-Host "DWM attribute $($case[2]) unavailable (E_INVALIDARG); not verified."
        } else {
            throw ('Could not read the DWM {0} attribute (HRESULT 0x{1:X8}).' -f $case[2], $hr)
        }
    }
}
function Save-Capture($Process, [string]$Name, [string]$ExpectedHeading, [string]$ExpectedVersion) {
    $handle = $Process.MainWindowHandle
    [void][SetupTest]::SetForegroundWindow($handle)
    # Force paint on the real HWND and every child before sampling the desktop.
    [void][SetupTest]::RedrawWindow($handle, [IntPtr]::Zero, [IntPtr]::Zero, 0x181)
    $rect = New-Object SetupTest+Rect
    if (![SetupTest]::GetWindowRect($handle, [ref]$rect)) { throw 'No bounds' }
    $bitmap = New-Object System.Drawing.Bitmap(($rect.Right - $rect.Left), ($rect.Bottom - $rect.Top))
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    try {
        $graphics.CopyFromScreen($rect.Left, $rect.Top, 0, 0, $bitmap.Size)
        # Keep the failing image as well as successful stages for CI review.
        $bitmap.Save((Join-Path $previews.FullName "$Name.png"), [Drawing.Imaging.ImageFormat]::Png)
        Assert-CornerPreference $handle
        $metadata = [ordered]@{
            '111' = $ExpectedHeading
            '120' = 'Издатель'
            '123' = 'native. (подпись не проверена)'
            '124' = 'Версия'
            '121' = $ExpectedVersion
            '125' = 'Источник'
            '126' = 'Локальный файл (.exe)'
        }
        foreach ($item in $metadata.GetEnumerator()) {
            $null = Assert-PaintedText $handle $bitmap $rect ([int]$item.Key) $item.Value
        }
        $detail = Assert-PaintedText $handle $bitmap $rect 112 (Text-Of $Process 112)
        $note = Text-Of $Process 113
        if ($note) {
            $subdetail = Assert-PaintedText $handle $bitmap $rect 113 $note
            if ($detail.Bottom -gt $subdetail.Top) { throw 'Detail and note overlap on-screen' }
        }
        Write-Host "${Name}: heading, details, publisher, version and source visibly rendered at $([SetupTest]::GetDpiForWindow($handle)) DPI."
    } finally { $graphics.Dispose(); $bitmap.Dispose() }
}

function Assert-RoundedShape([int]$Width, [int]$Height, [int]$Inset, [scriptblock]$ReadPixel) {
    # A magenta backing remains unmistakable even through the compositor's shadow.
    $backing = { param($color) ($color.R - $color.G -gt 40) -and ($color.B - $color.G -gt 35) }
    $right = $Width - 1
    $bottom = $Height - 1
    $missing = @()
    foreach ($corner in @(@(0, 0, 1, 1), @($right, 0, -1, 1), @(0, $bottom, 1, -1), @($right, $bottom, -1, -1))) {
        $x, $y, $dx, $dy = $corner
        if (!(& $backing (& $ReadPixel ($x - 3*$dx) ($y - 3*$dy)))) { throw 'The test backing was not visible outside the frame.' }
        $cut = 0
        foreach ($pt in @(@(0,0), @(1,0), @(0,1), @(1,1))) {
            if (& $backing (& $ReadPixel ($x + $pt[0]*$dx) ($y + $pt[1]*$dy))) { $cut++ }
        }
        $insideA = !(& $backing (& $ReadPixel ($x + $Inset*$dx) ($y + 1*$dy)))
        $insideB = !(& $backing (& $ReadPixel ($x + 1*$dx) ($y + $Inset*$dy)))
        Write-Host "DWM corner ($x,$y): backing=$cut/4, inside-extension=$insideA/$insideB."
        if ($cut -lt 2 -or !$insideA -or !$insideB) { $missing += "($x,$y)" }
    }
    if ($missing.Count) {
        throw "Expected a bounded rounded cutout at DWM frame corner $($missing -join ', '); this is not proved in a VM."
    }
}
function Assert-RenderedCorners($Process) {
    $h = $Process.MainWindowHandle
    $frame = New-Object SetupTest+Rect
    if ([SetupTest]::ReadDwmFrame($h, 9, [ref]$frame, 16) -ne 0) { throw 'No physical DWM frame bounds.' }
    $w = $frame.Right - $frame.Left
    $height = $frame.Bottom - $frame.Top
    if ($w -lt 100 -or $height -lt 100) { throw 'Invalid installer frame bounds.' }
    $inset = [int][Math]::Ceiling(8 * [SetupTest]::GetDpiForWindow($h) / 96.0)
    $margin = 6
    $pixels = New-Object Drawing.Bitmap(($w + 2*$margin), ($height + 2*$margin))
    $dc = [Drawing.Graphics]::FromImage($pixels)
    try {
        $dc.CopyFromScreen(($frame.Left - $margin), ($frame.Top - $margin), 0, 0, $pixels.Size)
        $pixels.Save((Join-Path $previews.FullName 'setup-physical-dwm-corners.png'), [Drawing.Imaging.ImageFormat]::Png)
        $topEdge = $pixels.GetPixel([int]($w / 2) + $margin, $margin)
        $topInterior = $pixels.GetPixel([int]($w / 2) + $margin, $margin + 1)
        Write-Host "Raw screen crop: frame $w x $height, top edge=$topEdge, just inside=$topInterior."
        Assert-RoundedShape $w $height $inset { param($x, $y) $pixels.GetPixel($x + $margin, $y + $margin) }
        Write-Host "Rendered frame cutouts verified on all four corners at $([SetupTest]::GetDpiForWindow($h)) DPI."
    } finally { $dc.Dispose(); $pixels.Dispose() }
}
function Text-Of($Process, [int]$Control) {
    [SetupTest]::Text([SetupTest]::GetDlgItem($Process.MainWindowHandle, $Control))
}
function Click-Control($Process, [int]$Control) {
    [void][SetupTest]::SetForegroundWindow($Process.MainWindowHandle)
    [SetupTest]::Click([SetupTest]::GetDlgItem($Process.MainWindowHandle, $Control))
}
function Close-Cleanly($Process, [int]$ExpectedExit = 0) {
    $null = $Process.Handle
    Click-Control $Process 2
    if (!$Process.WaitForExit(6000)) { throw 'Cancel/Close did not close the window' }
    if ($Process.ExitCode -ne $ExpectedExit) { throw "Unexpected exit $($Process.ExitCode)" }
}
function Save-Window([string]$File, [string]$Name, [string]$Heading, [string]$Version, [string]$Relay) {
    $process = Open-Window $File $Relay
    try {
        Start-Sleep -Milliseconds 350
        Save-Capture $process $Name $Heading $Version
        Close-Cleanly $process
    } finally {
        if (!$process.HasExited) { Stop-Process -Id $process.Id -Force }
    }
}

$first = New-Setup '1.0.0' @('old.txt', 'licenses\a.txt')
if ($VerifyRenderedCorners) {
    $paper = New-Object System.Windows.Forms.Form
    $sample = $null
    try {
        $paper.ShowInTaskbar = $false
        $paper.FormBorderStyle = 'None'
        $paper.StartPosition = 'Manual'
        $paper.Bounds = [Windows.Forms.Screen]::FromPoint([Windows.Forms.Cursor]::Position).Bounds
        $paper.BackColor = [Drawing.Color]::FromArgb(246, 30, 192)
        $paper.Show()
        [Windows.Forms.Application]::DoEvents()
        $sample = Open-Window $first
        Start-Sleep -Milliseconds 350
        Save-Capture $sample 'setup-physical-window' 'Установить Проверка?' '1.0.0'
        Assert-RenderedCorners $sample
        Close-Cleanly $sample
    } finally {
        if ($sample -and !$sample.HasExited) { Stop-Process -Id $sample.Id -Force }
        $paper.Dispose()
    }
    return
}
$second = New-Setup '1.1.0' @('licenses\a.txt', 'new.txt')
$third = New-Setup '1.2.0' @('licenses\a.txt', 'new.txt')

Save-Window $first 'setup-install' 'Установить Проверка?' '1.0.0'
if (Test-Path $key) { throw 'Opening/cancelling the window must not install anything' }
# An application that native. Design has a sign for shows the bare glyph.
Save-Window (New-Setup '1.0.0' @() 'native.flow') 'setup-sign' 'Установить Проверка?' '1.0.0'

# A real disk failure before extraction, followed by a retry in the SAME EXE/window.
# Preserve the temp fixture and the installer version; only remove its blocking file.
New-Item -ItemType Directory -Force (Split-Path $target) | Out-Null
Set-Content -LiteralPath $target -Value 'blocking file'
$interactive = Open-Window $first
try {
    if ((Text-Of $interactive 111) -ne 'Установить Проверка?') { throw 'Wrong initial title' }
    if ([SetupTest]::Check([SetupTest]::GetDlgItem($interactive.MainWindowHandle, 101))) { throw 'Launch must be unchecked on fresh install' }
    Click-Control $interactive 1
    Wait-For { (Text-Of $interactive 1) -eq 'Повторить' } 'Actual install failure was not presented with Retry'
    if ((Text-Of $interactive 111) -ne 'Не удалось установить') { throw 'Failure was not presented as failure' }
    if (Test-Path $key) { throw 'A failed install was registered' }
    Save-Capture $interactive 'setup-failure' 'Не удалось установить' '1.0.0'
    Remove-Item -LiteralPath $target
    Click-Control $interactive 1
    Wait-For { (Text-Of $interactive 111) -eq 'Готово' } 'Retry did not finish'
    if ((Get-ItemProperty $key).DisplayVersion -ne '1.0.0') { throw 'Retry did not really install 1.0.0' }
    if (Get-Process Sample -ErrorAction SilentlyContinue) { throw 'Installer opened app without consent' }
    Save-Capture $interactive 'setup-done' 'Готово' '1.0.0'
    Close-Cleanly $interactive
} finally {
    if (!$interactive.HasExited) { Stop-Process -Id $interactive.Id -Force }
    if (Test-Path -LiteralPath $target -PathType Leaf) { Remove-Item -LiteralPath $target }
}

Write-Host 'Checking unchanged /silent install path'
Invoke-Wait $first @('/silent')
if ((Get-ItemProperty $key).DisplayVersion -ne '1.0.0') { throw 'Version 1.0.0 is not registered' }
if ((Get-ItemProperty $key).DisplayName -ne 'Проверка установки') { throw 'Display name lost its Cyrillic text' }
foreach ($name in 'Sample.exe', 'old.txt', 'licenses\a.txt', 'Uninstall.exe') {
    if (!(Test-Path (Join-Path $target $name))) { throw "Missing $name" }
}
if (!(Test-Path -LiteralPath $link)) { throw 'No Start menu link' }
if (!(Test-Path -LiteralPath $sendTo)) { throw 'No Send to link' }
if ((Get-ItemProperty "$menu\command").'(default)' -ne "`"$target\Sample.exe`" `"%V`"") { throw 'The folder menu command is not registered' }
Set-Content (Join-Path $target 'user.txt') 'mine'
if ((Get-Content (Join-Path $target 'settings.txt')) -ne '1.0.0') { throw 'The first settings were not installed' }
Set-Content (Join-Path $target 'settings.txt') 'changed'

# Lock the actual removal EXE as an ordinary reader without delete sharing. Setup
# can read its prior manifest, but cannot publish the last file of the new payload.
# Verify the old bytes (including a removed file), registration and both user files.
$oldHashes = @{}
foreach ($name in 'Sample.exe','licenses\a.txt','old.txt','Uninstall.exe','settings.txt','user.txt') {
    $oldHashes[$name] = (Get-FileHash -LiteralPath (Join-Path $target $name)).Hash
}
$oldLink = (Get-FileHash -LiteralPath $link).Hash
$lock = [IO.File]::Open((Join-Path $target 'Uninstall.exe'), 'Open', 'Read', 'Read')
try { Invoke-Wait $second @('/silent') 1 } finally { $lock.Dispose() }
foreach ($name in $oldHashes.Keys) {
    if ((Get-FileHash -LiteralPath (Join-Path $target $name)).Hash -ne $oldHashes[$name]) {
        throw "Failed update changed the old installation: $name"
    }
}
if ((Get-ItemProperty $key).DisplayVersion -ne '1.0.0' -or
    (Test-Path -LiteralPath (Join-Path $target 'new.txt')) -or
    (Test-Path -LiteralPath (Join-Path $target '.native-update-work')) -or
    (Get-FileHash -LiteralPath $link).Hash -ne $oldLink) {
    throw 'Failed update changed registration, link or installed footprint'
}
Write-Host 'Locked-last-file rollback passed; retrying the exact same setup'

# Update while the application is running: the setup closes it and starts it again.
$running = Start-Process (Join-Path $target 'Sample.exe') -PassThru
Start-Sleep -Seconds 3
Save-Window $second 'setup-update' 'Обновить Проверка?' '1.0.0 → 1.1.0'
Write-Host 'Updating to 1.1.0'
Invoke-Wait $second @('/silent')
if (!$running.WaitForExit(1000)) { throw 'The running application was not closed' }
if ((Get-ItemProperty $key).DisplayVersion -ne '1.1.0') { throw 'Version 1.1.0 is not registered' }
if (Test-Path (Join-Path $target 'old.txt')) { throw 'A file of the earlier version stayed' }
if ((Get-Content (Join-Path $target 'new.txt')) -ne '1.1.0') { throw 'new.txt is missing' }
if ((Get-Content (Join-Path $target 'settings.txt')) -ne 'changed') { throw 'The update replaced the settings of the user' }
if (Test-Path (Join-Path $target '.native-setup')) { throw 'The staging folder stayed' }
Start-Sleep -Seconds 2
$again = Get-Process Sample -ErrorAction SilentlyContinue
if (!$again) { throw 'The application was not started again after the update' }
$again | Stop-Process -Force
Start-Sleep -Seconds 1

# The interactive update uses the installed version, preserves settings, and opens
# an application only after checking the actual standard Windows checkbox.
$up = Open-Window $third
try {
    if ((Text-Of $up 121) -ne '1.1.0 → 1.2.0') { throw 'Wrong version transition in setup' }
    if ((Text-Of $up 1) -ne 'Обновить') { throw 'Wrong update action' }
    $checkbox = [SetupTest]::GetDlgItem($up.MainWindowHandle, 101)
    if ([SetupTest]::Check($checkbox)) { throw 'Launch must be unchecked on update' }
    Click-Control $up 101
    if ([SetupTest]::Check($checkbox) -ne 1) { throw 'Standard checkbox did not change' }
    $null = $up.Handle
    Click-Control $up 1
    if (!$up.WaitForExit(25000) -or $up.ExitCode) { throw 'Interactive update did not finish' }
    Wait-For { Get-Process Sample -ErrorAction SilentlyContinue } 'App was not opened after opting in'
    if ((Get-ItemProperty $key).DisplayVersion -ne '1.2.0') { throw 'Interactive update did not register 1.2.0' }
    if ((Get-Content (Join-Path $target 'settings.txt')) -ne 'changed') { throw 'Interactive update reset retained settings' }
} finally {
    if (!$up.HasExited) { Stop-Process -Id $up.Id -Force }
    Get-Process Sample -ErrorAction SilentlyContinue | Stop-Process -Force
}

Save-Window (Join-Path $target 'Uninstall.exe') 'setup-uninstall' 'Удалить Проверка?' '1.2.0' 'native-uninstall-*'
Start-Sleep -Seconds 1
if (!(Test-Path $key)) { throw 'Opening the uninstall window must not remove anything' }

Write-Host 'Removing'
Invoke-Wait (Join-Path $target 'Uninstall.exe') @('/silent')
if (Test-Path $key) { throw 'The registration stayed after removal' }
$own = Join-Path $target 'Uninstall.exe'
for ($i = 0; $i -lt 50 -and (Test-Path $own); $i++) { Start-Sleep -Milliseconds 200 }
foreach ($name in 'Sample.exe', 'new.txt', 'licenses', 'Uninstall.exe') {
    if (Test-Path (Join-Path $target $name)) { throw "$name stayed after removal" }
}
if ((Get-Content (Join-Path $target 'user.txt')) -ne 'mine') { throw 'A file of the user was deleted' }
if ((Get-Content (Join-Path $target 'settings.txt')) -ne 'changed') { throw 'The settings of the user were deleted' }
if (Test-Path -LiteralPath $link) { throw 'The Start menu link stayed' }
if (Test-Path -LiteralPath $sendTo) { throw 'The Send to link stayed' }
if (Test-Path $menu) { throw 'The folder menu command stayed' }

# Real payload command returns 42 until a fixture file allows it to finish. Both
# quiet and visible uninstall must leave the installation intact and not start undo.
Write-Host 'Checking that failed unregister retains the installed application'
$gated = New-Setup '1.3.0' @('guarded.txt', 'licenses\a.txt') -UnregisterFixture
Invoke-Wait $gated @('/silent')
$sample = Join-Path $target 'Sample.exe'
$permit = Join-Path $target 'allow-unregister'
$trace = Join-Path $target 'uninstall-actions.txt'
$protected = @($sample, $own, $link, $sendTo, (Join-Path $target 'guarded.txt'), (Join-Path $target 'licenses\a.txt'))
$hashes = @(foreach ($path in $protected) { (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash })
function Assert-Retained {
    for ($i = 0; $i -lt $protected.Count; $i++) {
        if (!(Test-Path -LiteralPath $protected[$i] -PathType Leaf) -or
            (Get-FileHash -LiteralPath $protected[$i] -Algorithm SHA256).Hash -cne $hashes[$i]) {
            throw "Failed unregister removed or changed $($protected[$i])"
        }
    }
    if ((Get-ItemProperty $key).DisplayVersion -cne '1.3.0' -or
        (Get-ItemProperty "$menu\command").'(default)' -cne "`"$target\Sample.exe`" `"%V`"") {
        throw 'Failed unregister changed the Installed apps entry or SDK-owned menu registration'
    }
}
Rename-Item -LiteralPath $sample -NewName 'Sample.fixture'
try {
    Invoke-Wait $own @('/silent') 1
} finally {
    Rename-Item -LiteralPath (Join-Path $target 'Sample.fixture') -NewName 'Sample.exe'
}
if (Test-Path -LiteralPath $trace) { throw 'A hook ran while its executable was missing' }
Assert-Retained
Invoke-Wait $own @('/silent') 1
Assert-Retained
if ((Get-Content -LiteralPath $trace) -join ',' -cne 'unregister') { throw 'Quiet uninstall did not stop at the failed hook' }

$uninstall = Open-Window $own 'relay'
try {
    Click-Control $uninstall 1
    Wait-For { (Text-Of $uninstall 1) -ceq 'Повторить' } 'Failed unregister did not show Retry'
    Save-Capture $uninstall 'setup-unregister-failure' 'Не удалось удалить' '1.3.0'
    Assert-Retained
    if ((Get-Content -LiteralPath $trace) -join ',' -cne 'unregister,unregister') { throw 'An undo ran before successful unregister' }
    Set-Content -LiteralPath $permit -Value 'retry allowed'
    Click-Control $uninstall 1
    Wait-For { (Text-Of $uninstall 111) -ceq 'Готово' } 'Retry did not complete uninstall'
    if ((Get-Content -LiteralPath $trace) -join ',' -cne 'unregister,unregister,unregister,undo') { throw 'Retry did not unregister and then undo' }
    if ((Get-Content -LiteralPath (Join-Path $target 'settings.txt')) -cne 'changed') { throw 'Retry did not keep settings' }
    Close-Cleanly $uninstall
    Wait-For { !(Test-Path -LiteralPath $own) } 'The completed uninstaller did not clean up'
    foreach ($path in ($protected + @($key, $menu))) {
        if (Test-Path -LiteralPath $path) { throw "Retry left $path behind" }
    }
} finally {
    if (!$uninstall.HasExited) { Stop-Process -Id $uninstall.Id -Force }
    Remove-Item -LiteralPath $permit, $trace -Force -ErrorAction SilentlyContinue
}
Write-Host 'native-setup: interactive cancel, failure/retry, install, update and explicit launch; silent install, running-app update, removal and fail-closed unregister work.'
