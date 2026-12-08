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

### Requirement: Specification change authorization on main
**ID**: release-process-specification-change-authorization-on-main
Pull requests into main SHALL pass spec-change using the shared checker and read-only task credential to enforce intake Spec scope and Dan's authorization. PR authorization SHALL run only from the trusted pull_request_target workflow in main, never from candidate code. On merge_group checks_requested, the workflow SHALL report success as spec-change without repeating PR authorization; queue admission requires green PR checks.

#### Scenario: Existing specification is changed without authorization
- **WHEN** an intake-ready comment declares Spec scope and a pull request removes or changes existing specification lines without a matching spec-change entry from Dan
- **THEN** the check fails and lists the uncovered requirements

#### Scenario: Additions and the task's own change
- **WHEN** a pull request only adds requirements or edits its own change declared by intake
- **THEN** the check passes without an authorization block
- **AND** deltas that modify existing requirements still require authorization

#### Scenario: Authorized changes
- **WHEN** the task is in Review, Supervise, or Merge and every affected existing requirement and foreign change has a matching operation in Dan's spec-change block for this component
- **THEN** the check passes

#### Scenario: Bot impersonates authorization
- **WHEN** an authorization block is posted by a bot instead of Dan
- **THEN** the block does not authorize any changes

#### Scenario: Task predates scope declarations
- **WHEN** the task was created before 2026-10-22T21:02:26Z, is neither Done nor Canceled, and has a trusted intake-ready comment but no Spec scope line
- **THEN** the check passes as a legacy task
- **AND** the cutoff is the landing of the original authorization rule in dev

#### Scenario: Foreign change edited or archived
- **WHEN** a pull request edits or archives another task's change
- **THEN** the matching edit or archive entry from Dan is required

#### Scenario: Task data is unavailable
- **WHEN** the task cannot be identified, its creation date or column is unavailable, or its comments cannot be read completely
- **THEN** the check fails with an actionable error

#### Scenario: Local merge automation
- **WHEN** local merge automation invokes the checker with a repository, base, head, component, and task branch
- **THEN** the same authorization rules and exit status apply as in CI

#### Scenario: Candidate code cannot replace the checker
- **WHEN** a pull request changes checker scripts or workflow definitions
- **THEN** the check still runs the workflow from main, not a workflow file from the pull request
- **AND** the trusted workflow reads candidate Git objects without checking out or executing candidate files
- **AND** the shared checker content is verified against a digest pinned in main's workflow before execution, and a new digest takes effect only through a pull request into main
- **AND** only the checker process receives the read-only task credential

#### Scenario: Malformed scope declaration
- **WHEN** the latest intake-ready Spec scope line is empty or does not identify an own change
- **THEN** the check fails with an error instead of accepting the task as legacy

#### Scenario: A renamed requirement is also modified in a delta
- **WHEN** an own change renames an existing requirement and modifies it under the new name
- **THEN** authorization to rename the original requirement does not authorize modifying it
- **AND** modification authorization is checked against the original requirement name

#### Scenario: A foreign change is rewritten while archived
- **WHEN** a foreign change is archived with altered file contents
- **THEN** both archive and edit authorization are required for that change

#### Scenario: Text is inserted into an existing requirement
- **WHEN** a pull request adds a sentence, scenario, or scenario step inside a requirement already present in main
- **THEN** matching modify authorization for that existing requirement is required
- **AND** adding a separate new requirement remains allowed without authorization

#### Scenario: An active foreign change is edited while copied to archive
- **WHEN** a foreign change is copied unchanged to archive while its active source is modified
- **THEN** both archive and edit authorization are required for that change

#### Scenario: A previous foreign archive is changed while another is created
- **WHEN** a pull request edits or removes an existing foreign archive and creates a new archive copy of the same change
- **THEN** archive authorization for the new copy does not authorize editing the previous archive

#### Scenario: Chained requirement renames retain their original authorization
- **WHEN** an own delta renames an existing requirement through intermediate names and modifies or removes it
- **THEN** the operation requires authorization for the original requirement in main
- **AND** cyclic or ambiguous rename mappings fail the check

#### Scenario: A new requirement takes an existing scenario
- **WHEN** an inserted requirement heading moves existing scenario lines out of a requirement that remains in the specification
- **THEN** the check requires modify authorization for that existing requirement

#### Scenario: Reusing a renamed requirement's former name
- **WHEN** an own delta renames an existing requirement and another requirement takes its former name
- **THEN** each rename remains authorized against its own original requirement in main
- **AND** modifying or removing the first requirement under its new name requires permission for that original requirement

#### Scenario: A requirement's text moves under another existing requirement
- **WHEN** a pull request deletes or moves the heading of an existing requirement so that some of its text or scenarios fall under another requirement already present in main
- **THEN** authorization to remove or modify the requirement whose heading changed does not cover the change
- **AND** modify authorization for the requirement that absorbs the text is required

#### Scenario: Scope declaration names its own change ambiguously
- **WHEN** the latest intake-ready Spec scope line names no change or more than one change inside its own(...) part, or names a change outside it
- **THEN** the check fails with an error instead of treating any other word as the own change

#### Scenario: An existing archive shares the own change name
- **WHEN** a pull request edits an archive that already exists in main under the same change name as the task's own change
- **THEN** the archive is treated as a foreign change and edit authorization is required

#### Scenario: A new capability differs from an existing one only by letter case or Unicode form
- **WHEN** a pull request adds a capability directory whose name equals an existing or another added capability after case folding and Unicode normalization
- **THEN** the check fails with an error instead of treating it as a new capability
- **AND** the same applies when a delta in the task's own change names a capability that differs from an existing one only by letter case or Unicode form

#### Scenario: Branch names cannot select an unavailable or closed task
- **WHEN** the task branch names a nonexistent task or a task in Done or Canceled
- **THEN** the check exits with failure and an actionable error even if no Spec scope line exists

#### Scenario: Missing scope is not proof of legacy status
- **WHEN** a task without Spec scope was created at or after 2026-10-22T21:02:26Z, or has no trusted intake-ready comment
- **THEN** the check exits with failure instead of granting a legacy exception

#### Scenario: Grants expire outside the review lifecycle
- **WHEN** a task outside Review, Supervise, and Merge contains Dan's authorization block
- **THEN** the block grants no permission to modify existing requirements or foreign changes
- **AND** additions and edits of the declared own change that need no grant remain permitted
- **AND** a fresh invocation after the task enters Review, Supervise, or Merge evaluates its grants

#### Scenario: Offline task metadata
- **WHEN** local verification supplies a trusted export containing the issue metadata and complete comment activity
- **THEN** the same existence, creation date, closed-state, scope, and grant-lifetime rules apply
- **AND** a comments-only array or metadata naming a different task fails with an actionable error

#### Scenario: Merge queue requests the required check
- **WHEN** GitHub sends merge_group checks_requested for queued pull requests
- **THEN** the spec-change job reports success without reading pull_request fields, fetching candidate trees, downloading checkers, or accessing the task credential
- **AND** PR authorization still runs on pull_request_target and fails for unauthorized specification changes

### Requirement: Specification merge readiness diagnostics on main
**ID**: release-process-specification-merge-readiness-diagnostics-on-main
Before fetching a pull request test merge for specification authorization, the trusted check SHALL read the pull request through the GitHub API with pull-requests read permission. It SHALL distinguish a conflict with main from a pending or stale merge result, and SHALL inspect candidate Git objects without executing candidate code.

#### Scenario: Pull request conflicts with main
- **WHEN** the API reports mergeable false for a head SHA matching the requested candidate SHA
- **THEN** the check fails immediately with a conflict diagnostic naming the task branch and instructing the author to merge main with `git merge main` and push
- **AND** it does not advise re-running the job

#### Scenario: GitHub is still computing the merge
- **WHEN** mergeable is null or the fetched merge commit does not have the requested candidate SHA as its second parent
- **THEN** the check waits and reads the API again for up to approximately 60 seconds
- **AND** it proceeds automatically once the API head SHA matches the requested candidate SHA, mergeable is true and the merge commit has the requested candidate SHA as its second parent
- **AND** it uses the first parent of that verified merge as the comparison baseline

#### Scenario: API response describes a stale head
- **WHEN** the API head SHA differs from the requested candidate SHA
- **THEN** the check treats that response as stale and reads the API again within the existing deadline
- **AND** it does not interpret its mergeable value as the candidate's conflict or readiness

#### Scenario: Command fails
- **WHEN** the API or Git command fails or times out
- **THEN** the check fails with a diagnostic identifying the command and preserving its error output

#### Scenario: Merge result remains stale
- **WHEN** the merge result remains pending or stale until the wait deadline
- **THEN** the check fails with the diagnostic that GitHub has not updated the merge result and advises re-running the job

#### Scenario: Deterministic regression coverage
- **WHEN** merge readiness decisions are tested
- **THEN** API responses, fetched parents, elapsed time and waits are controlled by fixtures without real waiting
- **AND** coverage includes a pending result becoming current, an immediate conflict, a stale API head becoming current, and stale results reaching the deadline

### Requirement: Specification authorization respects requirement boundaries
**ID**: release-process-specification-authorization-respects-requirement-boundaries
The specification change checker SHALL end a requirement's ownership at a Markdown heading of the same or higher level. A trailing section outside requirements SHALL NOT be attributed to the preceding requirement.

#### Scenario: Add a requirement before an unchanged trailing section
- **GIVEN** an existing requirement followed by a `## Notes` section
- **WHEN** a new requirement is inserted before that unchanged section without changing existing requirement content
- **THEN** the checker reports no uncovered modification of the existing requirement

#### Scenario: Higher and same-level headings end ownership
- **WHEN** a heading of level one, two or three follows a requirement
- **THEN** the heading and following text are outside that requirement
- **AND** a subsequent requirement heading starts a new owner

#### Scenario: Existing scenarios remain protected
- **WHEN** a new requirement takes a scenario from an existing requirement
- **THEN** the checker still requires modify authorization for the existing requirement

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
