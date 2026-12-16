## 1. Protected package check records

- [x] 1.1 Remove the unused status and field from the library and CLI fixtures. Verify the catalog comparison with `check_compares_protected_packages_with_their_catalog`.
- [x] 1.2 Update the UniFFI records, `records_convert_field_by_field`, the Swift scenario and the README breaking change entry. Verify the remaining status conversions in the FFI tests.
- [x] 1.3 Include the changes in the workspace checks with `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and `openspec validate --all --strict`.
