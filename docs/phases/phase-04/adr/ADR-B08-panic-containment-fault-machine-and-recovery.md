# ADR-B08: Panic Containment, `Ready`/`Faulted`/`Disposed` State Machine & Recovery Cache

- **Status:** Accepted (`2026-12-01`) — *Phase 4 Engineering Addition (`§22`)*
- **Owners:** Safety Machinery (`crates/ravz-api/src/{panic_guard.rs,fault.rs,editor.rs}`)
- **Implements:** `ADR-S08`, `BND-009`, `BND-011`

## Context
Unwinding a Rust panic across `extern "C"` or `wasm32` FFI boundaries is immediate undefined behavior, and continuing to mutate an editor whose invariants may have been interrupted mid-panic risks silent document corruption. At the same time, host applications need a safe way to salvage the last known-good document if an unexpected internal panic ever occurs.

## Decision
1. **Universal panic containment (`catch_panic`):** Every `ravz-api`, `ravz-wasm`, and `ravz-uniffi` entry point wraps execution in `std::panic::catch_unwind`, converting any panic into structured `ApiError` (`INTERNAL_PANIC`, `errorClass: "internal"`). On `wasm32` traps (`WebAssembly.RuntimeError`), `@ravz/wasm` marks `carrier.isTrapped = true` and `resetSharedCarrier()` allows clean module re-instantiation (`§10.4`).
2. **Explicit 3-state per-editor lifecycle (`Ready` -> `Faulted` -> `Disposed`):**
   - An unexpected panic during request execution transitions **only that editor** to `Faulted` (sibling editors remain `Ready`).
   - In `Faulted` state, mutating requests return `EDITOR_FAULTED`, while `export_document` (serving the pre-batch cached valid canonical JSON from `RecoveryCache`), `replace_document` (recovering back to `Ready` on a fresh epoch), `query_capabilities`, and `dispose` remain permitted (`§7.2`).
3. **Compile-time gated `fault_inject` (`§20.2`):** Fault-injection hooks exist only under `#[cfg(any(test, feature = "testing"))]` and are absent from release WASM and `.so`/`.a` binaries.

## Consequences
- Verified across the full `Ready`/`Faulted`/`Disposed` × request-kind matrix in `facade_invariants_and_concurrency_tests.rs`.

## When to Revisit
Extend in Phase 05 to isolate per-plugin panics without faulting the host editor when plugin rollback succeeds.
