# Proposal: Share compiled dependencies between build source snapshots in itests

## Why

The Dagger runner keys each mutable Cargo target by the digest of the whole build source, so every code edit starts an empty target and compiles all external dependencies again. The cache regression also left two new volumes per run, because a nonce in its sources changed their digest.

## What Changes

- External dependencies are compiled once per dependency skeleton (the manifests, `Cargo.lock`, `.cargo/` and `vendor/`, with stub target roots), in an immutable Dagger layer from which every workspace package's outputs are removed.
- A snapshot's target volume is seeded from that layer before its first build; seeding, the build and copying the outputs hold one lock of the runner (`gitpmt-cargo`), separate from Cargo's own lock.
- `rust:build-cache` adds a vendored dependency and checks that it is not compiled again after a source change and that the dependency layer holds no workspace outputs. Its sources are fixed, so it reuses two target volumes instead of creating two per run.

## Capabilities

### New Capabilities
None.

### Modified Capabilities
- `integration-tests`: new requirement "Compiled dependencies are shared between source snapshots". Existing requirements are unchanged.

## Impact

`itests/src/gitpm_itests/main.py`, `itests/src/gitpm_itests/cache_regression.py`, `itests/README.md`.
