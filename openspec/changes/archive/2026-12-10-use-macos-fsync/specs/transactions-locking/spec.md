## ADDED Requirements

### Requirement: Sync method follows Git on macOS
**ID**: sync-method-follows-git-on-macos
Transaction and atomic-write syncs SHALL use plain `fsync(2)` on macOS, matching Git's default writeout method, and `File::sync_all` on other platforms.

#### Scenario: Writeout on macOS
- **WHEN** a transaction or atomic write syncs a file or directory on macOS
- **THEN** it calls `fsync(2)` without requesting a hardware-cache flush through `F_FULLFSYNC`

#### Scenario: Sync on other platforms
- **WHEN** a transaction or atomic write syncs a file or directory on a platform other than macOS
- **THEN** it calls `File::sync_all`
