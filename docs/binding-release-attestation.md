# Binding release provenance (draft; not enabled)

This is an isolated signer proposal. No release workflow calls it, no new
component permission has been granted, and no production signature has been
created. Hub must not authorize it until an independent live end-to-end gate
and explicit review of the immutable signer revision.

## Inputs and outputs

Call the SDK reusable workflow `.github/workflows/release-binding-attest.yml`
at an exact reviewed 40-hex commit, never a moving ref. It has no caller inputs.
It accepts only a push to main in the two official public repositories:

| Component | Repository ID | Caller workflow | Exact Windows evidence |
| --- | ---: | --- | --- |
| Clip | 1491166842 | .github/workflows/windows.yml | binding-evidence-native-preview-clean |
| Срез | 1491166455 | .github/workflows/release.yml | evidence-srez-native-binding-clean |

Organization ID: 367345899. Both producer repositories must retain reviewed
main and protected version tags; a publisher who can change trusted main and
its CI is within this trust boundary. GitHub artifacts associate with a
workflow run, not a cryptographically identified job. The exact known artifact
name, immutable archive ID/hash, same run/source, creation timestamp within
the exact successful hosted Windows job and installed receipt are checked.
These are not a defense against a malicious authorized publisher deliberately
faking its own QA. The reusable workflow does not execute caller files, run any
downloaded installer or select a caller-supplied path.

The caller first completes its existing Windows gates, creates the version tag
targeting the exact source SHA and stages a *draft* containing the normal
installer families and their current checksums. Existing public releases are
refused. Do not publish the draft before signing. Assembly retrieves the exact
same-run native package evidence, checks GitHub repo/run/attempt/job/immutable
artifact, exact package metadata, official draft installer bytes and checksum,
then parses native-setup's authenticated footer and payload without executing
it. The PE digest and size must match the installed Windows proof. The SDK
and Bridge revisions must match the exact source's Cargo.lock. Any mismatch
stops signing, not just claims validation.

A read-only assembly job has no OIDC permission. A separate disposable
Windows Server 2025 job downloads the exact draft installer by numeric asset
ID, checks it, then executes the previously reviewed clean Windows QA
fixture from an immutable historical source revision, not the new caller:
Clip a326821d60a0636df05bcd207c0243fa1360f86e and Srez
50abdd398f0761d18a96ef3b45cf6e9aeb74ff73. It compiles the corresponding fixed
Bridge probe before starting the candidate; the candidate installer and app
are untrusted QA targets, with no release-write, attestation or OIDC
permission and no GH_TOKEN during execution. Tests check actual installed PE
and user choice/ACK lifecycle without inheriting caller test scripts. The
read-only seal job independently retrieves this job's immutable Windows
artifact, matches its exact JSON hash, package identity, source, runs and
attempt, then replaces the preliminary caller proof ZIP/job identifiers
with the actual reusable QA proof.
 
The minimal independent GitHub-hosted signer downloads only this seal job's
immutable artifact ID and checks the expected digest before asking GitHub's
official keyless attestation action to sign a single manifest subject. It
executes no caller code. It self-verifies the resulting bundle with GitHub CLI
and exact source/workflow constraints before uploading only these two small
files. **The draft's signer is hard-disabled (`if: false`)**; no production
caller exists and no OIDC signature has been issued. A hosted non-authorizing
canary must first prove all independent fixture assumptions; then approve
and verify the genuine keyless signer before enabling future production use.

- `native.binding-release.v1.json`: schema + sdk_rev + bridge_rev + proof (exact
  component identity, stable release ID and tag, commit, asset ID/SHA/size,
  installed PE SHA/size, real independent Windows evidence job/run/attempt/artifact ID and ZIP hash).
- `native.binding-release.v1.sigstore.json`: genuine GitHub/Sigstore SLSA v1
  provenance bundle for the SHA-256 of exactly that manifest.

The manifest contains the intended normal-release flag; the signer validates
a *draft* with prerelease=false. It does not claim publication; Hub must verify
current stable public metadata matching every bound identity before granting
live IPC. These fields are not an installation request or a user's hotkey
consent. No installer is attached to the signed manifest artifact.

## Proposed producer migration (not wired)

1. Preserve all currently mandatory build/install/upgrade and Win+V /
   Win+Shift+S tests. Split the publish job into draft stage (contents: write),
   reusable signer call, when approved (contents: read, actions: read,
   attestations: write, id-token: write), finalizer (contents: write). Use the exact reviewed
   reusable workflow commit. The workflow below itself has no publish scope.
2. Finalizer downloads the signer artifact from the same run and verifies
   signature and exact published manifest+asset identities before uploading
   the two metadata attachments. Ensure tag/commit, draft release ID, setup
   asset ID/digest/size and intended ordinary release all match; refuse
   overwritten or partial authority files. Publish only now; anonymously
   re-fetch both signed metadata assets and setup checksum.
3. Independently validate a real hosted Sigstore bundle in Hub. Confirm actual
   issuer, source repository/owner numeric claims, source digest/ref, GitHub-hosted
   runner claim, and the precise immutable signer SAN/digest, rather than
   guessing the cert fields. Verify trusted timestamp, certificate, transparency
   log and signed subject; no self-hosted, PR, branch, fork or unsupported trust
   fallback. The host identity and actual signed-bundle behavior have not yet
   been tested by this draft. Verification must work without installing gh on
   the user's machine.
4. Only then enable new-releases authority in Hub. Old narrow reviewed proof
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
regressions with synthetic nonexecutable PE bytes and no signature. Future
live validation needs a staged test release and a real OIDC/Sigstore attestation,
not a fabricated test signature or a retroactive signature on public Clip/Srez.
