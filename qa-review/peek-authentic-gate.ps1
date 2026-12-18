# One hosted VM per condition. Never remove any real installation or launch a registry command.
param([ValidateSet('normal','locked','modified')][string]$Scenario,[ValidateSet('Peek','Find','Disk')][string]$Name)
$ErrorActionPreference='Stop'
$slug=$Name.ToLowerInvariant()
$bin="$slug.exe"
$shortcut="$Name Preview.lnk"
$arpName="native.$Name.Preview_is1"
$oldPins=@{
    Peek=@('0c5257314b6b1232ab668d181dc83adf105684cf66aafce03feae0e72fb1b15c','6067e3d621f1b3f33cf9b29fbee0836f27a3b3b3b1f640edefa5ce69d8cda9ae','9e97a91343bb769f5fa8c97e613fa2dc7cbfc31fcd7239b9672a55bf7f8f2fd3')
    Find=@('ca747ada18f1465f2e7bc3e8b9a20cfdf85ef0487f4f9c52ef7a22df8d2e6901','d323818783313966245dc49b1b158a1ea945acd3cffbf0fde186c1a693c9c395','b645376ba87098eb1bd7b979e59f77e496516b4caf2c591cfa4440ec16f9bcbe')
    Disk=@('0f75375efa308827229b2e7a589d9663d9f3e73c0776822e3cc021c535b4de07','fadc6a2ebcfe644f4f5422b9a0daa22b204fad36486e465379ac3c01e98f3b56','1cfa835196819e05836337e916258e413e1d683de08532cfa87048e5f17cc287')
}[$Name]
if (!$IsWindows -or !$env:GITHUB_ACTIONS -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or ![Environment]::Is64BitProcess) { throw 'Disposable hosted Windows x64 only' }
$dir=Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) "Programs\native\apps\$slug"
$apps=Split-Path -Parent $dir
$base='HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall'
$key=Join-Path $base $arpName
$menu=Join-Path ([Environment]::GetFolderPath('ApplicationData')) 'Microsoft\Windows\Start Menu\Programs\native.'
$marker=Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) "native\components\native.$slug.off"
$settings=Join-Path ([Environment]::GetFolderPath('ApplicationData')) "native\$slug\qa-settings.json"
$core=Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'native\core\settings.v1.json'
$rec=[ordered]@{component=$Name; scenario=$Scenario; platform='Windows Server hosted x64'; candidate_run='50258099195'; candidate_source='d49ccd143b3ac7ad960e4a653acfdcdd7e24ab31'; gate='not-reached'}
function Hash($p) { (Get-FileHash -LiteralPath $p).Hash.ToLowerInvariant() }
function WaitCode($exe,$flag) {
    $p=Start-Process -FilePath $exe -ArgumentList $flag -PassThru
    try { if(!$p.WaitForExit(90000)) { throw 'Installer did not exit' }; return $p.ExitCode } finally { $p.Dispose() }
}
function Snap {
    $out=[ordered]@{files=[ordered]@{}; values=[ordered]@{}; arpRows=@(); menu=[ordered]@{}; installs=@(); settings=@()}
    foreach ($f in (Get-ChildItem -LiteralPath $dir -File -Recurse -Force | Sort-Object FullName)) {
        $out.files[[IO.Path]::GetRelativePath($dir,$f.FullName)]=Hash $f.FullName
    }
    $reg=Get-Item -LiteralPath $key
    foreach ($n in ($reg.GetValueNames()|Sort-Object)) { $out.values[$n]=@($reg.GetValueKind($n).ToString(),$reg.GetValue($n)) }
    $out.arpRows=@(Get-ChildItem $base|Where-Object { $_.PSChildName -match ("^native\."+ $Name +"([.]|$)") -or $_.GetValue('DisplayName') -match ("^(native[. ]+)?"+$Name+"( Preview)?$") -or $_.GetValue('InstallLocation') -eq $dir }|ForEach-Object PSChildName|Sort-Object)
    foreach ($f in (Get-ChildItem $menu -Filter "*$Name*.lnk" -File|Sort-Object Name)) {
        $lnk=(New-Object -ComObject WScript.Shell).CreateShortcut($f.FullName)
        $out.menu[$f.Name]=@((Hash $f.FullName),$lnk.TargetPath)
    }
    $out.installs=@(Get-ChildItem $apps -Filter $bin -File -Recurse -Force|ForEach-Object FullName|Sort-Object)
    $out.settings=@((Hash $marker),(Hash $settings),(Hash $core))
    return $out
}
try {
    foreach ($p in @($dir,$key,(Join-Path $menu $shortcut),$marker,$settings)) { if(Test-Path -LiteralPath $p) { throw 'Refusing existing profile' } }
    $root=Join-Path $env:RUNNER_TEMP 'verified-path-qa'
    $proofs=@(Get-ChildItem $root -Filter 'proof.json' -Recurse -File)
    if($proofs.Count -ne 1){throw 'Expected one pinned proof'}
    $proof=Get-Content -Raw -LiteralPath $proofs[0].FullName|ConvertFrom-Json
    if($proof.path_commit -cne $rec.candidate_source -or $proof.sdk_pin -cne '464e45acd02f2d439414db23b2709c9f49af5260') {throw 'Wrong pinned candidate provenance'}
    $ap=@($proof.apps|Where-Object {$_.slug -ceq $slug})
    if($ap.Count -ne 1 -or $ap[0].setup -cne "$Name-QA-Setup-0.1.1-x64.exe"){throw 'Invalid QA package selection'}
    $candidate=Join-Path $proofs[0].Directory.FullName $ap[0].setup
    if((Hash $candidate) -cne $ap[0].sha256) {throw 'Candidate digest mismatch'}
    $rec.baseline_sha = $ap[0].sha256
    $next = Join-Path $env:RUNNER_TEMP "$Name-QA-Repacked-0.1.1.exe"
    $payload = Join-Path $env:RUNNER_TEMP "$slug-verified-content"
    & target/release/examples/qa_repack_peek.exe $candidate (Resolve-Path target/release/native-setup.exe) $payload $next
    if($LASTEXITCODE -ne 0 -or (Hash (Join-Path $payload $bin)) -cne $ap[0].exe_sha256){throw 'Candidate must preserve the tested application binary'}
    $candidate=$next; $rec.candidate_sha=Hash $next; $rec.sdk_git=$env:GITHUB_SHA
    $old=Join-Path $env:RUNNER_TEMP "$Name-Preview-Setup-0.1.0-x64.exe"
    Invoke-WebRequest "https://github.com/native-rs/path/releases/download/v0.3.5/$Name-Preview-Setup-0.1.0-x64.exe" -OutFile $old
    if((Hash $old) -cne $oldPins[0]){throw 'Genuine installer hash mismatch'}
    if((WaitCode $old '/S') -ne 0){throw 'Historical setup failed'}
    if((Hash (Join-Path $dir 'Uninstall.exe')) -cne $oldPins[1] -or (Hash (Join-Path $dir $bin)) -cne $oldPins[2]){throw 'Original payload mismatch'}
    foreach($p in @($marker,$settings)) { $null=New-Item -Force -ItemType Directory -Path (Split-Path $p -Parent); [IO.File]::WriteAllText($p,'{"qa":"retain"}') }
    if(!(Test-Path $core)) { $null=New-Item -Force -ItemType Directory -Path (Split-Path $core -Parent); [IO.File]::WriteAllText($core,'{"theme":"dark","fixture":"preserve"}') }
    [IO.File]::WriteAllText((Join-Path $dir 'my-note.txt'),'leave this unknown file alone')
    if ($Scenario -eq 'modified') { [IO.File]::AppendAllText((Join-Path $dir 'native.json'), " ") }
    $a=Snap
    if($a.values.DisplayVersion[1] -cne '0.1.0' -or $a.arpRows.Count -ne 1 -or $a.menu.Count -ne 1 -or $a.installs.Count -ne 1){throw 'Bad old baseline'}
    $lock=$null
    if($Scenario -eq 'locked'){ $lock=[IO.File]::Open((Join-Path $dir 'Uninstall.exe'),[IO.FileMode]::Open,[IO.FileAccess]::Read,[IO.FileShare]::Read) }
    try {$rec.exit=WaitCode $candidate '/silent'} finally {if($lock){$lock.Dispose()}}
    $b=Snap
    $rec.before=$a; $rec.after=$b
    $rec.settings_unchanged=(($a.settings -join ':') -ceq ($b.settings -join ':')) -and ($a.files['my-note.txt'] -ceq $b.files['my-note.txt'])
    $rec.one_identity=($b.arpRows.Count -eq 1 -and $b.arpRows[0] -ceq $arpName -and $b.installs.Count -eq 1 -and $b.installs[0] -ieq (Join-Path $dir $bin) -and $b.menu.Count -eq 1)
    if($Scenario -ne 'normal'){
       $rec.exact_rollback=(($a|ConvertTo-Json -Depth 8 -Compress) -ceq ($b|ConvertTo-Json -Depth 8 -Compress))
       if($rec.exit -eq 0 -or !$rec.exact_rollback) {$rec.gate='FAIL-not-atomic';throw 'NO-GO: failed upgrade must preserve original bytes/ARP'}
    } else {
       $rec.actual_pe=$b.files[$bin]; $rec.expected_pe=$ap[0].exe_sha256
       if($rec.exit -ne 0 -or !$rec.settings_unchanged -or !$rec.one_identity -or $b.values.DisplayVersion[1] -cne '0.1.1' -or $rec.actual_pe -cne $rec.expected_pe -or $b.files['native.json'] -cne $ap[0].info_sha256 -or $b.values.QuietUninstallString[1] -cne ('"'+(Join-Path $dir 'Uninstall.exe')+'" /silent') -or $b.menu[$shortcut][1] -ine (Join-Path $dir $bin)) { $rec.gate='FAIL-real-upgrade';throw 'NO-GO: genuine in-place upgrade failed' }
    }
    if($Scenario -eq 'normal') {
        if(($a.menu|ConvertTo-Json -Compress) -cne ($b.menu|ConvertTo-Json -Compress)){throw 'Historic shortcut changed'}
        if((WaitCode $candidate '/silent') -ne 0){throw 'SDK reinstall failed'}
        $again=Snap
        if($again.arpRows.Count -ne 1 -or $again.installs.Count -ne 1 -or $again.files[$bin] -cne $ap[0].exe_sha256 -or ($again.settings -join ':') -cne ($a.settings -join ':')){throw 'Repeat installation duplicated files or lost settings'}
        $rec.repeat='PASS'
        $un=Join-Path $dir 'Uninstall.exe'
        if ((WaitCode $un '/silent') -ne 0) {throw 'Exact known SDK uninstaller failed'}
        $clock=[Diagnostics.Stopwatch]::StartNew()
        while((Test-Path -LiteralPath $un) -and $clock.Elapsed.TotalSeconds -lt 20){Start-Sleep -Milliseconds 100}
        foreach($p in @($un,$key,(Join-Path $dir $bin),(Join-Path $dir 'native.json'),(Join-Path $menu $shortcut))) {
            if(Test-Path -LiteralPath $p){throw "Owned item remains after SDK uninstall: $p"}
        }
        if((Hash (Join-Path $dir 'my-note.txt')) -cne $a.files['my-note.txt'] -or (Hash $marker) -cne $a.settings[0] -or (Hash $settings) -cne $a.settings[1] -or (Hash $core) -cne $a.settings[2]) {throw 'Unexpected change to user data on removal'}
        $rec.removal='PASS'
    }
    $rec.gate='PASS'
} finally {
    $rec|ConvertTo-Json -Depth 9|Set-Content -LiteralPath (Join-Path $env:RUNNER_TEMP "$slug-gate.json") -Encoding utf8NoBOM
    Write-Host "GATE $Name : $($rec.gate), exit=$($rec.exit), single identity=$($rec.one_identity), settings=$($rec.settings_unchanged), exact rollback=$($rec.exact_rollback)"
}
