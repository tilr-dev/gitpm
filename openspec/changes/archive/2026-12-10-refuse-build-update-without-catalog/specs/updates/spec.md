## ADDED Requirements

### Requirement: Build updates require a recorded catalog
**ID**: build-updates-require-recorded-catalog
A single-package update of a build with target `Recorded` or `Release` and without detach SHALL return `invalid_argument` with `no catalog configured` if the installation has no recorded catalog. The workspace SHALL remain unchanged.

#### Scenario: Update a build installed without a catalog
- **GIVEN** a build installed with `Manager::install_release` without a catalog
- **WHEN** the caller updates the package with target `Recorded` or `Release` without detach
- **THEN** the update returns `invalid_argument` with `no catalog configured` and preserves the workspace
