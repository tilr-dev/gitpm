## MODIFIED Requirements

### Requirement: Origin tag lookup is bounded and restricted
**ID**: git-safety-origin-tag-lookup-is-bounded-and-restricted
`check` SHALL use catalog release data for listed sources without querying origin. Otherwise it SHALL validate the source, resolve refs with bounded, allowlisted `ls-remote` and check candidates newest first until a match. Only cache misses SHALL fetch package metadata in a disposable repository with `--depth=1 --filter=blob:none`. All transport input, timeout and SSH bounds SHALL apply. Installed clones and workspace contents outside the manifest cache SHALL remain unchanged.

#### Scenario: Bounds
- **WHEN** `check` reads an origin's tags and branches
- **THEN** git runs with closed stdin, `GIT_TERMINAL_PROMPT=0`, `http.lowSpeedLimit=1`/`http.lowSpeedTime=20`, the batch `core.sshCommand` unless `Options.custom_ssh` is set or the user configured one, the 10-minute kill, `--` before the source, `LC_ALL=C`, the temp dir as cwd (a bare word is never a remote of the caller's repository) and `protocol.allow=never` with `protocol.{file,git,http,https,ssh}.allow=always`

#### Scenario: Source rule
- **WHEN** the source is not a Git URL (`https`, `http`, `ssh`, `git`, `file`, `host:path`, no credentials) or an absolute path, or contains `::`
- **THEN** git is not started; this is covered by `auth::tests::recorded_sources_are_urls_or_absolute_paths_without_helpers`

#### Scenario: Remote helper from a foreign manifest
- **WHEN** an installed fork's `forkOf.source` (or a recorded source) is `ext::sh -c touch% /tmp/pwned`
- **THEN** `check` does not start git for it, nothing is executed, and the row (or upstream) carries `problem` `source not queried: …`
- **AND** even an unvalidated call to the lookup is refused by git (`transport 'ext' not allowed`)

#### Scenario: Local paths stay allowed
- **WHEN** the recorded source is an absolute local path (Git 2.38.1 and later default `protocol.file.allow` to `user`)
- **THEN** the lookup still reads its tags and branches, because the allowlist sets `protocol.file.allow=always` instead of `GIT_PROTOCOL_FROM_USER=0`

#### Scenario: Catalog avoids origin lookup
- **WHEN** a selected catalog lists the installed package source and origin is unavailable
- **THEN** `check` reports the catalog versions and never queries origin

#### Scenario: Partial fallback skips absent packages
- **WHEN** the cache is empty and origin tags are v3.0.0 without the installed ID, v2.0.0 with that ID and v1.0.0 older
- **THEN** fallback shallow-fetches v3.0.0 then v2.0.0 with blob filtering, reads manifests without checking out dist, and stops before v1.0.0

## ADDED Requirements

### Requirement: Workspace release manifest cache
**ID**: git-safety-workspace-release-manifest-cache
Workspace check, install and update SHALL share complete release layouts in manifest-cache/ keyed by recorded Git source and full commit ID. Each entry SHALL include package manifests and paths and persist until explicitly removed. A hit SHALL require no network access for those manifests. Mutable refs SHALL always be resolved against origin before reuse, with no fallback to previously seen refs.

#### Scenario: Commands share immutable metadata
- **WHEN** install, check or update needs a manifest cached by an earlier command for the same source and resolved commit
- **THEN** it reads that manifest locally, even offline, without another metadata fetch
- **AND** any required clone or fetch for installation, ref resolution or package contents still takes place

#### Scenario: Moved or deleted tag
- **WHEN** a cached release tag resolves to another commit on origin
- **THEN** lookup uses the new commit's manifest, fetching it on a miss, without changing installed version policy
- **AND** if the tag disappears it is no longer a candidate, even if its manifest remains cached

#### Scenario: Separate sources
- **WHEN** two sources have the same commit
- **THEN** a cache entry for one cannot satisfy the other

#### Scenario: Cache unavailable
- **WHEN** the cache cannot be written
- **THEN** discovery can still return the manifests it read from Git
- **AND** a partial layout must never be published as a complete cache entry

#### Scenario: Explicit removal
- **WHEN** the last installed clone for a source is removed
- **THEN** its cached manifests remain available independently of installed state
- **AND** deleting the cache causes the next lookup to load the metadata again
