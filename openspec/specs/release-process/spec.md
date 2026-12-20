# release-process Specification

## Purpose

Defines how gitpm itself is developed and released: the dev/main branch flow, required CI checks, release-please versioning, lockstep crates, crates.io Trusted Publishing and prebuilt binaries.

## Requirements

### Requirement: Branch flow
**ID**: release-process-branch-flow
Changes SHALL reach `main` only through a pull request from a task branch off `main`, and nothing SHALL be released from `main`: on the owner's explicit instruction a release branch `release/X.Y` is cut from a commit of `main`, and its fixes SHALL land in `main` first and then be cherry-picked. These rules live in the GitHub rulesets `main`, `release branches` and `release tags` (`gh api repos/OWNER/REPO/rulesets`) and in `.github/dependabot.yml`.

#### Scenario: Protected branches and tags
- **WHEN** someone pushes directly to `main`, force-pushes it or deletes it
- **THEN** the `main` ruleset refuses it: `main` changes only through squash pull requests with linear history and required checks
- **AND** tags `v*` cannot be deleted or moved

#### Scenario: Release branch protection
- **WHEN** someone who is not a repository admin creates `release/0.6` or pushes to it directly
- **THEN** the `release branches` ruleset refuses it: release branches change only through squash pull requests with linear history and are never deleted or force-pushed
- **AND** repository admins may bypass that ruleset, and CI checks on release branches are not required

#### Scenario: Merge without a target
- **WHEN** an agent is told to "merge" without naming a branch
- **THEN** it merges a pull request into `main`

#### Scenario: Dependabot update
- **WHEN** Dependabot proposes a cargo or GitHub Actions update
- **THEN** the pull request's base branch is `main`
- **AND** no update block of `.github/dependabot.yml` sets `target-branch`

#### Scenario: After a release merge
- **WHEN** stable `v0.6.0` is tagged from `release/0.6` and a later fix is needed for 0.6
- **THEN** nothing is merged from `release/0.6` back into `main`
- **AND** the fix is merged into `main` through a pull request first and then cherry-picked into `release/0.6`

### Requirement: Required CI checks
**ID**: release-process-required-ci-checks
Every pull request into `main` or `release/**`, every merge queue group (`merge_group`) and every push to `release/**` SHALL run the checks `fmt + clippy`, `test`, `msrv (core crate)`, `cargo-deny` and `gitleaks`, with tools pinned by version and SHA-256 and actions pinned by commit. A push to `main` SHALL NOT run them. The check names SHALL NOT depend on the event; only `test` SHALL run a fast tier, on pull requests into `main`.

#### Scenario: Check commands
- **WHEN** the checks run
- **THEN** `fmt + clippy` runs `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings`
- **AND** `test` builds every test target and runs the tests with `cargo nextest run --workspace --locked` plus a `gitpm --version`/`--help` smoke test, in the same hermetic Git environment as `cargo test` (`.cargo/config.toml`)
- **AND** `msrv (core crate)` runs `cargo check -p gitpm -p gitpm-cli --all-targets --locked` with Rust 1.92

#### Scenario: Fast tier on a pull request
- **WHEN** a pull request into `main` is opened or updated
- **THEN** every required check reports on it
- **AND** `test` runs the nextest profile `pr`, which leaves out the long scenario tests named in `.config/nextest.toml`

#### Scenario: Full tier in the merge queue
- **WHEN** a merge queue group or a push to `release/**` is checked
- **THEN** `test` runs every test of the workspace: the default nextest profile without a filter, and the doctests

#### Scenario: Merge into main
- **WHEN** the merge queue merges a pull request into `main`
- **THEN** the push to `main` does not start CI, as the queue has already checked that commit

#### Scenario: MSRV break
- **WHEN** a change uses an API newer than Rust 1.92 in `gitpm` or `gitpm-cli`
- **THEN** the `msrv (core crate)` check fails and the PR cannot merge

#### Scenario: Release PR is checked
- **WHEN** a pull request into `release/0.6` is opened or updated
- **THEN** the same checks run on it as on a pull request into `main`
- **AND** `test` runs the full tier, as release branches have no merge queue

### Requirement: Lockstep crates
**ID**: release-process-lockstep-crates
`gitpm`, `gitpm-cli` and `gitpm-ffi` SHALL share one version. CI SHALL set their manifest versions, local `gitpm` dependency versions and workspace lockfile entries from the selected tag before publication or artifact builds, without committing version changes. `gitpm-ffi` SHALL remain unpublished.

#### Scenario: Release PR contents
- **GIVEN** checked-in crate versions differ from the selected tag
- **WHEN** CI prepares stable `v0.6.0` or candidate `v0.6.0-rc.1`
- **THEN** all three crate versions and local dependency and lockfile versions match the tag without its leading `v`
- **AND** locked builds use these versions without changing unrelated dependencies

### Requirement: Prebuilt binaries
**ID**: release-process-prebuilt-binaries
Each stable release and RC prerelease SHALL attach CLI archives for both Apple and Linux architectures and a universal macOS FFI archive with matching Swift bindings, each with a SHA-256 sidecar. Native CLI builds MUST check their version against the tag. Apple builds MUST use strict release mode. Uploads MUST verify checksums and require successful CLI and Apple builds. Build jobs SHALL be read-only; only the asset upload job SHALL receive release asset write permission.

#### Scenario: CLI archive contents
- **WHEN** a release builds CLI assets
- **THEN** it attaches `gitpm-cli-vX.Y.Z-TARGET.tar.gz` and `.sha256` for `aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-unknown-linux-gnu` and `aarch64-unknown-linux-gnu` (glibc 2.35+), holding the `gitpm` binary, licenses and README
- **AND** names match cargo-binstall metadata

#### Scenario: cargo binstall
- **WHEN** a user runs `cargo binstall gitpm-cli`
- **THEN** the prebuilt archive of their target is downloaded from the GitHub Release

#### Scenario: Stable and candidate Apple assets
- **WHEN** a stable release or RC prerelease is built successfully
- **THEN** the matching tagged Apple FFI archive and SHA-256 sidecar are uploaded alongside the CLI archives
- **AND** the archive contains the xcframework and Swift bindings from that same build
- **AND** its name is `gitpm-ffi-TAG-universal-apple-darwin.tar.gz`, with the full tag including `v` and any RC suffix
- **AND** its top-level folder matches the archive basename and contains `GitpmFFI.xcframework` (universal macOS `libgitpm_ffi`), `swift/Gitpm.swift`, `include/` headers and module map, licenses and README

#### Scenario: Apple build failure
- **WHEN** the Apple release build fails, including for a missing target or xcodebuild
- **THEN** the asset upload job does not run

### Requirement: Scoped security-check exceptions
**ID**: release-process-scoped-security-check-exceptions
Security-check exceptions SHALL identify a specific confirmed finding and document
its reason. A synthetic credential used only by a local test server MAY be ignored
by its gitleaks fingerprint. An unmaintained transitive dependency MAY have an
advisory-specific exception when no released upstream update removes it; the
exception SHALL document a dated verification and a removal condition. Other
secrets and advisories SHALL remain subject to the existing checks.

#### Scenario: Loopback Git fixture in history
- **WHEN** gitleaks scans the test-only credential introduced in commit bbe8cf6511b9cb96d858f7c65f046e0c06dc9295 at itests/scenarios/uc_049.py:25
- **THEN** only that finding's fingerprint is ignored
- **AND** unrelated credentials are still reported

#### Scenario: Unmaintained transitive parser without an upstream replacement
- **WHEN** the released UniFFI and Askama dependency tree still requires basic-toml
- **THEN** cargo-deny permits only advisory RUSTSEC-2026-0374 with a documented reason
- **AND** all other advisory checks stay enabled
- **AND** the exception is removed once an upstream update removes basic-toml

### Requirement: Shared release branch orchestration
**ID**: release-process-shared-release-branch-orchestration
The release workflow SHALL delegate release-line version selection, tag validation and GitHub Release creation to `tilr-dev/.github/.github/workflows/release-branch.yml`, pinned by the same immutable commit in `uses` and `workflow-sha`. Callers SHALL retain artifact builds and publication, serialize release runs without cancellation, and trigger on `release/**` branch pushes and `v*` tag pushes excluding `v*-rc.*`.

#### Scenario: A release branch is pushed
- **WHEN** a new commit is pushed to `release/X.Y`
- **THEN** the shared workflow selects `X.Y.0` if the line has no stable tag, otherwise the highest stable patch plus one, and creates `vX.Y.Z-rc.N` with the next candidate number
- **AND** it creates a GitHub prerelease and the caller uploads CLI and Apple archives with checksums
- **AND** crates.io is unchanged and no release PR or generated CHANGELOG is maintained

#### Scenario: Another push and a rerun
- **WHEN** another commit is pushed on the same release line
- **THEN** it receives the next candidate number
- **AND** rerunning a commit already tagged as a candidate reuses its tag

#### Scenario: A stable release is created
- **WHEN** the owner pushes a stable tag from its release line
- **THEN** the shared workflow creates its GitHub Release and the caller publishes crates and artifacts
- **AND** no candidate tag is created

#### Scenario: Invalid branch
- **WHEN** a branch named `release/next` invokes the workflow
- **THEN** it fails before tagging, building or publishing

#### Scenario: A stable commit is rerun
- **WHEN** the pushed branch commit already has a stable tag on its line
- **THEN** no new candidate or candidate build is produced

#### Scenario: Candidate binaries identify the selected version
- **WHEN** a candidate tag is built
- **THEN** `gitpm --version` prints the selected version including its RC suffix
- **AND** crates.io publication is skipped

#### Scenario: Candidate tag does not re-enter the caller
- **WHEN** tilr-bot pushes an RC tag
- **THEN** the tag trigger excludes it

### Requirement: CI scans secrets in the checked commit's history only
**ID**: release-process-ci-scans-secrets-in-the-checked-commit-s-history-only
The `gitleaks` CI check SHALL scan every commit reachable from the checked-out
HEAD, with redacted findings, and SHALL exclude commits reachable only from other
fetched branches. It MUST retain full checkout history and use
`gitleaks git --log-opts=HEAD` for push, pull request and merge queue events.

#### Scenario: Unrelated branch contains a secret
- **WHEN** a push, pull request or merge queue check has a clean HEAD history and a fetched unrelated branch contains a recognized secret
- **THEN** the `gitleaks` check passes without reporting that unrelated secret

#### Scenario: Secret removed from the checked tree
- **WHEN** a recognized secret exists in an ancestor of HEAD but has been removed from the checked tree
- **THEN** the `gitleaks` check fails with a redacted finding

#### Scenario: Checked merge introduces a secret
- **WHEN** the checked pull request or merge queue merge commit includes a parent containing a recognized secret
- **THEN** the `gitleaks` check fails with a redacted finding

### Requirement: A release tag is the release
**ID**: release-process-a-release-tag-is-the-release
A stable tag `vX.Y.Z` created by the owner through `bin/release` SHALL trigger a GitHub Release and publication of `gitpm` followed by `gitpm-cli`. The shared workflow MUST validate that the tagged commit belongs to the matching `release/X.Y` branch before publication. The tag SHALL select the version independently of commit types; pull request titles SHALL NOT require Conventional Commits.

#### Scenario: Stable tag on its release line
- **WHEN** `v0.6.0` is pushed from a commit contained in `release/0.6`
- **THEN** CI sets versions from the tag and reruns fmt, clippy and tests before publishing
- **AND** it publishes version 0.6.0 through crates.io Trusted Publishing (OIDC, environment `crates-io` permitting `v*` tags, no long-lived tokens)
- **AND** it uploads CLI and Apple artifacts to its GitHub Release

#### Scenario: Stable tag outside its release line
- **WHEN** a stable tag points outside the matching release branch or that branch is absent
- **THEN** release validation fails before crates.io publication or artifact upload

#### Scenario: Re-run after partial publish
- **WHEN** `gitpm` was published but `gitpm-cli` failed and the job is re-run
- **THEN** `gitpm` is skipped as already published and `gitpm-cli` is published

#### Scenario: Push to main
- **WHEN** a pull request is merged into `main`
- **THEN** no release is created and nothing is published

### Requirement: Nightly CI run
**ID**: release-process-nightly-ci-run
CI SHALL run every check with the full test tier on `main` once a night and on a manual run (`workflow_dispatch`). Build caches SHALL be saved only where pull requests can restore them: the merge queue SHALL NOT save them, and the nightly run on `main` keeps them warm. A nonrequired Ubuntu `itests` job SHALL additionally run the complete Dagger suite on nightly `main`, manual runs and pushes to `release/**` only, with bounded compilation and test concurrency.

#### Scenario: Nightly run
- **WHEN** the nightly schedule fires
- **THEN** CI checks the head of `main` with every test from the full merge-queue tier and the complete Dagger suite

#### Scenario: Caches for pull requests
- **WHEN** a merge queue group is checked
- **THEN** it restores build caches but does not save them
- **AND** a pull request restores the caches the nightly run saved on `main`

#### Scenario: Dagger job routing
- **WHEN** CI runs on nightly main, workflow_dispatch or a push to release/**
- **THEN** it runs the complete Dagger suite with bounded concurrency on the local engine
- **AND** the CLI matches the module engine version and its download is verified with a pinned SHA-256
- **AND** the itests job is absent from required checks and does not run on pull_request or merge_group

#### Scenario: Reuse the nightly engine cache
- **WHEN** a subsequent eligible run finds a cache saved by a successful nightly run on main
- **THEN** it restores cargo home and source-owned target cache volumes before starting Dagger
- **AND** only successful nightly main runs save the engine cache, after stopping the engine; manual runs and release pushes do not save caches

#### Scenario: Failed Dagger tests retain reports
- **WHEN** a suite run exports results containing failed cases
- **THEN** the job fails and uploads results/ as an artifact for investigation
