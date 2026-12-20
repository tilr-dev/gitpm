## Why

Origin checks discard their temporary repositories, so repeated commands download unchanged release metadata again.

## What Changes

Share immutable release manifests across workspace commands while resolving mutable refs live. Keep the cache until explicit removal, independently of installed clones.

## Capabilities

### Modified Capabilities
- git-safety: bound origin fetches to missing metadata and define cache identity and lifetime.
- catalog: allow check to populate the cache without changing installed state.

## Impact

The workspace gains a removable manifest-cache/ directory. Installed state, update policy, plugin artifacts and catalog selection stay unchanged.
