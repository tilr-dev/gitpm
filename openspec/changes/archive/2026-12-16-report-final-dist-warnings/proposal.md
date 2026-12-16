## Why

A command can stage the same package twice or discard its export during reconciliation. Reporting every export repeats submodule warnings or warns about files the command never deploys.

## What Changes

- Keep the latest export warnings per package ID.
- Include only warnings for exports the transaction deploys.

## Impact

The CLI and library report fewer misleading warnings. Catalog diagnostics and the report format stay unchanged.

## Out of scope

- Catalog diagnostics, host applications and changes to how packages are deployed.
