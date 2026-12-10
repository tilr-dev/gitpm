## ADDED Requirements

### Requirement: Catalog publication reports dist symlink paths
**ID**: catalog-publication-dist-symlink-paths
`catalog register` and `catalog update` SHALL reject a release with a symlink in its committed distribution with `unsupported` and report the repository-relative path of the symlink.

#### Scenario: Symlink inside dist
- **WHEN** a release selected for publication contains a symlink at `dist/link.js`
- **THEN** publication fails with `unsupported` ("symlinks are not supported: dist/link.js")
