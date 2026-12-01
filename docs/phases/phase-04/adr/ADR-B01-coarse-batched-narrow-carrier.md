# ADR-B01: Coarse-Grained Batched Facade (`ravz-api`) & Five-Function Narrow Carrier

- **Status:** Accepted (`2026-12-01`)
- **Owners:** Runtime & Bindings (`crates/ravz-api`, `bindings/*`)
- **Implements:** `SYS-ADR-003`, `SYS-ADR-004`, `ADR-S08`, `BND-001`, `BND-002`, `BND-017`, `BND-018`

## Context
Fine-grained FFI surfaces (one exported function per block getter, mark toggle, or selection field) multiply maintenance across 5 platforms, leak internal Rust memory layouts, and turn a single user gesture into dozens of FFI crossings. Conversely, binding crates that link directly to `ravz-doc`, `ravz-editor`, or `ravz-render` risk diverging transaction, unit-conversion, or fault-containment behavior across Web, iOS, Android, React Native, and Flutter.

## Decision
1. **`crates/ravz-api` is the sole public Rust runtime facade** (`#![forbid(unsafe_code)]`, zero OS/IO/time imports). Every crate in `bindings/*` (`ravz-wasm`, `ravz-uniffi`, and legacy `ravz-ffi`) is mechanically restricted by `tools/arch-check/` to depend **exclusively** on `ravz-api`.
2. **Five-function narrow carrier ABI:** Every platform binding (`ravz-wasm` and `ravz-uniffi`) exposes the exact same five lifecycle/transport operations—`negotiate`, `create`, `call`, `drain`, and `dispose` (plus cooperative `cancel` on multi-threaded native hosts)—carrying canonical UTF-8 `BatchEnvelope` requests and `BatchResult` responses.
3. **One crossing per user gesture (`BND-018`):** Each `call` accepts an ordered `BatchEnvelope` (with `stop` or `continue` failure policy, idempotent `batchId` replay cache, and nested all-or-nothing `group` rollback via `EditorCheckpoint`) and returns inline results, sequenced `(epoch, seq)` events, and changed `StateSlices` in one crossing.

## Consequences & Measured Evidence
- Single-character typing (`W2′`) executes in **1 boundary crossing** at **`26.5 µs` p50** (Native C-ABI) and **`90.2 µs` p50** (WASM `@ravz/core` including store update), while a 20-request formatting transaction (`W3′`) executes in **1 crossing** (`1.78 ms` p50).
- All `23` release-applicable `skeleton` + `api` conformance vectors produce byte-identical canonical outputs across Rust-native `ravz-api`, WASM `@ravz/wasm`, and Native C-ABI `libravz_uniffi.so` (`BND-017`).

## When to Revisit
Only if Phase 6–8 profiling above `100k` blocks demonstrates serialization bottlenecking that justifies an optional read-only linear-memory view alongside `call`.
