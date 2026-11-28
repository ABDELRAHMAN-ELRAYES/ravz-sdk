# Phase 03 — Verification Report (`ravz-render`)

## 1. Host Environment Inventory

- **OS / Arch:** Arch Linux (`x86_64`, `12th Gen Intel Core i7-12700H`)
- **Rust Toolchain:** `rustc 1.100.0`, `cargo 1.100.0` (no `rustup`, no nightly `cargo-fuzz`, no 32-bit native stdlib target; cached `.cache/rust-wasm-sysroot` compiled for `rustc 1.99.0`)
- **Node.js:** `v26.13.1`
- **Physical Mobile Hardware / Assistive Screen Readers:** None attached to Linux host

## 2. Sub-Phase 3.0 Audit & Scope Alignment

- Verified `crates/ravz-doc` (14 built-in block kinds + `inline.mention`), `crates/ravz-editor`, `crates/ravz-conformance`, `contracts/`, `tools/arch-check/`, `tools/tokens-gen/`, and `tests/perf/`.
- Removed legacy pre-Phase-0 FFI/RN phase documentation folders (`docs/phases/phase-03/legacy-ffi-rn/`, `docs/phases/phase-04/`, `docs/phases/phase-05/`) while preserving runtime compatibility of existing legacy packages (`bindings/ffi`, `packages/react`, `packages/react-native`).
- Added one strictly additive §22.4 seam: `DecorationTarget::Widget { block_id, offset, bias }` in [`crates/ravz-editor/src/plugins/decorations.rs`](../../../crates/ravz-editor/src/plugins/decorations.rs) (+ unit test in `crates/ravz-editor/tests/plugins_tests.rs`).
- Closed Phase 01 `D06` / `ADR-D11` per-block content hash gate in [ADR-R02](adr/ADR-R02-patch-ops-and-hash-gate.md).

## 3. Real Defects Caught & Fixed During Verification

1. **Stale `Arc<BlockNode>` Self-Reuse on In-Place Retag (`fuzz_update` seed=1, step=2):** `fast_in_place_path_update` previously passed `next_index` into `build_subtree_with_reuse` before evicting `id`, reusing the pre-retag `Arc<BlockNode>`. Fixed by scoping `local_reuse` strictly to direct children of `id` and locked by `regression_fuzz_seed_1_in_place_retag_and_delete_backward_rebuilds_dirty_target` + vector `render-update-004`.
2. **`O(N)` Typing Scaling Bottlenecks at `100,000` Blocks (Release Benchmark):** Initial 100k-block typing took `153,013 µs` p50 due to `DocumentSnapshot::capture`, full-tree economy serialization, `BTreeMap` cloning, and `40,000`-entry `Vec<Arc<BlockNode>>` root cloning. Replaced with `TreeUpdate::InPlaceRoots`, `IndexUpdate::Patch`, and an `O(1)` economy lower-bound short-circuit, dropping 100k-block typing to **`4.24 µs` p50** (`36,088x` speedup).

## 4. Executed Gate Matrix (Verified vs Host-Blocked)

| Gate / Check | Status | Result Summary |
| --- | --- | --- |
| `make phase0-check` | **Passed** | 4 meta-schemas + 9 render schemas (pos+neg), 112 error codes, `roles.json`, `semantics.json`, 62 vector files (102 vectors, float-free), 6 token targets, arch enforcement self-tests |
| `make zero-dep-audit` | **Passed** | 0 external crates in `Cargo.toml`/`Cargo.lock`, 0 runtime npm dependencies |
| `make lint` | **Passed** | `cargo fmt --all -- --check` + `cargo clippy --workspace --all-targets -- -D warnings` (0 warnings) |
| `make architecture` | **Passed** | Inward DAG, `#![forbid(unsafe_code)]`, `checkNoGraphicsOrShapingDeps`, pure-`std` isolation |
| `make test` & `make conformance` | **Passed** | All workspace unit/integration/doc tests + 102 conformance vectors (51 `render` vectors with runtime naive-oracle cross-checks) |
| `make ffi-asan` & `make rn-test` | **Passed** | 1,000 lifecycles + 10,000 dispatches with 0 ASan/LSan leaks; 9/9 RN tests |
| Prebuilt Web WASM tests | **Passed** | 6/6 passed against prebuilt `packages/react/wasm/ravz_ffi.wasm` |
| `make bench-core bench-ffi bench-rn` | **Passed** | `4.24–4.26 µs` p50 typing at `100,000` blocks (`O(1)`), FFI & RN bridge benchmarks passed |
| `make wasm` / `release-check` / `bench-web` | **Blocked (host sysroot)** | System `rustc 1.100.0` vs cached `.cache/rust-wasm-sysroot` (`rustc 1.99.0`, `E0514` metadata mismatch) |
| Nightly `cargo-fuzz` & 32-bit native targets | **Not run (host gap)** | 7 fuzz targets executed deterministically in-process (`784` runs); `R-15` tracks nightly/32-bit CI |
| Physical iOS/Android IME & Screen Readers | **Not run (hardware gap)** | Tracked under `R-01`, `R-12`, `R-14` for Phases 06–08 |
