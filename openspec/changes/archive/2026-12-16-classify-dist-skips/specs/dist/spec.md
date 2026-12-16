## MODIFIED Requirements

### Requirement: Unknown paths are left alone
**ID**: dist-unknown-paths-are-left-alone
Folders under `dist/` that belong to no known package SHALL be left untouched and reported (the CLI warns on stderr). A foreign symlink or file at `dist/<uuid>` SHALL be reported the same way (in `unmanaged`) and nothing SHALL be written through it; an active package at such a path SHALL be listed in `skipped` with the reason. A recorded linked deployment's managed leaf symlink follows the linked deployment rules. Verified by `a_uuid_path_that_is_not_a_folder_blocks_nothing_else`.

#### Scenario: Namespace path that is a file
- **WHEN** `dist/d135a7cf-1c63-549a-93cb-8f89656b2ced` is a file and `d135a7cf-1c63-549a-93cb-8f89656b2ced` is active
- **THEN** a command on an unrelated package succeeds and leaves `d135a7cf-1c63-549a-93cb-8f89656b2ced` undeployed, while an operation that deploys or removes `d135a7cf-1c63-549a-93cb-8f89656b2ced` fails with `workspace` (transactions-locking, "Managed paths are never followed through symlinks")

#### Scenario: sync-dist with a blocked namespace
- **WHEN** `dist/d135a7cf-1c63-549a-93cb-8f89656b2ced` is a file, `d135a7cf-1c63-549a-93cb-8f89656b2ced` is active and the user runs `sync-dist`
- **THEN** `d135a7cf-1c63-549a-93cb-8f89656b2ced` is in `skipped` ("dist/d135a7cf-1c63-549a-93cb-8f89656b2ced is not a folder") and `sync-dist` fails with `not_deployed` instead of printing `dist/ already holds exactly the active packages.`
- **AND** the first skipped item has kind `BlockedNamespace` and the CLI hint tells the user to remove or rename `dist/d135a7cf-1c63-549a-93cb-8f89656b2ced` and run `gitpm sync-dist` again; advice to uninstall or forget a package whose clone is gone is given only for `CloneMissing`

#### Scenario: Unknown folder
- **WHEN** `dist/custom/` exists and belongs to no package
- **THEN** a mutating command leaves it and the CLI prints `Warning: dist/custom belongs to no known package or is not a folder; left as it is`

### Requirement: Undeployable packages do not block others
**ID**: dist-undeployable-packages-do-not-block-others
An active package whose clone or installed commit is missing SHALL be skipped by reconciliation so it does not block an unrelated command; the CLI SHALL warn `Warning: ID: dist not deployed (REASON)`. Any other deploy error SHALL fail the command. Verified by `a_missing_clone_is_reported_and_blocks_only_its_own_dist` and `skipped_dists_say_structurally_whether_the_clone_is_missing`.

#### Scenario: Clone deleted by hand
- **WHEN** the clone of an active package was deleted and the user enables another package
- **THEN** the enable succeeds and a warning names the package whose dist was not deployed and the way out (install-uninstall, "Removing a package whose clone is gone")

#### Scenario: Advice only for a missing clone
- **WHEN** two skipped items have kinds `CloneMissing` and `CommitMissing`, respectively
- **THEN** the first warning ends `; uninstall or forget ID to drop its record`, the second has no advice

#### Scenario: Typed recovery advice
- **WHEN** a package is skipped
- **THEN** `SkippedDist.kind` serializes as `clone_missing`, `commit_missing`, `blocked_namespace` or `other`, replacing the boolean flag
- **AND** the CLI selects warning advice and the first skipped item's hint by kind independently of the display reason
- **AND** only `CloneMissing` adds uninstall or forget advice, only `BlockedNamespace` suggests clearing the path, and neither `CommitMissing` nor `Other` (including unavailable linked output and missing cached builds) adds a hint
