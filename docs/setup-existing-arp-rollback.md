# Existing Installed Apps registration: staged review

This layer extends payload rollback **only when updating an identified existing SDK installation**. It first opens that exact per-user ARP key with query/set access. At publication, the ten values owned by Setup are snapshotted as raw registry type plus bytes (or absence), with a 64 KiB limit per value. No unrelated value or subkey is enumerated or deleted. Before the first registry write the snapshot is recorded inside the exclusive update workspace.

A reported failure reverses only attempted changes, compares prior/current data before restoring, then reverses the payload swap. An unprovable restore stops the update, keeps the recovery data and does not overwrite unrelated changed values. Missing previous keys are not silently recreated as if this were a new install. There is no scheduled service, runtime hook or background worker.

Not covered: first install ARP creation, app-specific registration hooks, shortcut ownership, noncooperating rollback writers, power loss, older NSIS migration or the later uninstall cleanup race. No public release or change in Hub discovery/identity.
