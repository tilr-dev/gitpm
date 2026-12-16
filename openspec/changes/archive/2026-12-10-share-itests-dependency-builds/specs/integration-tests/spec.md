## ADDED Requirements

### Requirement: Compiled dependencies are shared between source snapshots
**ID**: integration-tests-share-compiled-dependencies
The runner SHALL compile external dependencies once per dependency skeleton (the workspace manifests, `Cargo.lock`, `.cargo/` and `vendor/`) and build purpose, in an immutable layer holding no output of a workspace package, and SHALL seed each source snapshot's target from it. An edit of a workspace crate's code SHALL NOT compile external dependencies again. `rust:build-cache` SHALL check this and SHALL reuse a fixed set of target caches across runs.

#### Scenario: Code edit keeps dependency builds
- **WHEN** a developer edits a source file of a workspace crate and runs the suite again
- **THEN** the build compiles only the workspace packages and takes the external dependencies from the dependency layer

#### Scenario: Dependency layer holds no workspace outputs
- **WHEN** `./itests/dt call cache-regression` builds its controlled workspace with a vendored dependency
- **THEN** the command fails if the dependency layer holds a workspace package's outputs or a snapshot's build compiles the dependency again

#### Scenario: Regression caches do not accumulate
- **WHEN** `./itests/dt call cache-regression` runs repeatedly on one engine
- **THEN** it uses the same two target caches each time and forces its builds without new cache volumes
