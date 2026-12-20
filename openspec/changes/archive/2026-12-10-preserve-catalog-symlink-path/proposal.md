## Why

Catalog publication drops the path from dist symlink errors, leaving release authors to locate the offending file.

## What Changes

- Preserve the export error when registering a release or updating a catalog.
- Include the path when hashing a build encounters a symlink.

## Impact

Affects catalog publication diagnostics and build hashing errors.
