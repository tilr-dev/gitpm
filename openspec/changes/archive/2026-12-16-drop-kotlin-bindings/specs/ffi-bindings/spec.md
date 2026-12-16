## MODIFIED Requirements

### Requirement: Binding names
**ID**: ffi-bindings-binding-names
The FFI crate SHALL generate the Swift module `Gitpm` over the C module `GitpmFFI` (names in `crates/gitpm-ffi/uniffi.toml`, UniFFI 0.32, proc-macros without UDL), built as `staticlib` and `lib`. Exported objects and records SHALL say "package", never "plugin": `PackageManager`, `InstalledPackage`, `PackageSummary`. Verified by `manager_round_trip_on_empty_workspace` and the Swift generation of `scripts/build-apple.sh`.

#### Scenario: Swift import
- **WHEN** a Swift host links the static library and the generated `Gitpm.swift`
- **THEN** it can `import Gitpm` and call `PackageManager.open(root:options:)`
