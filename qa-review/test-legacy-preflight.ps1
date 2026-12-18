# Windows hosted test runner only: no old uninstaller or candidate install is executed.
param([Parameter(Mandatory)][string]$Packer, [Parameter(Mandatory)][string]$Evidence)
$ErrorActionPreference = 'Stop'
if (!$IsWindows -or !$env:GITHUB_ACTIONS -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
    throw 'Only run on a disposable GitHub-hosted Windows runner.'
}
$root = Join-Path $env:RUNNER_TEMP legacy-preflight-matrix
New-Item $root, $Evidence -ItemType Directory | Out-Null
$apps = @(
    @{ Id = 'peek'; Name = 'Peek' }
    @{ Id = 'find'; Name = 'Find' }
    @{ Id = 'disk'; Name = 'Disk' }
)
$arpBase = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall'
$menu = Join-Path ([Environment]::GetFolderPath('ApplicationData')) 'Microsoft\Windows\Start Menu\Programs\native.'
$results = [Collections.Generic.List[object]]::new()
function ExitCode([string]$Exe, [string[]]$Arguments) {
    $p = Start-Process -FilePath $Exe -ArgumentList $Arguments -Wait -PassThru
    try { return $p.ExitCode } finally { $p.Dispose() }
}
function Expect([string]$Name, [int]$Code, [int]$Expected) {
    if ($Code -ne $Expected) { throw "$Name exit $Code expected $Expected." }
    $results.Add(@{ case = $Name; exit = $Code })
    Write-Host "PASS $Name exit=$Code"
}
function Pack([string]$Id, [string]$Name, [string]$Arp, [string]$Out) {
    $payload = Join-Path $root $Id
    New-Item -Path $payload -ItemType Directory -Force | Out-Null
    'Not run: this stub only makes a package with a nonempty payload.' |
        Set-Content -LiteralPath (Join-Path $payload "$Id.exe")
    $recipe = Join-Path $root "$Id-$Arp.json"
    @{ id = "native.$Id"; name = $Name; display = "$Name Preview"; version = '0.1.1'
       exe = "$Id.exe"; dir = "native/apps/$Id"; arp = $Arp } |
       ConvertTo-Json -Compress | Set-Content -LiteralPath $recipe -Encoding utf8NoBOM
    if ((ExitCode $Packer @('pack', '--manifest', ('"' + $recipe + '"'), '--payload',
        ('"' + $payload + '"'), '--out', ('"' + $Out + '"'), '--level', '1')) -ne 0) {
        throw 'Preflight fixture package failed.'
    }
}
function Snapshot([hashtable]$App) {
    $arp = if (Test-Path -LiteralPath $App.Key) {
        $key = Get-Item -LiteralPath $App.Key
        foreach ($name in ($key.GetValueNames() | Sort-Object)) {
            @{
                name = $name; kind = $key.GetValueKind($name).ToString()
                data = $key.GetValue($name, $null, [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
            }
        }
    }
    $dirFiles = if (Test-Path -LiteralPath $App.Dir) {
        foreach ($item in (Get-ChildItem -LiteralPath $App.Dir -Force -File | Sort-Object Name)) {
            @{ name = $item.Name; size = $item.Length; sha = (Get-FileHash -LiteralPath $item.FullName).Hash }
        }
    }
    $shortcut = Join-Path $menu "$($App.Name) Preview.lnk"
    @{
        registration = @($arp)
        files = @($dirFiles)
        shortcut = $(if (Test-Path -LiteralPath $shortcut) { (Get-FileHash -LiteralPath $shortcut).Hash })
    } | ConvertTo-Json -Depth 10 -Compress
}
function CheckUnchanged([hashtable]$App, [string]$Label, [int]$Expected) {
    $before = Snapshot $App
    $code = ExitCode $App.Setup @('/check-legacy')
    if ((Snapshot $App) -cne $before) { throw "$Label unexpectedly changed test-profile data." }
    Expect "$($App.Id):$Label" $code $Expected
}
foreach ($app in $apps) {
    $app.Key = Join-Path $arpBase "native.$($app.Name).Preview_is1"
    $app.Dir = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) "Programs\native\apps\$($app.Id)"
    $app.Setup = Join-Path $root "$($app.Id)-setup.exe"
    Pack $app.Id $app.Name (Split-Path -Leaf $app.Key) $app.Setup
    CheckUnchanged $app 'empty-profile' 3
}
$badSetup = Join-Path $root 'wrong-identity.exe'
Pack 'peek' 'Peek' 'native.IntentionallyNotOwned' $badSetup
Expect 'unknown-identity' (ExitCode $badSetup @('/check-legacy')) 2

& (Join-Path $PSScriptRoot 'capture-legacy-fingerprints.ps1') -Evidence (Join-Path $Evidence 'originals')

foreach ($app in $apps) {
    CheckUnchanged $app 'exact-official-release' 0
    $before = Snapshot $app
    Expect "$($app.Id):ambiguous-flags" (ExitCode $app.Setup @('/check-legacy', '/silent')) 2
    if ((Snapshot $app) -cne $before) { throw 'Ambiguous invocation mutated a legacy installation.' }

    $extra = Join-Path $app.Dir data-not-owned-by-legacy-setup.txt
    'This user file is not evidence of setup ownership.' | Set-Content -LiteralPath $extra
    CheckUnchanged $app 'extra-data-preserved' 0

    $un = (Get-ItemProperty -LiteralPath $app.Key).UninstallString
    try {
        Set-ItemProperty -LiteralPath $app.Key -Name UninstallString -Value ($un + ' /unexpected')
        CheckUnchanged $app 'unexpected-arp-command' 4
    } finally { Set-ItemProperty -LiteralPath $app.Key -Name UninstallString -Value $un }

    try {
        Remove-ItemProperty -LiteralPath $app.Key -Name DisplayVersion
        New-ItemProperty -LiteralPath $app.Key -Name DisplayVersion -PropertyType Binary -Value ([byte[]](0x30,0x00,0x00,0x00)) | Out-Null
        CheckUnchanged $app 'unexpected-arp-value-type' 4
    } finally {
        Remove-ItemProperty -LiteralPath $app.Key -Name DisplayVersion
        New-ItemProperty -LiteralPath $app.Key -Name DisplayVersion -PropertyType String -Value '0.1.0' | Out-Null
    }

    $holdKey = "native.Preflight-QA-only-$($app.Id)-holding"
    Rename-Item -LiteralPath $app.Key -NewName $holdKey
    try { CheckUnchanged $app 'leftover-payload-without-registration' 4 }
    finally { Rename-Item -LiteralPath (Join-Path $arpBase $holdKey) -NewName (Split-Path -Leaf $app.Key) }

    foreach ($name in @("$($app.Id).exe", 'native.json', 'Uninstall.exe')) {
        $file = Join-Path $app.Dir $name
        $original = [IO.File]::ReadAllBytes($file)
        $edited = $original.Clone()
        $edited[-1] = [byte]($edited[-1] -bxor 1)
        try {
            [IO.File]::WriteAllBytes($file, $edited)
            CheckUnchanged $app "same-length-wrong-digest:$name" 4
        } finally { [IO.File]::WriteAllBytes($file, $original) }
    }
    CheckUnchanged $app 'restored-exact-original' 0
}
$app = $apps[0]
$before = Snapshot $app
$moved = "$($app.Dir)-preflight-qa"
Move-Item -LiteralPath $app.Dir -Destination $moved
try {
    New-Item -ItemType Junction -Path $app.Dir -Target $moved | Out-Null
    try { Expect 'peek:reparse-installation-path' (ExitCode $app.Setup @('/check-legacy')) 4 }
    finally {
        if (!((Get-Item -LiteralPath $app.Dir).Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw 'Test path stopped being a junction; left both paths alone.'
        }
        Remove-Item -LiteralPath $app.Dir -Force
    }
} finally { if (!(Test-Path -LiteralPath $app.Dir)) { Move-Item -LiteralPath $moved -Destination $app.Dir } }
if ((Snapshot $app) -cne $before) { throw 'Junction negative changed original installation.' }
CheckUnchanged $app 'after-junction-match' 0
$source = Join-Path $app.Dir 'native.json'
$alias = Join-Path (Split-Path -Parent $app.Dir) 'preflight-qa-hardlink-outside-app.json'
if (Test-Path -LiteralPath $alias) { throw 'Hardlink fixture name already exists.' }
New-Item -ItemType HardLink -Path $alias -Target $source | Out-Null
try { CheckUnchanged $app 'known-bytes-with-external-hardlink' 4 }
finally { Remove-Item -LiteralPath $alias }
CheckUnchanged $app 'after-hardlink-match' 0

@{
    total = $results.Count
    windows_version = [Environment]::OSVersion.Version.ToString()
    legacy_setup_was_executed = $true
    legacy_uninstall_was_executed = $false
    candidate_install_was_executed = $false
    results = $results
} | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $Evidence review.json) -Encoding utf8NoBOM
