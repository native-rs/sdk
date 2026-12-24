# Binding release provenance (reviewed workflow candidate)

This candidate contains the reusable production-stage signer. Actual component
callers must pin its exact reviewed commit and satisfy their existing release
checks. No component is authorized merely by merging SDK, and no real component
release signature or Hub publication is claimed by this candidate alone.
The independent read-only Windows canaries and a separate genuine synthetic
keyless signing probe have passed; full component draft/promotion and
independent Hub verification remain required.

## Inputs and outputs

Call the SDK reusable workflow `.github/workflows/release-binding-attest.yml`
at an exact reviewed 40-hex commit, never a moving ref. It has no caller inputs.
It accepts only a push to main in the two official public repositories:

| Component | Repository ID | Caller workflow | Exact Windows evidence |
| --- | ---: | --- | --- |
| Clip | 1491166842 | .github/workflows/windows.yml | binding-evidence-native-preview-clean-attempt-N |
| Срез | 1491166455 | .github/workflows/release.yml | evidence-srez-native-binding-clean-attempt-N |

Organization ID: 367345899. Both producer repositories must retain reviewed
main and protected version tags; a publisher who can change trusted main and
its CI is within this trust boundary. Readbacks use only exact
`git/ref/heads/main` and `git/ref/tags/<version>` records with exact ref string,
object type `commit`, and SHA; branch/tag ambiguity or an annotated tag is
refused (no implicit peel). GitHub artifacts associate with a
workflow run, not a cryptographically identified job. The exact known artifact
name, immutable archive ID/hash, same run/source, creation timestamp within
the exact successful hosted Windows job and installed receipt are checked.
These are not a defense against a malicious authorized publisher deliberately
faking its own QA. The signer does not execute caller files, run any downloaded installer or select a caller-supplied path. The separate isolated independent QA job executes only the exact validated candidate package.

The caller first completes its existing Windows gates, creates the version tag
targeting the exact source SHA and stages a *draft* containing the normal
installer families and their current checksums. Existing public releases are
refused. Do not publish the draft before signing. Assembly retrieves the exact
same-run native package evidence, checks GitHub repo/run/attempt/job/immutable
artifact, exact stage producer job and immutable stage ZIP, stage receipt, exact native installer bytes and checksum,
then parses native-setup's authenticated footer and payload without executing
it. The PE digest and size must match the installed Windows proof. The SDK
and Bridge revisions must match the exact source's Cargo.lock. Any mismatch
stops signing, not just claims validation.

A read-only assembly job has no OIDC permission. A separate disposable
Windows Server 2025 job downloads the exact validated stage artifact by immutable artifact ID, checks the receipt and package/sidecar bytes, then executes the previously reviewed clean Windows QA
fixture from an immutable historical source revision, not the new caller:
Clip a326821d60a0636df05bcd207c0243fa1360f86e and Srez
50abdd398f0761d18a96ef3b45cf6e9aeb74ff73. It compiles the corresponding fixed
Bridge probe before starting the candidate; the candidate installer and app
are untrusted QA targets, with no release-write, attestation or OIDC
permission and no GH_TOKEN during execution. The pinned QA harness and
candidate executable share the same disposable Windows runner account. This
isolates credentials and the signing job, but does **not** make the harness
immune to tampering by a fully compromised trusted publisher or a malicious
candidate that intentionally subverts its own tests. Tests check actual installed PE
and user choice/ACK lifecycle without inheriting caller test scripts. The
read-only seal job independently retrieves this job's immutable Windows
artifact, matches its exact JSON hash, package identity, source, runs and
attempt, then replaces the preliminary caller proof ZIP/job identifiers
with the actual reusable QA proof.
 
The minimal independent GitHub-hosted signer downloads only this seal job's
immutable artifact ID and checks the expected digest before asking GitHub's
official keyless attestation action to sign a single manifest subject. It
executes no caller code. It self-verifies the resulting bundle with GitHub CLI
and exact source/workflow constraints before uploading only these two small files. The OIDC/attestation
write scopes are confined to this one Linux job. It signs only the sealed
single-subject manifest and cannot write releases. The independent job and
seal still have read-only permissions. The signer rechecks the exact immutable stage metadata, previous public Latest and current tag/main before and after signing; verified certificate
claims must identify the exact immutable reusable workflow and invocation.
A separate synthetic probe has confirmed these real certificate fields and
Rekor verification, but it is never production authority.

- `native.binding-release.v1.json`: schema + sdk_rev + bridge_rev + proof (exact
  component identity, stable release ID and tag, commit, asset ID/SHA/size,
  installed PE SHA/size, real independent Windows evidence job/run/attempt/artifact ID and ZIP hash, plus `stage_job`, `stage_artifact`, `stage_sha256` (raw ZIP), `stage_receipt_sha256` (raw inner envelope JSON)).
- `native.binding-release.v1.sigstore.json`: genuine GitHub/Sigstore SLSA v1
  provenance bundle for the SHA-256 of exactly that manifest.

The manifest contains the intended normal-release flag; the signer validates
the staged receipt from a distinct write-scoped producer; the independent finalizer verifies actual unpublished draft with prerelease=false. The signer cannot read private draft releases with contents:read and does not request that scope. It does not claim publication; Hub must verify
current stable public metadata matching every bound identity before granting
live IPC. These fields are not an installation request or a user's hotkey
consent. No installer is attached to the signed manifest artifact.

All new authoritative artifacts have the exact `-attempt-N` suffix,
including the final `native-binding-signed-manifest-attempt-N`. The workflow returns `artifact_id`, `artifact_digest` (archive SHA-256),
`manifest_sha`, `bundle_sha`, `signer_sha` (observed certificate digest), and
`attestation_id`. These outputs are not trust anchors. The caller finalizer
must compare the archive/files to their exact returned SHA-256, compare
`signer_sha` and certificate SAN/build signer digest to the **literal**
reviewed immutable `uses: ...@<sha>` pin, and independently verify the
certificate and signed subject using official `gh attestation verify`.
Without all outputs and checks it must refuse promotion. No unsigned fallback.

## Producer migration

1. Preserve all currently mandatory build/install/upgrade and Win+V /
   Win+Shift+S tests. Split the publish job into draft stage (contents: write),
   reusable signer call (contents: read, actions: read,
   attestations: write, id-token: write), finalizer (contents: write). Use the exact reviewed
   reusable workflow commit. The reusable workflow itself has no publish scope.
2. The exact privileged stage job (`publish` Srez, `prepare-draft` Clip) uploads a current `native-binding-stage-attempt-N` ZIP with exactly three root entries: `native.binding-stage.v1.json`, exact native setup EXE, and canonical SHA-256 sidecar. The strict envelope is `{schema,repository_id,component,receipt:{commit,tag,run,attempt,release_id,previous_id,previous_tag,assets:[{id,name,size,digest,state}]}}`. Each asset row is the full write-scoped actual draft snapshot (4 Clip, 6 Srez); native bytes and IDs must match installed proof and canonical checksum. The read-only signer validates the stage archive provenance and current public Latest, not draft API visibility.
3. Finalizer downloads the signer artifact from the same run and verifies
   signature with exact signer SHA, source SHA/ref, issuer, source/owner IDs,
   exact caller workflow, github-hosted runner and run/attempt, and exact
   stage job/archive/inner receipt IDs and raw SHA-256, redownloads and validates actual complete draft asset bytes with its existing write-scoped token, and verifies manifest+asset identities before uploading
   the two metadata attachments. Ensure tag/commit, draft release ID, setup
   asset ID/digest/size and intended ordinary release all match; refuse
   overwritten or partial authority files. Publish only now; anonymously
   re-fetch both signed metadata assets and setup checksum.
4. Independently validate a real hosted Sigstore bundle in Hub. Confirm actual
   issuer, source repository/owner numeric claims, source digest/ref, GitHub-hosted
   runner claim, and the precise immutable signer SAN/digest, rather than
   guessing the cert fields. Verify trusted timestamp, certificate, transparency
   log and signed subject; no self-hosted, PR, branch, fork or unsupported trust
   fallback. The synthetic probe verified real signer/caller certificate fields, but a
   production bundle still needs the real caller release and Hub verification. Verification must work without installing gh on
   the user's machine.
5. Only then enable new-releases authority in Hub. Old narrow reviewed proof
   remains compatible; no unsigned manifest ever new-authorizes IPC. The
   installed receipt/ARP/PID, held paths, exact PE, normal isolated setup
   family and original Bridge path checks remain mandatory. Consent lives
   only in the component; no signature or updater sets it. Missing, foreign,
   expired/unverifiable or stale/replaced metadata means link-only, never
   an automatic owner. Store last known authorized release evidence safely
   and support rollback only to an exact previously verified installation.
   Review trust-root/key rotation and revocation without allowing downloaded
   unsigned keys to expand the trust boundary.

The SDK's existing tests and native-setup migration policy are unchanged.
`python3 tools/test-binding-release-attest.py` runs offline parser/payload/context
regressions with synthetic nonexecutable PE bytes and no signature. The production-stage claim parser tests also exercise stale attempt, foreign
identity, exact ref collision/moved/annotated rejection, wrong signed subject and foreign log. Independent Windows canary
`51516829845` passed Clip 0.9.10 and Srez 0.1.27 with authority:false; genuine
synthetic probe `51518464492` passed official offline verification and is not
production authority. The real end-to-end caller draft/sign/publish/Hub path
must be verified using future versions, not retroactively signing old public
Clip/Srez. A re-run must never consume a previous attempt's artifact; if a
workflow cannot produce fresh unique same-attempt evidence, fail closed and
start a new legitimate run rather than reusing stale data.
