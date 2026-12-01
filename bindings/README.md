# Ravz SDK — Foreign-Function Boundary Crates (`bindings/`)

Purpose: Thin, logic-free marshaling crates bridging `crates/ravz-api` to WebAssembly and native host runtimes (`Phase 4 §3.2`, `§13`, `§14`).

## Mandatory Architectural Rules

1. **Depend Exclusively on `ravz-api` (`§3.2` Rule 1):** No crate under `bindings/*` may depend directly on `ravz-doc`, `ravz-editor`, `ravz-render`, or any external third-party crate (`SYS-ADR-001`). Enforced mechanically by `tools/arch-check/allowed-edges.json` and `tools/arch-check/verify-zero-deps.sh`.
2. **Zero Domain Logic (`§3.2` Rule 3):** Bindings perform linear-memory / buffer marshaling, opaque handle plumbing, and host-callback exception catching only. All envelope validation, unit conversion, sequencing, and fault state transitions live in `crates/ravz-api`.
3. **Strict `unsafe` Containment (`§20.2` Rule 4):** Every binding crate sets `#![deny(unsafe_op_in_unsafe_fn)]`, documents every `// SAFETY:` precondition, and is registered in `tools/arch-check/allowed-edges.json` (`unsafeAllowedCrates`).
4. **No Unwinding Across Foreign Frames (`BND-011`):** Every Rust export delegates through `ravz_api::catch_panic` / `RavzRuntime`, and every host callback shim catches host-language exceptions before returning an integer status code into Rust.
5. **Allow-Listed Imports & Exports (`§13.1`, `§14.1`):** WebAssembly imports/exports and native dynamic symbols are verified against committed allow-lists in CI.

## Crates

- `bindings/wasm` (`ravz-wasm`): Pure-`std` `wasm32-unknown-unknown` narrow protocol carrier consumed by `packages/wasm` (`@ravz/wasm`) and `packages/core` (`@ravz/core`).
- `bindings/uniffi` (`ravz-uniffi`): Pure-`std` `RustBuffer` / `RustCallStatus` narrow protocol carrier consumed by generated Swift (`native/ios/Sources/RavzCore`) and Kotlin (`native/android/ravz-core`) bindings.
- `bindings/ffi` (`ravz-ffi`): Legacy C-ABI prototype carrier retained for existing workspace conformance harnesses, rewired over `ravz-api`.
