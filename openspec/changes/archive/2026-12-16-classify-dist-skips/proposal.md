## Why

The CLI reconstructs the library's blocked path message. A wording change can silently suppress recovery advice.

## What Changes

- **BREAKING** Replace the missing-clone flag in Rust, serialized reports and FFI records with a four-case kind.
- Keep existing CLI messages and use the kind for package warnings and the first skipped package's hint.

## Impact

Consumers of dist reports must read `SkippedDist.kind` and regenerate bindings. Workspace state is unchanged.
