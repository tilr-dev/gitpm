# ffi-bindings Specification

## Purpose

Defines the UniFFI wrapper `gitpm-ffi` that exposes the library to native hosts (Swift module `Gitpm`, C module `GitpmFFI`, Kotlin package `gitpm`): its surface, error mapping, record conversion and how it is built and distributed.

## Requirements

### Requirement: Binding names
**ID**: ffi-bindings-binding-names
The FFI crate SHALL generate the Swift module `Gitpm` over the C module `GitpmFFI` and the Kotlin package `gitpm` (names in `crates/gitpm-ffi/uniffi.toml`, UniFFI 0.32, proc-macros without UDL), built as `staticlib` and `lib`. Exported objects and records SHALL say "package", never "plugin": `PackageManager`, `InstalledPackage`, `PackageSummary`. Verified by `manager_round_trip_on_empty_workspace` and the Swift generation of `scripts/build-apple.sh`.

#### Scenario: Swift import
- **WHEN** a Swift host links the static library and the generated `Gitpm.swift`
- **THEN** it can `import Gitpm` and call `PackageManager.open(root:options:)`

### Requirement: Manager surface
**ID**: ffi-bindings-manager-surface
`PackageManager` SHALL open with `open(root, ManagerOptions)` and expose every locked workspace operation and plan, including dependency editing. Free functions SHALL include `repositoryPackages`, `editDependency`, `list`, `check`, `readState`, `catalogLinks`, `authCheck`, `browseCatalog`, `catalogRelease`, `describeLostWork` and `uninstallRefusal` (throws `UninstallPlan::refusal`).

#### Scenario: Which calls open the workspace
- **WHEN** a host calls a `PackageManager` method, or one of the free functions `list`, `check`, `readState`
- **THEN** the method works on the opened (locked) workspace, while the free functions read `state.json` without opening, locking or creating it (transactions-locking, "Workspace lock"); `authCheck(source, customSsh)` takes the SSH setting explicitly

#### Scenario: Catalog reads with and without a workspace
- **WHEN** a host needs the catalog overview or the links of one catalog level
- **THEN** `PackageManager.browseCatalog`/`catalogRelease` read the catalog of `ManagerOptions.catalog`, and the free functions `browseCatalog`, `catalogRelease` and `catalogLinks` take an explicit location without opening a workspace

#### Scenario: Install and update targets
- **WHEN** a host calls `install(source, target, package, force)`, `download(source, target, package)` or `update(id, target, detach)`
- **THEN** `install` and `download` take the `InstallTarget` enum `Release`, `Ref(reference)` or `Dev`, and `update` the `Target` enum with the same cases plus `Recorded` (following the recorded mode); the former `Channel` enum is gone

#### Scenario: Round trip
- **WHEN** a host opens an empty workspace through the FFI and lists it
- **THEN** the list is empty and no error is raised
- **AND** this is covered by `manager_round_trip_on_empty_workspace`

#### Scenario: Method names
- **WHEN** Swift bindings are generated
- **THEN** `PackageManager` has `install` (optional `package`, `force`), `installFromCatalog(force)`, `download`, `downloadFromCatalog`, `update`, `updateAllPlan`, `updateAll`, `rollback`, `enable(force)`, `disable(force)`, `forget(force)` (returning `ForgetResult`), `restore`, `uninstallPlan`, `uninstall(confirmed, force)` (`confirmed` the lost-work items the user saw), `fork`, `forkPackages`, `replacePlan`, `replaceCheck`, `replaceResolve`, `replace` (without confirmation), `syncDistPlan` and `syncDist`; `check` is a free function, not a method

#### Scenario: Author operations and catalog writes
- **WHEN** a host needs `init`, `commit`, `remote`, `catalog update` or `catalog register`
- **THEN** free functions expose the same library operations with explicit repository paths, options and structured results, without requiring a workspace

#### Scenario: Fork is a separate operation
- **WHEN** a host uses the fork API
- **THEN** `fork` and `forkPackages` prepare the editable repository without releasing, installing or replacing packages
- **AND** composed fork/release/install/replace and fork resume methods are not exported

#### Scenario: Explicit consistency methods
- **WHEN** a host calls replaceCheck(original, replacement)
- **THEN** it receives the same dependency issues and missing installs as the library, without changing the workspace; replaceResolve explicitly installs missing dependencies without applying the binding

#### Scenario: UUID identity crosses the boundary
- **WHEN** the host selects, forks or replaces a package through FFI
- **THEN** fork takes no namespace and returns fresh UUIDs, and all package references contain UUIDs without name hints

#### Scenario: Explicit fork dependency rewrite
- **WHEN** a host calls `repositoryPackages(directory, root)` or `editDependency(directory, package, edit)`
- **THEN** the free functions return package descriptions with identity, name, provenance, requirements and installation status, or the edited manifest, without opening a workspace
- **AND** the manager exposes dependency edits for installed editable packages with the workspace lock

### Requirement: Errors keep kind and message
**ID**: ffi-bindings-errors-keep-kind-and-message
Library errors SHALL map to the `PmError` enum, one case per kind, each with the full `message` and the library's structured fields (`id` for every error about a package, `LocalChanges.items`, `HasDependents.dependents` and `lostWork`, `IncompatibleReplacement.consumers`, `NotDeployed.sync`); `Other { kind, message }` SHALL carry a kind added to the non-exhaustive library enum later.

#### Scenario: Local changes from Swift
- **WHEN** an unconfirmed uninstall would lose work
- **THEN** Swift receives `PmError.LocalChanges` with the message and the list of items
- Verified by `every_library_error_maps_to_its_own_case_with_the_full_message` and `ids_and_lost_work_items_are_preserved`.

#### Scenario: Undeployed packages from Swift
- **WHEN** `syncDist` leaves an active package undeployed
- **THEN** Swift receives `PmError.NotDeployed` with the message and the `sync` report (what was deployed and removed, and the skipped packages with their reasons), as the CLI prints it

#### Scenario: Update refusal from Swift
- **WHEN** a branch-mode `update` of `d135a7cf-1c63-549a-93cb-8f89656b2ced` is refused because the history diverged
- **THEN** Swift receives `PmError.VersionConflict` whose `id` is `d135a7cf-1c63-549a-93cb-8f89656b2ced` and whose message names it

#### Scenario: Manifest refusal from Swift
- **WHEN** an update of `d135a7cf-1c63-549a-93cb-8f89656b2ced` finds another package ID or rollback finds a mismatched manifest
- **THEN** Swift receives `PmError.InvalidManifest` with `id` `d135a7cf-1c63-549a-93cb-8f89656b2ced` and the complete library message

#### Scenario: Unscoped validation error from Swift
- **WHEN** manifest or version validation fails without a package operation
- **THEN** the error keeps its original message and its optional `id` is absent

### Requirement: Records mirror library results
**ID**: ffi-bindings-records-mirror-library-results
FFI records SHALL convert library results field by field, dropping none: `InstalledPackage` (`active`, `clone`, `path`, metadata), `InstallResult` (`alreadyInstalled`, `available`, `skipped`, `warnings`), `RevisionChange` (`warnings`, `skipped`), every dist report, `CatalogRelease`, `PackageSummary`, `DistSync` (`SkippedDist.kind`), `UpdateAllPlan` (`unchanged`, `skipped`), `ReplacementPlan` (`installedVersion`), `ForgetResult`, `UninstallPlan` (`dependencyConflict`) and fork results.

#### Scenario: Warnings reach the host
- **WHEN** an install skips a broken historical tag and ignores a wrong-typed metadata key
- **THEN** the FFI `InstallResult` carries both in `skipped` and `warnings`, as the CLI prints them; an update past such a tag carries it in `RevisionChange.skipped`, `update all` in `UpdateAllPlan.skipped`

#### Scenario: Fork results
- **WHEN** a host reads `fork` or `forkPackages` results
- **THEN** the records mirror the library fork repository and package data without release/install/replace outcomes, failed steps or pending resume plans

#### Scenario: Partial fork failure
- **WHEN** an ordinary fork operation fails before its editable repository is complete
- **THEN** the host receives the library error with its kind and message rather than a release/install/replace step outcome
- **AND** no install step or pending resume plan is produced

#### Scenario: Dist skip kinds round trip
- **WHEN** a host receives a skipped package and passes the report back
- **THEN** `SkippedDist.kind` preserves `CloneMissing`, `CommitMissing`, `BlockedNamespace` or `Other` independently of the reason text

### Requirement: FFI is not published
**ID**: ffi-bindings-ffi-is-not-published
`gitpm-ffi` SHALL stay `publish = false`, carry the library's version ("Lockstep crates"), skip the MSRV gate and promise no binding stability before 1.0. Apple artifacts SHALL use `scripts/build-apple.sh`, never installing toolchains. Default builds SHALL report and skip missing targets and optionally create an xcframework; `--release` MUST require both Apple targets and xcodebuild, use locked dependencies and fail on missing prerequisites or build errors. Verified by release workflow tests.

#### Scenario: Breaking binding change
- **WHEN** a release renames or removes an FFI method or record field
- **THEN** README "Changed in X.Y" marks it **BREAKING**; no deprecated alias is kept

#### Scenario: One target installed
- **WHEN** only `aarch64-apple-darwin` is installed and a default local build runs
- **THEN** the library is that target's staticlib, not a universal one; `lipo` merges only when both Apple targets were built

#### Scenario: Missing target
- **WHEN** `x86_64-apple-darwin` is not installed and a default local build runs
- **THEN** the script reports the skipped target and builds the rest

#### Scenario: No Apple targets
- **WHEN** neither Apple target is installed
- **THEN** the build fails

#### Scenario: Local artifacts
- **WHEN** a default local build succeeds
- **THEN** it produces the macOS staticlib, `swift/Gitpm.swift` and headers
- **AND** it produces `GitpmFFI.xcframework` only when xcodebuild exists

#### Scenario: Release prerequisites
- **WHEN** a release build lacks `aarch64-apple-darwin`, `x86_64-apple-darwin` or `xcodebuild`
- **THEN** the script fails rather than skipping the missing prerequisite or producing a partial artifact

#### Scenario: Universal release build
- **WHEN** a release build has both targets and `xcodebuild`
- **THEN** it builds both architectures with the locked dependencies and produces the universal xcframework and matching Swift bindings

### Requirement: CLI and FFI parity
**ID**: ffi-bindings-cli-and-ffi-parity
Every CLI command and subcommand SHALL have an FFI equivalent that accepts the same operation parameters and returns the data the CLI prints, so a host never re-implements CLI logic. Author commands and catalog writers SHALL use the same library functions as the CLI. Verified by `ffi_covers_every_cli_command`.

#### Scenario: list with a filter
- **WHEN** a host needs what `gitpm list --provides theme` prints
- **THEN** it calls the free function `list(root, provides)` and gets the same state and `resolved` entries

#### Scenario: Restorable packages
- **WHEN** a host wants to offer `restore` for forgotten packages
- **THEN** `readState(root)` returns the full state view (raw state including `forgotten` and `replacements`, plus `resolved` with `active`) without opening the workspace; it is the only free function for the state

### Requirement: Check report record
**ID**: ffi-bindings-check-report-record
The free function `check(root, catalog)` SHALL return a `CheckReport` record that mirrors the library report field by field: rows (with `status`, message, `source` `catalog`/`origin` and `problem`), the fork `upstream` of each row (with its `source` and `problem`), the replacement bindings and the unsatisfied dependencies, so a host shows what `gitpm check` prints. This adds to "Records mirror library results". Verified by `records_convert_field_by_field`.

#### Scenario: check without a catalog from Swift
- **WHEN** a host calls `check(root, nil)` on a workspace with packages installed from Git
- **THEN** it receives a `CheckReport` whose rows have `source` `origin`, plus the replacement bindings and unsatisfied dependencies the CLI prints

### Requirement: Records carry the recorded mode
**ID**: ffi-bindings-records-carry-the-recorded-mode
FFI records SHALL carry every field the recorded modes add to library results, as the `Mode` and `UnchangedReason` enums. This adds to "Records mirror library results". Verified by `records_convert_field_by_field`.

#### Scenario: Mode fields
- **WHEN** Swift bindings are generated
- **THEN** `InstalledPackage`, `PackageRecord`, `CheckRow`, `RevisionChange` and `InstallResult` have `mode` (`release`, `pinned(reference)`, `branch(name)`), `Revision.mode` is the mode of a `previous` revision, `InstallResult` has `requestedMode`, and `RevisionChange.unchangedReason` and `Unchanged.reason` are `pinned(reference)`, `diverged(branch)`, `branchGone(branch)` or (`updateAll` only) `brokenDependency(dependency, problem)`

#### Scenario: Pinned package from Swift
- **WHEN** a host lists a workspace where `d135a7cf-1c63-549a-93cb-8f89656b2ced` was installed with `--ref v0.1.0` and then calls `update(id, .recorded)`
- **THEN** the listed `InstalledPackage.mode` is pinned to `v0.1.0`, and the returned `RevisionChange` is unchanged with `unchangedReason` `pinned`

### Requirement: Kept-back reasons in records
**ID**: ffi-bindings-kept-back-reasons-in-records
Each `keptBack` entry of the FFI `UpdateAllPlan` SHALL carry the library's `HeldBack.reason` as the `HeldBackReason` enum (`constraints`, `missingDependency(dependency, requirement)`, `noLongerReplaces(original)`) plus its `message`, and each `unchanged` entry the `message` of its `reason`, so a host explains a kept-back or skipped package as `gitpm update all` does. This adds to "Records mirror library results". Verified by `records_convert_field_by_field`.

#### Scenario: Broken consumer from Swift
- **WHEN** `lib` was force-uninstalled while `app` depends on it and a host calls `updateAllPlan`
- **THEN** the plan's `unchanged` has `app` with `reason` `brokenDependency(dependency: "cfbc4d17-8707-5571-853d-c9136a7f9f21", problem: "not installed")` and `message` `dependency cfbc4d17-8707-5571-853d-c9136a7f9f21 is not installed`

#### Scenario: Fork kept back from Swift
- **WHEN** the newest release of a replacing fork no longer declares `replaces` and a host calls `updateAllPlan`
- **THEN** the fork's `keptBack` entry has `reason` `noLongerReplaces(original)` and `message` `no longer replaces ORIGINAL`

### Requirement: Tag warnings in records
**ID**: ffi-bindings-tag-warnings-in-records
The warnings of moved and retracted release tags SHALL reach the host: `RevisionChange.warnings` for `update ID`, and the `warnings` of each `UpdateAllPlan.unchanged` entry for `update all`. This adds to "Records mirror library results". Verified by `records_convert_field_by_field`.

#### Scenario: Retracted release from Swift
- **WHEN** the origin deleted the tag of the installed release and a host calls `updateAll`
- **THEN** the package is in `unchanged` with the warning `installed release ID@V no longer exists on the origin`

### Requirement: Catalog verification in records
**ID**: ffi-bindings-catalog-verification-in-records
FFI records SHALL carry every field protected catalogs add: `CheckReport.catalogVerified`, the status `upstreamNotInCatalog` with `CheckRow.originLatest`, `CatalogOverview.verified`, `RevisionChange.detached`, `UnchangedReason.notInCatalog(version)` and `UnchangedReason.catalogUnavailable(reason)`; `update(id, target, detach)` SHALL take the detach flag (default `false`). Verified by `records_convert_field_by_field`.

#### Scenario: Verified catalog from Swift
- **WHEN** a host calls `check(root, location)` with a catalog whose `catalog.json` has `"verified": true`
- **THEN** the report has `catalogVerified` true, and a protected package whose origin has a release the catalog lacks has status `upstreamNotInCatalog`, `originLatest` that version and `statusMessage` `upstream V not in catalog`

#### Scenario: Detach from Swift
- **WHEN** a host calls `update(id, .recorded, detach: true)` on a protected package
- **THEN** the returned `RevisionChange.detached` names the catalog location, and a later `update(id, .recorded)` without a detach on a protected package that stays returns `unchangedReason` `notInCatalog(version)` when the origin is ahead of the catalog

### Requirement: Major and pre-release flags in records
**ID**: ffi-bindings-major-and-pre-release-flags-in-records
FFI records SHALL carry the version flags of the library results: `RevisionChange.major`, `major` on each `UpdateAllPlan` update entry, and `major` and `prerelease` on each `CheckReport` row. This adds to "Records mirror library results" and "Check report record". Verified by `records_convert_field_by_field`.

#### Scenario: Major update from Swift
- **WHEN** a host updates `d135a7cf-1c63-549a-93cb-8f89656b2ced` from 1.2.3 to 2.0.0
- **THEN** the returned `RevisionChange` has `major` true, as the CLI line ends with ` (major)`

#### Scenario: Pre-release in a check row
- **WHEN** 1.2.0 is installed and the catalog has 2.0.0 and 2.1.0-rc.1
- **THEN** the host's `CheckReport` row has `major` true and `prerelease` `2.1.0-rc.1`

### Requirement: SSH setting in ManagerOptions
**ID**: ffi-bindings-ssh-setting-in-manageroptions
`ManagerOptions` SHALL carry `customSsh` (the library's `Options.custom_ssh`), used for every git command of the opened workspace, and `authCheck(source, customSsh)` and `check(root, catalog, customSsh)` SHALL take the same setting, so a host decides once whether its environment brings its own SSH command. Verified by `records_convert_field_by_field`.

#### Scenario: Host with its own SSH command
- **WHEN** a host that sets `GIT_SSH` for its process opens a `PackageManager` with `customSsh: true` and installs from an SSH URL
- **THEN** gitpm passes no SSH command of its own and git uses `GIT_SSH`, as `authCheck` does

### Requirement: Link capability and status cross the library boundary
**ID**: ffi-bindings-link-capability-and-status-cross-the-library-boundary
**BREAKING**: library and FFI SHALL expose the link operation, structured link descriptors in state/list, and link disposition with optional available version and discovery problem in check/update/update-all. Removal plans SHALL distinguish workspace entries from external targets. Link mode SHALL remain visible when availability is unknown or another problem occurs. CLI SHALL only render library results, without inferring mode or implementing version comparison or discovery policy.

#### Scenario: Host discovers a release for a link
- **WHEN** an FFI client checks or updates a linked package whose source offers a newer release
- **THEN** it receives link mode, the available version and unchanged disposition as structured data, without parsing CLI text

#### Scenario: List without release discovery
- **WHEN** a client lists packages or reads state containing a link record
- **THEN** its result identifies the external target and link mode without requiring a network request

#### Scenario: Thin CLI presentation
- **WHEN** the library reports that version 0.4.0 is available for a dev-linked package
- **THEN** the CLI explicitly reports version 0.4.0 available and that the package is dev-linked and was not updated

### Requirement: Native author operations
**ID**: ffi-bindings-native-author-operations
The free functions `init(directory, name, InitOptions)`, `commit(directory, version, package)` and `setRemote(directory, url)` SHALL call the same scaffold operations as the CLI, without opening a workspace. Options, result fields and library errors SHALL cross the boundary unchanged.

#### Scenario: Author input and result records
- **WHEN** a host uses author operations
- **THEN** `InitOptions` carries `multi` and `release` (defaults false and true); `InitResult` carries ID, canonical repository path, optional folder, version, new-repository flag and optional tag; `CommitResult` carries package, version and tag

#### Scenario: Create and release a multi-package repository
- **WHEN** a host creates a multi-package repository with `release` false, adds another package, then commits a selected package
- **THEN** init returns the generated identities and folders without an initial tag, and commit returns the selected package, version and repository-wide release tag
- **AND** no workspace state is created

#### Scenario: Configure the repository origin
- **WHEN** a host calls `setRemote` twice for a local author repository
- **THEN** the second call replaces the fetch and push origin without contacting the remote

#### Scenario: Invalid release version
- **WHEN** a host commits with an invalid version
- **THEN** the FFI preserves the library's invalid-version error

### Requirement: Native catalog writers
**ID**: ffi-bindings-native-catalog-writers
The free functions `catalogRegister(location, source, reference, package, build, customSsh)` and `catalogUpdate(location, sourcesFile, customSsh)` SHALL use the CLI's library operations with explicit locations. They SHALL preserve library validation, SSH policy, complete publication and update results, without opening a workspace.

#### Scenario: Catalog input and result records
- **WHEN** a host uses catalog writers
- **THEN** optional `CatalogBuild` contains the paired URL and SHA256; registration returns the typed release summary, lossless `releaseJson` with the complete release and warnings
- **AND** update returns the release count, source list, skipped tags with source/name/version/reason, and warnings

#### Scenario: Publish a package with a prebuilt archive
- **WHEN** a host registers a committed package with an explicit reference, package identity and HTTPS build metadata
- **THEN** the result retains the build metadata and complete release data, including custom manifest fields and file digests

#### Scenario: Update source releases
- **WHEN** a host updates a writable catalog from a sources file containing a local repository with valid and mismatched release tags
- **THEN** it receives the count and sources for valid releases, the skipped tag reason, and any publication warnings

#### Scenario: Writer refusals
- **WHEN** a host registers a build with an insecure URL or updates a verified catalog
- **THEN** it receives the same library refusal as the CLI

### Requirement: Command coverage checks native exports
**ID**: ffi-bindings-command-coverage-checks-native-exports
The command coverage test SHALL compare every entry of the CLI `COMMANDS` table with the FFI mapping, without author or catalog-writer exceptions. It SHALL verify that mapped functions exist and carry UniFFI export annotations (directly or on their implementation block). Group entries such as `catalog` and `dependency` SHALL map to their native read or edit API.

#### Scenario: A command lacks a native export
- **WHEN** a new CLI command has no mapping, or a mapped function loses its UniFFI export annotation
- **THEN** the coverage test fails
