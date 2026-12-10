## Why

Using a hardware-cache flush for gitpm metadata can prevent workspace operations on macOS volumes that reject that operation.

## What Changes

- Use plain `fsync(2)` for transaction and atomic-write syncs on macOS.
- Document the macOS sync method alongside the existing durability rules.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `transactions-locking` specifies the platform sync method.

## Impact

Transaction and atomic-write durability on macOS follows Git's default writeout method. Sync ordering and error propagation are preserved.
