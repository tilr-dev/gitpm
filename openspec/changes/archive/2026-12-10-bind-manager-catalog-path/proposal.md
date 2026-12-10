## Why

A host can change its working directory after opening a manager. The manager then reads its relative catalog location from the new directory, even though it validated the location in the original directory.

## What Changes

- Resolve the configured local catalog path when opening the manager.
- Document and test catalog browsing and installation after the host changes directory.

## Impact

- Affected specs: catalog
- Affected code: catalog location handling and workspace initialization
