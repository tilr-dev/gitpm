## Why

The task tracker now enforces permission to change existing specifications.
The old GitHub Actions check depends on the retired itsaplan service.

## What Changes

- Remove the authorization workflow, shared Python checker, merge diagnostics,
  their tests and fixtures, and their documentation.
- Keep the independent CI tier tests and retire the corresponding authorization
  requirements from the release process.

## Impact

- Affected specs: release-process
- Affected code: GitHub Actions, scripts, and contributor documentation
- Pull requests and merge groups no longer need the itsaplan credential.
