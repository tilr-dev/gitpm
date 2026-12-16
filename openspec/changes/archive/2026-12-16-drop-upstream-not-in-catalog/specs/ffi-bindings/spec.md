## MODIFIED Requirements

### Requirement: Catalog verification in records
**ID**: ffi-bindings-catalog-verification-in-records
FFI records SHALL expose `CheckReport.catalogVerified`, `CatalogOverview.verified`, `RevisionChange.detached`, `UnchangedReason.notInCatalog(version)` and `UnchangedReason.catalogUnavailable(reason)`. For protected packages, `check` SHALL compare against the catalog without querying the origin. `update(id, target, detach)` SHALL take the detach flag (default `false`). Verified by `records_convert_field_by_field`.

#### Scenario: Verified catalog from Swift
- **WHEN** a host calls `check(root, location)` for a protected package installed at the verified catalog's latest version `0.2.0` and the origin has tag `v0.3.0`
- **THEN** the report has `catalogVerified` true and the row has `source` `catalog`, `latest` `0.2.0`, `status` `upToDate` and `statusMessage` `up to date`
- **AND** the origin is not queried

#### Scenario: Detach from Swift
- **WHEN** a host calls `update(id, .recorded, detach: true)` on a protected package
- **THEN** the returned `RevisionChange.detached` names the catalog location, and a later `update(id, .recorded)` without a detach on a protected package that stays returns `unchangedReason` `notInCatalog(version)` when the origin is ahead of the catalog
