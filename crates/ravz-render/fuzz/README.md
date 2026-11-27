# `ravz-render` Structured Fuzz Targets (`§18.3`)

## Status on Current Host

- **Workspace Zero-Dependency Policy (`SYS-ADR-001`):** External crates such as `libfuzzer-sys` and `arbitrary` are prohibited in `Cargo.toml` and `Cargo.lock` by `tools/arch-check/verify-zero-deps.sh`, and this Linux host runs stable `rustc 1.100.0` without a nightly toolchain or `cargo-fuzz` installed.
- **Delivered & Verified:** All seven structured fuzz target entrypoints (`fuzz_build`, `fuzz_update`, `fuzz_apply_patch`, `fuzz_decorations`, `fuzz_selection_fragments`, `fuzz_units`, and `fuzz_semantics`) live in [`targets.rs`](targets.rs) as pure-`std` byte-slice drivers (`&[u8]`) and are compiled and executed over hundreds of deterministic adversarial byte streams in `crates/ravz-render/tests/security_limits_and_fuzz_tests.rs` on every `cargo test` run.

## Running with Nightly `cargo-fuzz` in an Isolated Out-of-Tree Harness

When running coverage-guided fuzzing on a machine with Rust nightly and `cargo-fuzz` outside the zero-dep workspace lockfile:

1. Create a temporary directory `/tmp/ravz-render-fuzz` with a standalone `Cargo.toml` pointing at `crates/ravz-render` (`features = ["testing"]`) and `libfuzzer-sys = "0.4"`.
2. Wrap each entrypoint in `fuzz/targets.rs` with `fuzz_target!(|data: &[u8]| { ... });`.
3. Seed from `tests/security/hostile-inputs/render-corpus.json` and `contracts/vectors/render/` and run:
   ```bash
   cargo +nightly fuzz run fuzz_apply_patch -- -max_total_time=300
   ```
