# Opens both native-ui examples on Windows, drives them with the keyboard and the pointer,
# and saves a picture of every state to previews/. Fails if a window does not open, a
# program ends early, or F2 does not change the theme.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class Shot {
    [StructLayout(LayoutKind.Sequential)]
    public struct Rect { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out Rect r);
    [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h, int attr, out Rect r, int size);
    [DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
    [DllImport("user32.dll")] public static extern void mouse_event(uint flags, int dx, int dy, uint data, UIntPtr extra);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int height, bool repaint);
}
'@
[void][Shot]::SetProcessDPIAware()
$folder = New-Item -ItemType Directory -Force previews

function Get-Bounds {
    $rect = New-Object Shot+Rect
    if ([Shot]::DwmGetWindowAttribute($script:handle, 9, [ref]$rect, 16) -ne 0) {
        if (![Shot]::GetWindowRect($script:handle, [ref]$rect)) { throw 'No bounds' }
    }
    $rect
}

# Saves the window and returns the mean brightness of its work area.
function Save-Frame([string]$Name) {
    Start-Sleep -Milliseconds 600
    $script:process.Refresh()
    if ($script:process.HasExited) { throw "$Name`: the program ended with $($script:process.ExitCode)" }
    $rect = Get-Bounds
    $width = $rect.Right - $rect.Left
    $height = $rect.Bottom - $rect.Top
    $bitmap = New-Object System.Drawing.Bitmap($width, $height)
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    try {
        $graphics.CopyFromScreen($rect.Left, $rect.Top, 0, 0, $bitmap.Size)
        $bitmap.Save((Join-Path $folder.FullName "$Name.png"), [Drawing.Imaging.ImageFormat]::Png)
        $sum = 0.0
        $count = 0
        for ($x = [int]($width / 2); $x -lt $width - 30; $x += 12) {
            for ($y = [int]($height / 2); $y -lt $height - 50; $y += 12) {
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

function Send-Key([byte]$Key, [switch]$Shift) {
    if ($Shift) { [Shot]::keybd_event(16, 0, 0, [UIntPtr]::Zero) }
    [Shot]::keybd_event($Key, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 60
    [Shot]::keybd_event($Key, 0, 2, [UIntPtr]::Zero)
    if ($Shift) { [Shot]::keybd_event(16, 0, 2, [UIntPtr]::Zero) }
    Start-Sleep -Milliseconds 250
}

# Presses a mouse button at a point of the window. Negative coordinates count from the
# right and bottom edges.
function Send-Click([int]$X, [int]$Y, [switch]$Right) {
    $rect = Get-Bounds
    $px = if ($X -lt 0) { $rect.Right + $X } else { $rect.Left + $X }
    $py = if ($Y -lt 0) { $rect.Bottom + $Y } else { $rect.Top + $Y }
    [void][Shot]::SetCursorPos($px, $py)
    Start-Sleep -Milliseconds 200
    $down, $up = if ($Right) { 8, 16 } else { 2, 4 }
    [Shot]::mouse_event($down, 0, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 60
    [Shot]::mouse_event($up, 0, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 400
}

# Read the actual desktop accessibility tree, not the sample's internal state.
function Get-ChoiceElement([string]$Id) {
    $root = [System.Windows.Automation.AutomationElement]::FromHandle($script:handle)
    $where = [System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::AutomationIdProperty, $Id)
    for ($i = 0; $i -lt 20; $i++) {
        $el = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $where)
        if ($null -ne $el) { return $el }
        Start-Sleep -Milliseconds 100
    }
    throw "Control absent from accessibility tree: $Id"
}

function Assert-ChoiceControls {
    Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
    $combo = Get-ChoiceElement 'format'
    if ($combo.Current.ControlType -ne [System.Windows.Automation.ControlType]::ComboBox) { throw 'Expected ComboBox' }
    $name = $combo.Current.Name
    if ([string]::IsNullOrWhiteSpace($name)) { throw 'Missing setting name' }
    $combo.SetFocus()
    $valuePattern = [System.Windows.Automation.ValuePattern]::Pattern
    $first = $combo.GetCurrentPattern($valuePattern).Current.Value
    Send-Key $VK.End
    $combo = Get-ChoiceElement 'format'
    if ($combo.GetCurrentPattern($valuePattern).Current.Value -eq $first) { throw 'End did not change the selected value' }
    if ($combo.Current.Name -ne $name) { throw 'The setting name changed with the selected value' }
    Send-Key $VK.Home
    $expand = [System.Windows.Automation.ExpandCollapsePattern]::Pattern
    $combo.GetCurrentPattern($expand).Expand()
    Start-Sleep -Milliseconds 250
    if ((Get-ChoiceElement 'format').GetCurrentPattern($expand).Current.ExpandCollapseState -ne 'Expanded') { throw 'Expand did not open list' }
    (Get-ChoiceElement 'format').GetCurrentPattern($expand).Collapse()
    Start-Sleep -Milliseconds 250
    if ((Get-ChoiceElement 'format').GetCurrentPattern($expand).Current.ExpandCollapseState -ne 'Collapsed') { throw 'Collapse did not close list' }
    $box = Get-ChoiceElement 'backup'
    if ($box.Current.ControlType -ne [System.Windows.Automation.ControlType]::CheckBox) { throw 'Expected CheckBox' }
    $toggle = [System.Windows.Automation.TogglePattern]::Pattern
    $before = $box.GetCurrentPattern($toggle).Current.ToggleState
    $box.SetFocus()
    Send-Key $VK.Space
    if ((Get-ChoiceElement 'backup').GetCurrentPattern($toggle).Current.ToggleState -eq $before) { throw 'Space did not toggle checkbox' }
    $unused = $null
    # AccessKit may still offer the platform pattern for the ComboBox role: the
    # disabled control must not advertise an expandable state or open a list.
    if ((Get-ChoiceElement 'format').TryGetCurrentPattern($expand, [ref]$unused)) {
        if ($unused.Current.ExpandCollapseState -ne 'LeafNode') { throw 'Disabled dropdown advertises expansion' }
    }
    Send-Key $VK.Space
    if ((Get-ChoiceElement 'backup').GetCurrentPattern($toggle).Current.ToggleState -ne $before) { throw 'Second Space did not restore checkbox' }
}

function Start-Example([string]$Name, [string]$Profile) {
    $env:NATIVE_PROFILE = $Profile
    $script:process = Start-Process "target/debug/examples/$Name.exe" -PassThru
    $script:handle = [IntPtr]::Zero
    for ($i = 0; $i -lt 150; $i++) {
        $script:process.Refresh()
        if ($script:process.HasExited) { throw "$Name ended early: $($script:process.ExitCode)" }
        $script:handle = $script:process.MainWindowHandle
        if ($script:handle -ne [IntPtr]::Zero) { break }
        Start-Sleep -Milliseconds 100
    }
    if ($script:handle -eq [IntPtr]::Zero) { throw "$Name`: the window did not appear" }
    [void][Shot]::SetForegroundWindow($script:handle)
    Start-Sleep -Seconds 2
}

function Stop-Example {
    if (!$script:process.HasExited) {
        if (!$script:process.CloseMainWindow() -or !$script:process.WaitForExit(5000)) { $script:process.Kill() }
    }
    $script:process.Dispose()
}

$VK = @{ Tab = 9; Enter = 13; Esc = 27; Space = 32; End = 35; Home = 36; Left = 37; Up = 38; Right = 39; Down = 40; F2 = 113; F3 = 114; Q = 81 }

Start-Example 'browse' 'theme=light'
try {
    $light = Save-Frame 'browse-light'
    Send-Click 500 200
    Send-Key $VK.Down -Shift
    Send-Key $VK.Down -Shift
    $null = Save-Frame 'browse-light-selection'
    Send-Click 500 200 -Right
    $null = Save-Frame 'browse-light-menu'
    Send-Key $VK.Down
    Send-Key $VK.Down
    Send-Key $VK.Down
    Send-Key $VK.Right
    $null = Save-Frame 'browse-light-submenu'
    Send-Key $VK.Esc
    Send-Key $VK.Esc
    Send-Key $VK.F2
    $dark = Save-Frame 'browse-dark-selection'
    if ($light -lt 0.6 -or $dark -gt 0.4) { throw "F2 did not change the theme: $light to $dark" }
    Send-Click -80 106
    $null = Save-Frame 'browse-dark-sort-menu'
    Send-Key $VK.Esc
    Send-Click 400 64
    Send-Key $VK.Q
    Send-Key $VK.Q
    $null = Save-Frame 'browse-dark-empty'
    Send-Key $VK.Esc
    foreach ($n in 1..3) { Send-Key $VK.Tab }
    $null = Save-Frame 'browse-dark-focus'
    Send-Click 100 -60
    $null = Save-Frame 'browse-dark-settings'
    foreach ($n in 1..4) { Send-Key $VK.Tab }
    $null = Save-Frame 'browse-dark-settings-focus'
    Send-Key $VK.F2
    Send-Key $VK.F2
    $null = Save-Frame 'browse-light-settings'
    Send-Click 300 205
    $null = Save-Frame 'browse-light-editor'
    Assert-ChoiceControls
    (Get-ChoiceElement 'format').GetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern).Expand()
    $null = Save-Frame 'browse-light-editor-list'
    Send-Key $VK.Esc
    Send-Click 300 167
    $rect = Get-Bounds
    [void][Shot]::MoveWindow($handle, $rect.Left, $rect.Top, 460, 560, $true)
    $null = Save-Frame 'browse-light-settings-narrow'
    Send-Click 28 106
    $null = Save-Frame 'browse-light-narrow'
    Send-Key $VK.F3
    $null = Save-Frame 'browse-light-tiles-narrow'
    [void][Shot]::MoveWindow($handle, 8, 8, 1000, 640, $true)
    Send-Click 500 200
    Send-Key $VK.Right
    Send-Key $VK.Down
    $null = Save-Frame 'browse-light-tiles'
    Send-Key $VK.F2
    $null = Save-Frame 'browse-dark-tiles'
    # The profile is changed while the program runs: accent, material, density.
    [void][Shot]::MoveWindow($handle, 8, 8, 936, 628, $true)
    Send-Click 100 -60
    # Any colour is picked on the wheel of the third page; the click lands in its lower right.
    Send-Click 337 243
    $null = Save-Frame 'browse-accent-wheel'
    Send-Click 605 365
    $null = Save-Frame 'browse-accent-custom'
    # The accent fills the slider of the second page, so each accent is shown there.
    foreach ($accent in @(@('graphite', 516), @('green', 608), @('orange', 710), @('rose', 814))) {
        Send-Click 337 167
        Send-Click $accent[1] 353
        Send-Click 337 205
        $null = Save-Frame "browse-profile-$($accent[0])"
    }
    Send-Click 337 167
    $null = Save-Frame 'browse-profile-mica-alt'
    Send-Click 597 465
    $null = Save-Frame 'browse-profile-mica'
    Send-Click 685 465
    $null = Save-Frame 'browse-profile-solid'
    Send-Click 877 536
    $null = Save-Frame 'browse-profile-compact'
    Send-Click 28 98
    $null = Save-Frame 'browse-profile-compact-tiles'
} finally { Stop-Example }

Start-Example 'browse' 'theme=dark;accent=green;density=compact;material=solid'
try { $null = Save-Frame 'browse-dark-compact-green' } finally { Stop-Example }

Start-Example 'queue' 'theme=dark'
try {
    $dark = Save-Frame 'queue-dark-progress'
    Start-Sleep -Seconds 6
    $null = Save-Frame 'queue-dark-error'
    Send-Key $VK.F2
    Send-Key $VK.F2
    $light = Save-Frame 'queue-light-error'
    if ($light -lt 0.6 -or $dark -gt 0.4) { throw "F2 did not change the theme: $dark to $light" }
    Send-Click 300 62
    $null = Save-Frame 'queue-light-dialog'
    Send-Key $VK.Tab
    $null = Save-Frame 'queue-light-dialog-focus'
    Send-Key $VK.Enter
    $null = Save-Frame 'queue-light-empty'
    Send-Key $VK.F2
    $null = Save-Frame 'queue-dark-empty'
    $rect = Get-Bounds
    [void][Shot]::MoveWindow($handle, $rect.Left, $rect.Top, 400, 420, $true)
    $null = Save-Frame 'queue-dark-narrow'
} finally { Stop-Example }
