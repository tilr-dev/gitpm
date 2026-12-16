## 1. Implementation

- [x] 1.1 Collect export warnings by package ID and report only final deployments. Verify with `cargo test -p gitpm --lib submodule_warnings_ --locked`.
- [x] 1.2 Cover repeated and discarded exports with `submodule_warnings_only_include_the_last_deployment` and `submodule_warnings_exclude_deployments_removed_during_settlement`.
- [x] 1.3 Document how the report handles submodule warnings. Check the README against both dist scenarios.
