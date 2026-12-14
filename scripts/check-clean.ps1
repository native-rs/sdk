# Builds a new component the way README says: an empty project outside this repository
# that depends on native-ui by revision and has the template as its main.rs. Opens it and
# saves a picture to previews/. Nothing in the SDK or Design is edited for it.
param([Parameter(Mandatory)][string]$Revision)
$ErrorActionPreference = 'Stop'
$previews = New-Item -ItemType Directory -Force previews
$project = New-Item -ItemType Directory -Force (Join-Path $env:RUNNER_TEMP 'clean-component/src')
Copy-Item crates/native-ui/examples/template.rs (Join-Path $project.FullName 'main.rs')
$root = $project.Parent.FullName
@"
[package]
name = "clean-component"
version = "0.1.0"
edition = "2024"

[dependencies]
native-ui = { git = "https://github.com/native-rs/sdk", rev = "$Revision", features = ["gpui"] }
gpui = "=0.3.0"
gpui_platform = "=0.3.0"
"@ | Set-Content (Join-Path $root 'Cargo.toml')
cargo +1.100.1 build --manifest-path (Join-Path $root 'Cargo.toml')
if ($LASTEXITCODE) { exit $LASTEXITCODE }
Copy-Item (Join-Path $root 'Cargo.toml'), (Join-Path $root 'Cargo.lock') $previews.FullName

Add-Type -AssemblyName System.Drawing, System.Windows.Forms
foreach ($name in , 'clean-component') {
    $process = Start-Process (Join-Path $root 'target/debug/clean-component.exe') -PassThru
    try {
        for ($i = 0; $i -lt 150 -and $process.MainWindowHandle -eq [IntPtr]::Zero; $i++) {
            Start-Sleep -Milliseconds 100
            $process.Refresh()
            if ($process.HasExited) { throw "The component ended early: $($process.ExitCode)" }
        }
        if ($process.MainWindowHandle -eq [IntPtr]::Zero) { throw 'The window did not appear' }
        Start-Sleep -Seconds 2
        $screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds
        $bitmap = New-Object Drawing.Bitmap($screen.Width, $screen.Height)
        $graphics = [Drawing.Graphics]::FromImage($bitmap)
        $graphics.CopyFromScreen(0, 0, 0, 0, $screen.Size)
        $bitmap.Save((Join-Path $previews.FullName "$name.png"), [Drawing.Imaging.ImageFormat]::Png)
        $graphics.Dispose(); $bitmap.Dispose()
    } finally {
        if (!$process.HasExited) { $process.Kill() }
    }
}
