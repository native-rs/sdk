# Windows hosted test runner only. It never runs the legacy removal binary.
param([Parameter(Mandatory)][string]$Evidence)
$ErrorActionPreference = 'Stop'
if (!$IsWindows -or !$env:GITHUB_ACTIONS -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
    throw 'Only run on a disposable GitHub-hosted Windows runner.'
}
$apps = @(
    @{ Id = 'peek'; Name = 'Peek'; Sha = '0c5257314b6b1232ab668d181dc83adf105684cf66aafce03feae0e72fb1b15c' }
    @{ Id = 'find'; Name = 'Find'; Sha = 'ca747ada18f1465f2e7bc3e8b9a20cfdf85ef0487f4f9c52ef7a22df8d2e6901' }
    @{ Id = 'disk'; Name = 'Disk'; Sha = '0f75375efa308827229b2e7a589d9663d9f3e73c0776822e3cc021c535b4de07' }
)
$release = 'https://github.com/native-rs/path/releases/download/v0.3.5'
$arpBase = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall'
$oldDir = Join-Path $env:RUNNER_TEMP exact-legacy-setup
New-Item $oldDir, $Evidence -ItemType Directory | Out-Null
$collector = foreach ($app in $apps) {
    $old = Join-Path $oldDir "$($app.Name)-Preview-Setup-0.1.0-x64.exe"
    $dir = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) "Programs\native\apps\$($app.Id)"
    $key = Join-Path $arpBase "native.$($app.Name).Preview_is1"
    if ((Test-Path -LiteralPath $dir) -or (Test-Path -LiteralPath $key)) { throw 'Profile was not clean.' }
    Invoke-WebRequest -Uri "$release/$(Split-Path -Leaf $old)" -OutFile $old
    if ((Get-FileHash -LiteralPath $old).Hash -ine $app.Sha) { throw 'Historical installer hash changed.' }
    $p = Start-Process $old -ArgumentList '/S' -Wait -PassThru
    try { if ($p.ExitCode -ne 0) { throw "Legacy installation exited $($p.ExitCode)." } }
    finally { $p.Dispose() }
    $arp = Get-ItemProperty -LiteralPath $key
    if ($arp.DisplayVersion -cne '0.1.0' -or
        $arp.DisplayName -cne "$($app.Name) Preview" -or
        $arp.DisplayIcon -cne "$dir\$($app.Id).exe" -or
        $arp.Publisher -cne 'native.' -or
        $arp.InstallLocation -cne $dir -or
        $arp.UninstallString -cne ('"' + $dir + '\Uninstall.exe"') -or
        $null -ne $arp.QuietUninstallString) { throw 'ARP data does not equal the original schema.' }
    $rows = foreach ($name in @("$($app.Id).exe", 'native.json', 'Uninstall.exe', 'gpui-apache.txt', 'rustyfiles.txt', 'THIRD_PARTY_NOTICES.md')) {
        $path = Join-Path $dir $name
        $item = Get-Item -LiteralPath $path
        if ($item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw 'Legacy payload is missing or not an ordinary file.'
        }
        @{ name = $name; length = $item.Length; sha = (Get-FileHash -LiteralPath $path).Hash.ToLowerInvariant() }
    }
    @{ id = $app.Id; files = $rows }
}
$normalized = $collector | ConvertTo-Json -Depth 6 -Compress
$normalized | Set-Content -LiteralPath (Join-Path $Evidence 'fingerprints.json') -Encoding utf8NoBOM
Write-Host "LEGACY_LOCAL_PAYLOADS $normalized"
