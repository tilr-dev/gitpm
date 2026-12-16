## Why

The catalog scenario “Protected package with a newer upstream” specifies that
`check` uses only the catalog. The Swift scenario still promises an origin
version that this comparison never retrieves.

## What Changes

- **BREAKING** Remove the unused upstream status and origin version field from
  Rust and Swift check records. Callers must drop the corresponding match or
  switch arm and field accesses and use the catalog comparison in the row.

## Capabilities

### Modified Capabilities

- ffi-bindings: Align the protected package check result with the catalog contract.

## Impact

The Rust library, CLI fixtures, UniFFI bindings, conversion tests and README
change together. CLI output stays the same.

## Non-goals

- Changing how `check` selects a source or how `update` reports a held release.
- Updating host applications.
