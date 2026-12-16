# Drop Kotlin bindings

## Why

No host uses the Kotlin package, and the generated code does not compile. The supported Swift host uses Gitpm over GitpmFFI.

## What Changes

- Remove the Kotlin package from the binding contract, UniFFI configuration and crate documentation.
- Keep the Swift and C module names and all PmError fields unchanged.

## Impact

The ffi-bindings specification now describes the output of scripts/build-apple.sh. No generation script or host code changes.
