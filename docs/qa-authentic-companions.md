# Genuine historical companion upgrade QA

This branch is for review. It does not publish an installer, merge a branch, or replace a release.
The binary under test is rebuilt with this SDK; it contains the same verified 0.1.1 application
payload from [Path's isolated build](https://github.com/native-rs/path/actions/runs/50258099195).
The existing [public originals](https://github.com/native-rs/path/releases/tag/v0.3.5) are installed
under a fresh hosted Windows profile, not copied from fabricated directories.

- The original pinned SDK candidate passed a normal update to Peek but failed the rollback case
  [with a held uninstaller](https://github.com/native-rs/sdk/actions/runs/50284208658). The app and
  its metadata became 0.1.1 but Installed Apps and its remover remained 0.1.0.
- The transactional candidate then passed the authentic normal, held-file and modified-source
  [Peek tests](https://github.com/native-rs/sdk/actions/runs/50284708531). The normal case includes
  a repeat install, retained user-setting markers, one product and the exact pre-existing shortcut.
- The expanded matrix exercises Peek, Find and Disk, including removal after a successful upgrade.
  Each case uses the product's actual defaults and calls the known setup with its normal silent
  arguments. A retained settings fixture is not a claim about all live configurations.
- The import recognizes only the fingerprinted x64 0.1.0 installers at their known per-user Windows
  default locations and the reviewed 0.1.1 recipes without hooks. It checks all six previously
  installed files and typed registration values; only those files may be adopted, and it verifies the
  actual transaction backups before publishing registration. Unknown installations are refused.
- No old uninstaller or registry-derived command runs. The registry/links/settings are not rebuilt
  from guesses. File locks and mismatches are resolved by refusing or rolling back, not force.
- The Hub 0.6.8 selector is a separate fixture with a simulated future release; a matching name,
  valid GitHub asset digest and real publication are still required for live Hub delivery.
- A forced power interruption, Windows 11 user-device runs, external concurrent registry writers,
  and other installer identities are not validated here. Do not equate this branch with a live release.
