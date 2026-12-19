# No repository mutation, uploads to a GitHub Release, tag writes or user-machine actions.
$ErrorActionPreference='Stop'
if(!$IsWindows -or !$env:GITHUB_ACTIONS -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted'){ throw 'Hosted Windows only' }
function GitOut($dir,$ref){$r=git -C $dir rev-parse $ref; if($LASTEXITCODE -ne 0){throw "Missing Git object $ref"}; return "$r".Trim()}
function Sha($p){(Get-FileHash -LiteralPath $p).Hash.ToLowerInvariant()}
$app=(Resolve-Path 'app-source').Path; $sdk=(Resolve-Path 'setup-sdk').Path; $rt=(Resolve-Path 'runtime-sdk').Path; $design=(Resolve-Path 'design-source').Path
$ref=GitOut $app HEAD
$runtime=GitOut $rt HEAD; $setup=GitOut $sdk HEAD
if($ref -cne '44b7f81e43a5779762a3c9739a99418d59c27902' -or
   $runtime -cne '464e45acd02f2d439414db23b2709c9f49af5260' -or $setup -cne '1bcb63f9567b8fad8df450b10f1fedee9be642fc' -or
   (GitOut $design HEAD) -cne '2ad196d9a4d106831f4df29f02643071a7b9f803'){throw 'Only immutable reviewed sources'}
if ((GitOut $sdk 'HEAD:crates/native-setup/src/ui.rs') -cne '28c238649f51aefa707e75f24e7af73983ee8665') {throw 'Expected reviewed installer UI: crates/native-setup/src/ui.rs'}
if ((GitOut $sdk 'HEAD:crates/native-setup/src/ui/launch.rs') -cne '63bd14c5211ae8105a552def4f70499e8311f224') {throw 'Expected reviewed installer UI: crates/native-setup/src/ui/launch.rs'}
foreach($tree in 'crates/native-ui','crates/native-contracts','Cargo.lock'){
    if((GitOut $sdk "HEAD:$tree") -cne (GitOut $rt "HEAD:$tree")){throw "Application ABI data differs: $tree"}
}
foreach($n in 'native-ui.v2.json','desktop.v1.json'){
    if((GitOut $design "HEAD:tokens/$n") -cne (GitOut $rt "HEAD:crates/native-ui/tokens/$n")){throw "Design and UI token mismatch: $n"}
}
$helpers=Join-Path $app 'tools/companion-packaging'
$contract=Get-Content -Raw (Join-Path $helpers 'contract.json')|ConvertFrom-Json
if($contract.source.sdk -cne $runtime -or $contract.source.design -cne (GitOut $design HEAD) -or $contract.apps.Count -ne 3){throw 'Wrong source contract'}
$manifest=Join-Path $app 'preview/companions-sdk1/Cargo.toml'
$meta=cargo metadata --manifest-path $manifest --locked --no-deps --format-version 1|ConvertFrom-Json
if($LASTEXITCODE -ne 0){throw 'Cannot validate runtime package'}
$crate=@($meta.packages|Where-Object {$_.name -ceq 'native-path-companions'})
$names=@($crate[0].targets|Where-Object {'bin' -in $_.kind}|ForEach-Object name|Sort-Object)
$deps=@($crate[0].dependencies|Where-Object {$_.name -cin @('native-ui','native-contracts')})
if ($crate.Count -ne 1 -or ($names -join ',') -cne 'Disk,Find,Peek' -or $deps.Count -ne 2 -or @($deps|Where-Object {$_.source -cne "git+https://github.com/native-rs/sdk.git?rev=$runtime"}).Count -ne 0 -or !(Get-Content (Join-Path $app 'preview/companions-sdk1/Cargo.lock') -Raw).Contains("#$runtime")){throw 'Wrong app source/pin/targets'}
$env:CARGO_TARGET_DIR=Join-Path $env:RUNNER_TEMP 'target'
cargo build --manifest-path $manifest --locked --profile fast --target x86_64-pc-windows-msvc --bins
if($LASTEXITCODE -ne 0){throw 'Applications build failed'}
cargo test --manifest-path $manifest --locked --profile fast --target x86_64-pc-windows-msvc --bins
if($LASTEXITCODE -ne 0){throw 'Combined standalone unit tests failed'}
cargo build --manifest-path (Join-Path $sdk 'Cargo.toml') --locked --release --target x86_64-pc-windows-msvc -p native-setup --bin native-setup
if($LASTEXITCODE -ne 0){throw 'Setup build failed'}
$bin=Join-Path $env:CARGO_TARGET_DIR 'x86_64-pc-windows-msvc/fast'; $packer=Join-Path $env:CARGO_TARGET_DIR 'x86_64-pc-windows-msvc/release/native-setup.exe'
$tooling=Join-Path $env:RUNNER_TEMP 'isolated-packer'
$null=New-Item $tooling -ItemType Directory
# The verified app sources keep the original runtime pin. Only a temporary packaging
# recipe points at the corrected setup. Inputs are never rewritten in either checkout.
foreach($script in 'Pack-TestOnly.ps1','verify-packages.py','Check-Clean.ps1'){Copy-Item -LiteralPath (Join-Path $helpers $script) -Destination $tooling}
$contract.source.sdk=$setup
$newContract=Join-Path $tooling 'contract.json'; $contract|ConvertTo-Json -Depth 10|Set-Content $newContract -Encoding utf8NoBOM
$qa=Join-Path $env:RUNNER_TEMP 'sealed-qa'; $hashes=[ordered]@{}
foreach($n in 'Peek','Find','Disk'){$hashes[$n]=Sha (Join-Path $bin "$n.exe")}
$built=Join-Path $env:RUNNER_TEMP 'built.json'; $hashes|ConvertTo-Json|Set-Content $built -Encoding utf8NoBOM
& (Join-Path $tooling 'Pack-TestOnly.ps1') -SourceRoot $app -BinDir $bin -NativeSetup $packer -SdkSourceRoot $sdk -NativeSetupSha256 (Sha $packer) -OutputDir $qa -SourceCommit $ref
python (Join-Path $tooling 'verify-packages.py') $qa $newContract $built $ref
if($LASTEXITCODE -ne 0){throw 'Sealed payload/PE/intent/notice verification failed'}
& (Join-Path $tooling 'Check-Clean.ps1') -CandidatePackages $qa -ExpectedSourceCommit $ref -EvidenceDir (Join-Path $env:RUNNER_TEMP 'clean-smoke') -DisposableVm
$proof=Get-Content (Join-Path $qa 'proof.json') -Raw|ConvertFrom-Json
$out=Join-Path $env:RUNNER_TEMP 'candidate'; $assets=Join-Path $out 'release-assets'; $evidence=Join-Path $out 'evidence'
$null=New-Item $assets,$evidence -ItemType Directory -Force
$rows=@(foreach($a in $contract.apps){
    $r=$a.recipe; $found=@($proof.apps|Where-Object {$_.slug -ceq $a.slug})
    if($found.Count -ne 1 -or $r.version -cne '0.1.2' -or $found[0].setup -cne "$($r.name)-QA-Setup-0.1.2-x64.exe" -or $r.name -cnotin @('Peek','Find','Disk')){throw 'Unknown product/version'}
    $file="$($r.name)-Preview-Setup-0.1.2-x64.exe"; $dst=Join-Path $assets $file
    Copy-Item -LiteralPath (Join-Path $qa $found[0].setup) -Destination $dst
    $digest=Sha $dst; if($digest -cne $found[0].sha256){throw 'Staged asset differs from the verified bytes'}
    "$digest  $file"|Set-Content "$dst.sha256" -Encoding ascii
    [ordered]@{slug=$a.slug; release_name=$file; size=(Get-Item $dst).Length; sha256=$digest; exe_sha256=$found[0].exe_sha256; info_sha256=$found[0].info_sha256}
})
if($rows.Count -ne 3 -or @(Get-ChildItem $assets -File).Count -ne 6){throw 'Proposed delivery must be exactly three installers and their three sidecars'}
[ordered]@{
  schema=1; kind='review-only'; path_source=$ref; runtime_sdk=$runtime; setup_sdk=$setup; design=(GitOut $design HEAD);
  setup_stub_sha256=(Sha $packer); apps=$rows; includes_approved_setup_visual_fix=$true;
  proposed_release=[ordered]@{ repository='native-rs/path'; tag_name='light-v0.3.7'; prerelease=$false; make_latest='false'; published=$false }
}|ConvertTo-Json -Depth 8|Set-Content (Join-Path $evidence 'build.json') -Encoding utf8NoBOM
Copy-Item (Join-Path $env:RUNNER_TEMP 'clean-smoke/results.json') (Join-Path $evidence 'clean.json')
Write-Host 'Exactly six release-shaped files staged for review. No GitHub Release, tag or Latest pointer was created, moved or modified.'
