## Why

A build installed through the library without a recorded catalog can silently become a Git installation during a single-package update.

## What Changes

- Refuse single-package recorded and release updates for builds without a recorded catalog.
- Preserve explicit transitions to Git.

## Impact

- Affected specs: updates
- Affected code: gitpm library workspace updates
