# Contributing to QuickTransfer

Thank you for helping build QuickTransfer!

## Engineering Rules

1. **Pure Rust Core**: Keep networking, storage, Vault, and cryptography inside shared crates (`unsafe_code = "forbid"`).
2. **Human-Readable Errors**: Always pair failures with an actionable hint instead of leaking raw stack traces.
3. **Zero Warnings**: Every PR must pass:
   ```bash
   cargo test --workspace
   cargo clippy --workspace --all-targets -- -D warnings
   ```
4. **Update State & Knowledge Graph**: Update `PROJECT_STATE.md` and rebuild `graphify-out/` when adding crates, tables, or major architecture flows.

## Pull Request Checklist

- [ ] New behavior includes unit or end-to-end tests (`crates/transfer-core/tests/e2e_engine.rs`).
- [ ] `cargo test --workspace` passes.
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` passes.
- [ ] No runtime files (`*.db`, `*.part`, `*.pem`, `target/`, `test_*_vault/`) are committed.
