## ADDED Requirements

### Requirement: Submodule warnings reflect final deployments
**ID**: dist-submodule-warnings-reflect-final-deployments
`DistSync.warnings` SHALL include submodule warnings only from the final deployment of each package in a transaction, once per submodule path, and omit warnings for packages removed during reconciliation.

Verified by `submodule_warnings_only_include_the_last_deployment` and `submodule_warnings_exclude_deployments_removed_during_settlement`.

#### Scenario: Repeated export of one package
- **WHEN** a command stages a package with a submodule at `dist/vendor` twice in the same transaction
- **THEN** the report contains exactly one warning for that package's `dist/vendor`

#### Scenario: Reconciliation discards an export
- **WHEN** a command stages a package with a submodule and reconciliation removes that package's dist in the same transaction
- **THEN** the report contains no warnings from that export
