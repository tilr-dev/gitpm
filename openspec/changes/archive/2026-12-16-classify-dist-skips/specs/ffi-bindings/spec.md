## MODIFIED Requirements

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
