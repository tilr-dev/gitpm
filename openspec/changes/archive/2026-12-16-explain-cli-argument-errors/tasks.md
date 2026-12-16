## 1. Explain invalid positional arguments

- [x] 1.1 Format missing and extra argument errors for all commands. Cover the install example and absence of side effects in `lifecycle.rs`.
- [x] 1.2 Check the usage and help hint in `uc_001` and across the command list in `uc_063`.
- [x] 1.3 Document the diagnostic in the README and align both CLI requirements. Validate with `openspec validate --all --strict`.

## 2. Verify the workspace

- [x] 2.1 Check formatting with `cargo fmt --all --check`, lint with `cargo clippy --workspace --all-targets --locked -- -D warnings` and run `cargo test --workspace --locked`.
