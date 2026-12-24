# Genuine keyless issuer / reusable workflow canary

This branch is not production signing infrastructure. Its caller runs only
on push to the exact SDK probe branch; PR and fork signing are forbidden.
The reusable workflow is pinned to immutable `0eff358be3b84ab7bdb9796a18cbc0f2654a2589` and
signs one constant synthetic file, `native.binding-signing-canary.v1.json`,
with `authority:false` and a schema that MUST NOT be accepted by Hub as
binding authority. It does not check out any caller source, download any
installer, accept caller inputs, create or update any release, change repo
settings, or enable any integration. The separate production signer draft
remains disabled. OIDC and attestation write scopes exist solely for the
single probe job and do not require a long lived credential.

Only use the genuine bundle to test issuer/certificate/trust-root and
source/signer identity handling. Do not pin this *test* signer identity as a
production authorization or treat its metadata as evidence of a release.
No production component permission changes when this succeeds.
