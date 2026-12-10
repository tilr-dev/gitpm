## 1. Implementation

- [x] 1.1 Build external dependencies on a stubbed dependency skeleton in an immutable layer and remove workspace package outputs from it
- [x] 1.2 Seed each snapshot's target volume from the layer under the runner's own lock (`gitpmt-cargo`) for the build and clippy
- [x] 1.3 Extend `rust:build-cache` with a vendored dependency, a layer ownership check and fixed target caches
- [x] 1.4 Document the dependency layer in `itests/README.md`
