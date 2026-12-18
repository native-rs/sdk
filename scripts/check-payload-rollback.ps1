# Disposable CI runner only; exercise old and new SDK setup executables, not app simulations.
$ErrorActionPreference='Stop'
$root=Join-Path $env:LOCALAPPDATA 'Programs\native\RollbackFixture'
$arp='HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\native.RollbackFixture'
$lnk=Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\native.\Rollback Fixture.lnk'
$work=New-Item -ItemType Directory -Path (Join-Path $env:RUNNER_TEMP 'native-rollback-fixture')
$program=Resolve-Path 'target/debug/native-setup.exe'
$oldProgram=Resolve-Path 'baseline/target/debug/native-setup.exe'
$fixture=Resolve-Path 'target/debug/examples/unregister_fixture.exe'
function WaitProcess([string]$exe,[string[]]$params,[int]$expected) {
  $p=Start-Process -FilePath $exe -ArgumentList $params -PassThru
  if (!$p.WaitForExit(60000)) { throw "Timeout: $exe" }
  if ($p.ExitCode -ne $expected) {
    $fixtureLog = Join-Path $env:LOCALAPPDATA 'native\setup\native.rollback.fixture.log'
    if (Test-Path -LiteralPath $fixtureLog) { Get-Content -LiteralPath $fixtureLog | Write-Host }
    if (Test-Path -LiteralPath $root) { Get-ChildItem -LiteralPath $root -Force | Select-Object Name,Length | Out-String | Write-Host }
    throw "$exe expected $expected, got $($p.ExitCode)"
  }
}
function Pack([string]$version,[string]$source,[string]$changed) {
  $payload=New-Item -ItemType Directory -Path (Join-Path $work "p-$version")
  Copy-Item $fixture (Join-Path $payload 'App.exe')
  Set-Content (Join-Path $payload $changed) $version
  Set-Content (Join-Path $payload 'a.dat') $version
  Set-Content (Join-Path $payload 'settings.ini') $version
  $manifest=Join-Path $work "m-$version.json"
  $j=@{id='native.rollback.fixture';name='Fixture';display='Rollback Fixture';version=$version;dir='native\RollbackFixture';arp='native.RollbackFixture';exe='App.exe';keep=@('settings.ini');register=@('--register-sample')}|ConvertTo-Json
  [IO.File]::WriteAllText($manifest,$j,[Text.UTF8Encoding]::new($false))
  $out=Join-Path $work "Setup-$version.exe"
  WaitProcess $source @('pack','--manifest',("`"{0}`"" -f $manifest),'--payload',("`"{0}`"" -f $payload),'--out',("`"{0}`"" -f $out),'--level','1') 0
  return $out
}
# Explicit ArgumentList, quoted for Windows paths that may contain spaces.
if ((Test-Path $root) -or (Test-Path $arp) -or (Test-Path $lnk)) { throw 'Fixture is not fresh' }
$old=Pack '1.0.0' $oldProgram 'old.txt'
$next=Pack '1.1.0' $program 'new.txt'
WaitProcess $old @('/silent') 0
Set-Content (Join-Path $root 'settings.ini') 'custom preferences'
Set-Content (Join-Path $root 'my.txt') 'owned by user'
function Snapshot {
    $values=[ordered]@{}
    foreach($n in 'App.exe','Uninstall.exe','a.dat','old.txt','settings.ini','my.txt') {
        $values[$n]=(Get-FileHash -LiteralPath (Join-Path $root $n)).Hash
    }
    $values['shortcut']=(Get-FileHash -LiteralPath $lnk).Hash
    $key=Get-Item -LiteralPath $arp
    foreach($n in ($key.GetValueNames()|Sort-Object)){$values["ARP:$n"]="$($key.GetValue($n))"}
    return $values
}
$before=Snapshot
# Even without DisplayVersion the key still exists; /dir cannot turn this into a duplicate install.
$alias=Join-Path $work 'another-root'
Remove-ItemProperty -LiteralPath $arp -Name 'DisplayVersion'
try {
    WaitProcess $next @('/silent',("/dir={0}" -f $alias)) 1
    if ((Test-Path -LiteralPath $alias) -or (Get-Item $arp).GetValue('DisplayVersion',$null) -ne $null) {
        throw 'Missing version was mistaken for a fresh installation'
    }
} finally {
    New-ItemProperty -LiteralPath $arp -Name 'DisplayVersion' -PropertyType String -Value '1.0.0' -Force | Out-Null
}
# Real ARP-stage refusal (not a synthetic access-control change): an unusual retained
# Installed Apps value exceeds the bounded journal. This is read after file publication.
# Expect exact restoration of the payload and this unmodified typed value.
$iconName='DisplayIcon'
$oldIcon=(Get-Item $arp).GetValue($iconName)
$large=[byte[]]::new(70000)
$large[0]=201; $large[69999]=15
New-ItemProperty -LiteralPath $arp -Name $iconName -PropertyType Binary -Value $large -Force | Out-Null
try {
    WaitProcess $next @('/silent') 1
    $v=(Get-Item $arp).GetValue($iconName)
    if ((Get-Item $arp).GetValueKind($iconName) -ne 'Binary' -or
        [Convert]::ToBase64String($v) -cne [Convert]::ToBase64String($large) -or
        (Get-ItemProperty $arp).DisplayVersion -cne '1.0.0' -or
        (Test-Path -LiteralPath (Join-Path $root 'new.txt')) -or
        (Test-Path -LiteralPath (Join-Path $root '.native-update-work'))) {throw 'ARP-stage failure was not reversed'}
    foreach($n in 'App.exe','Uninstall.exe','a.dat','old.txt','my.txt','settings.ini'){
        if ((Get-FileHash (Join-Path $root $n)).Hash -cne $before[$n]) {throw "ARP failure lost $n"}
    }
    WaitProcess (Join-Path $root 'App.exe') @('--register-sample') 0
} finally {
    New-ItemProperty -LiteralPath $arp -Name $iconName -PropertyType String -Value $oldIcon -Force|Out-Null
}
$handle=[IO.File]::Open((Join-Path $root 'Uninstall.exe'),'Open','Read','Read')
try { WaitProcess $next @('/silent') 1 }
finally {$handle.Dispose()}
$after=Snapshot
if (($before|ConvertTo-Json -Compress) -cne ($after|ConvertTo-Json -Compress)) {throw 'Failed update changed the old installation'}
if ((Test-Path (Join-Path $root 'new.txt')) -or (Test-Path (Join-Path $root '.native-update-work'))) {throw 'Failed update left mixed payload or staging'}
WaitProcess (Join-Path $root 'App.exe') @('--register-sample') 0
WaitProcess $next @('/silent') 0
if ((Get-ItemProperty $arp).DisplayVersion -ne '1.1.0' -or
    (Test-Path (Join-Path $root 'old.txt')) -or (Get-Content (Join-Path $root 'new.txt')) -ne '1.1.0' -or
    (Get-Content (Join-Path $root 'a.dat')) -ne '1.1.0' -or
    (Get-Content (Join-Path $root 'settings.ini')) -ne 'custom preferences') {throw 'Retry not applied cleanly'}
WaitProcess (Join-Path $root 'Uninstall.exe') @('/silent') 0
Start-Sleep -Seconds 6
if ((Test-Path $arp) -or (Test-Path $lnk) -or (Test-Path (Join-Path $root 'App.exe')) -or
    (Test-Path (Join-Path $root 'Uninstall.exe')) -or
    (Get-Content (Join-Path $root 'settings.ini')) -ne 'custom preferences' -or
    (Get-Content (Join-Path $root 'my.txt')) -ne 'owned by user') {throw 'Unexpected final footprint'}
# Exact historical NSIS package. Record both SDK and Hub-visible identity but never
# run an installer or removal command taken from registry. Refusal is a negative
# acceptance test, not successful migration. Runner is discarded without legacy uninstall.
$peekRoot=Join-Path $env:LOCALAPPDATA 'Programs\native\apps\peek'
$peekKey='HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\native.Peek.Preview_is1'
$peekLink=Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\native.\Peek Preview.lnk'
if ((Test-Path $peekRoot) -or (Test-Path $peekKey) -or (Test-Path $peekLink)) {throw 'Legacy fixture is not fresh'}
$oldPeek=Join-Path $work 'Peek-0.1.0.exe'
Invoke-WebRequest -Uri 'https://github.com/native-rs/path/releases/download/v0.3.5/Peek-Preview-Setup-0.1.0-x64.exe' -OutFile $oldPeek
if ((Get-FileHash $oldPeek).Hash -ne '0c5257314b6b1232ab668d181dc83adf105684cf66aafce03feae0e72fb1b15c') {throw 'Legacy setup SHA differs'}
WaitProcess $oldPeek @('/S') 0
if ((Get-FileHash (Join-Path $peekRoot 'Uninstall.exe')).Hash -ne '6067e3d621f1b3f33cf9b29fbee0836f27a3b3b3b1f640edefa5ce69d8cda9ae' -or
    (Get-FileHash (Join-Path $peekRoot 'peek.exe')).Hash -ne '9e97a91343bb769f5fa8c97e613fa2dc7cbfc31fcd7239b9672a55bf7f8f2fd3' -or
    (Get-ItemProperty $peekKey).DisplayVersion -ne '0.1.0') {throw 'Legacy installed baseline differs'}
Set-Content -LiteralPath (Join-Path $peekRoot 'my-setting.txt') 'fixture user'
function LegacySnapshot {
    $v=[ordered]@{}
    foreach($f in (Get-ChildItem -LiteralPath $peekRoot -Recurse -File -Force|Sort-Object FullName)){
        $v[$f.FullName.Substring($peekRoot.Length+1)]=(Get-FileHash -LiteralPath $f.FullName).Hash
    }
    $rk=Get-Item -LiteralPath $peekKey
    foreach($n in ($rk.GetValueNames()|Sort-Object)){$v["ARP:$n"]="$($rk.GetValue($n))"}
    $v['shortcut']=(Get-FileHash -LiteralPath $peekLink).Hash
    return $v
}
$legacyBefore=LegacySnapshot
$p=New-Item -ItemType Directory -Path (Join-Path $work 'peek-payload')
Copy-Item $fixture (Join-Path $p 'peek.exe')
$m=Join-Path $work 'peek.json'
[IO.File]::WriteAllText($m,(@{id='native.peek';name='Peek';display='Peek Preview';version='0.1.1';dir='native\apps\peek';arp='native.Peek.Preview_is1';exe='peek.exe'}|ConvertTo-Json),[Text.UTF8Encoding]::new($false))
$setup=Join-Path $work 'PeekCandidate.exe'
WaitProcess $program @('pack','--manifest',("`"{0}`"" -f $m),'--payload',("`"{0}`"" -f $p),'--out',("`"{0}`"" -f $setup),'--level','1') 0
WaitProcess $setup @('/silent') 1
$legacyAfter=LegacySnapshot
if (($legacyBefore|ConvertTo-Json -Compress) -cne ($legacyAfter|ConvertTo-Json -Compress) -or
    (Test-Path -LiteralPath (Join-Path $peekRoot '.native-update-work'))) {throw 'Refusal damaged original 0.1.0'}
@{os=[Environment]::OSVersion.VersionString;baseline='464e45acd02f2d439414db23b2709c9f49af5260';candidate=$env:GITHUB_SHA;
  oldInstall='pass';lockedLastFileExit=1;snapshotEqual=$true;oldExecutable='pass';retry='pass';uninstall='pass';
  settingsAndUserFilePreserved=$true;before=$before;after=$after;legacyPeekRefusal='pass';existingArpRefusalAndPayloadRecovery='pass';missingDisplayVersionDoesNotInstallBesideOld='pass';legacyBefore=$legacyBefore;legacyAfter=$legacyAfter}|ConvertTo-Json -Depth 4|Set-Content rollback-proof.json
Get-Content rollback-proof.json
