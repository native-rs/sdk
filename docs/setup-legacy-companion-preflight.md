# Exact-fingerprint preflight for legacy companions

`Companion-Setup.exe /check-legacy` is an explicit Windows diagnostic. It does not install, migrate, repair, start or stop components, call an uninstaller, change Installed Apps, read user settings, or write a log. The installer does not call it by default. Hub does not call it in this change. Do not treat its exit code as permission to install or migrate.

| Exit | Meaning |
| --- | --- |
| 0 | This profile has the pinned default-path 0.1.0 NSIS payload for the companion named by this package. The expected Installed Apps values and exact installed bytes match. |
| 2 | Unsupported package identity, uninstaller, invalid package or incompatible arguments. |
| 3 | No record at the known HKCU key and no default-path directory. This is not a general search for earlier installations elsewhere. |
| 4 | Incomplete, inaccessible, modified or ambiguous legacy installation. Do not migrate it or silently install beside it. |

The only reviewed scope is Peek, Find and Disk from the official x64 [Path v0.3.5 release](https://github.com/native-rs/path/releases/tag/v0.3.5). The installed payload was recorded on a disposable [Windows profile](https://github.com/native-rs/path/actions/runs/50257239034) and [recaptured with full hashes and lengths](https://github.com/native-rs/sdk/actions/runs/50262742318). The probe opens the literal expected 64-bit HKCU entry, checks typed fields and exact default paths, and compares all six installed files against pinned lengths and SHA-256 values. A registry command is matched as data and never interpreted. The install path comes from the current user's Windows Known Folder, not an ARP value, environment override or caller-supplied path. Directory links, file links, mismatched data and missing evidence fail closed.

A match only identifies that evidence at the instant of the check. It conveys no ownership of an entire directory, unrecognized user files, settings, shared shortcuts or integrations, and it is not Authenticode validation or an authorization credential. In particular, do not add a generic “run the old uninstaller” fallback. Unknown cases remain untouched. If a separate importer is implemented later, revalidate the evidence in the same file/registry transaction; retain the existing location, exact Installed Apps identity, shortcut and settings; roll back the registration and files together on fault; and prove real upgrades of all three authentic packages through Setup and Hub on disposable Windows before offering them. Until then keep the legacy installation working, or arrange an explicit user-led migration with a backup. This diagnostic alone is never a successful migration.

The isolated [setup-executable test matrix](https://github.com/native-rs/sdk/actions/runs/50263437210) uses the three original installers on a disposable GitHub-hosted Windows image. It compares all Installed Apps value names, types and data, the installed file hashes, and the original shortcut before and after each queried case. The test scripts and legacy downloads are not part of this review branch's normal SDK build.
