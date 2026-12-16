## Why
An option-like install ref currently triggers a clone before gitpm rejects it. A network failure can mask the argument error.

## What Changes
- Check ref syntax in the library before install contacts the source.
- Continue resolving well-formed refs against the cloned repository.

## Capabilities
### Modified Capabilities
- git-safety: require rejection of option-like install refs before cloning.

## Impact
CLI and FFI callers receive the same early argument error. No public API or workspace format changes.
