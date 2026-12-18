# Synthetic proof of the companion migration transaction

This is Windows QA only. The test target borrows the unchanged file and Installed Apps transaction primitives from the separate SDK rollback review. It does not expose a Setup option, modify Hub, or convert an NSIS installation. The independent, read-only gate for exact real companion releases remains a separate review at `428f759`.

The tests do not start an application, a setup, or either uninstaller. Every executable and shortcut fixture consists of inert bytes. Their absolute paths come only from the random test directory, and the registry fixture is a newly created volatile leaf under the existing HKCU Software key, outside the real Installed Apps tree. The tests are ignored by default and refuse to run outside a GitHub-hosted Windows job. A registration path or command is never used to open a target or start anything.

For each of three synthetic component identities the matrix injects 30 primary failures:

- Immediately before each of seven payload publications (these transitions also cover earlier successful ones), and after all files have been published while Installed Apps is still unchanged.
- Before creating the registry before-image, and after writing and flushing that before-image.
- At each of five snapshot reads and five write-precondition reads from the real volatile Windows registry.
- Immediately before and after each of five real Windows registry writes.

Every failed attempt compares the entire file tree byte for byte, including local and external preferences, unknown files, a foreign target, and the shortcut. It enumerates the whole fake Installed Apps key to compare all names, types and data, including absent values. It then retries against the same path and key and checks the exact new state. Three additional real Windows file-sharing failures hold the previous uninstaller open for reading without delete sharing. Eight ambiguity cases refuse before touching non-owned paths or a previous attempt's work.

This proves fault boundaries for ordinary errors in the file + Installed Apps transaction; the last step is the registry transaction. It does **not** prove power-loss recovery, concurrent corruption during rollback, delayed cleanup, post-commit shortcuts/hooks, or a successful upgrade of an authentic Peek, Find, or Disk release. It does not relax the genuine read-only gate, claim ownership over unknown state, or permit automatically launching a legacy uninstaller. Unknown installations remain untouched; an alternative must be isolated review or explicitly user-led migration with a backup. No release or production activation follows from this test.
