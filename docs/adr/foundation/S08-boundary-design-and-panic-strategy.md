# S08 — Boundary Design: Encoding, Batching, Threading, and Panic Strategy

- **Status:** Accepted
- **Date Verified:** 2026-11-26

## Context
Every host language crosses into Rust through `bindings/ffi` (native C-ABI or `wasm32-unknown-unknown`). Chatty per-character full-document copies fail frame budgets, and Rust panics unwinding across FFI cause undefined behavior.

## Decision
- **Encoding & Batching (H-B Confirmed):** Coarse-grained command/intent dispatch returning localized incremental `DeltaPayload` (`upsertedBlocks` + compact `parentPatches`, `SYS-ADR-004`). JSON wire encoding with bounded iterative parser (`CodecLimits`) is default v1; binary wire encoding remains optional for future high-throughput paths.
- **Threading Contract:** Single-owner editor handle (`RavzEditorHandle`); host serializes calls per instance (UI/JS thread).
- **Panic Strategy:** `panic = "unwind"` in release profile (`Cargo.toml`) paired with `std::panic::catch_unwind` at every `extern "C"` entrypoint in `bindings/ffi/src/abi/`, converting any panic to `INTERNAL_PANIC` without unwinding into host C++/Swift/Kotlin/JS. Host discards poisoned handle and recreates from last valid snapshot.

## Evidence
- S-1 (`tests/perf/baselines/phase0-wasm-baseline.json`): W1 p95 `0.034 ms`, W4 (1,000 blocks) p95 `0.051 ms`, `ravz_ffi.wasm` brotli `234,990 B`.
- `spikes/toy-engine --test-panic` and `bindings/ffi/tests/ffi_tests.rs`: panic caught cleanly as structured error.

## When to Revisit
- If WASM bundle budget requires `panic = "abort"` on `wasm32` (with JS `WebAssembly.RuntimeError` catch + instance re-instantiation) while keeping `unwind` on native C-ABI.
