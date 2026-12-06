# ADR-X06: Lock-Free `T2` Handler Execution, Budget Accounting & Rolling Circuit-Breaker Quarantine

**Purpose:** Specify execution tiers (`T1`–`T3`), lock-free snapshot-to-proposal handler semantics, re-entrancy refusal, non-preemptive budget accounting, and rolling fault quarantine (`§6.2`, `§10`, `§15`).

- **Status:** Accepted with unproven mobile-device assumptions (`2026-12-06` — Rust, WASM, and Linux C-ABI ASan/LSan verified; physical iOS ARC and Android ART runs pending Phase 08)
- **Owners:** `crates/ravz-extension::{handlers,isolation}`, `crates/ravz-api/src/ext_bridge.rs`
- **Related:** `ADR-E04`, `ADR-B08`, `ADR-B09`

## Context
Declarative `T1` templates cover static block/mark/inline commands, but extensions such as `acme.timestamp` require host-computed values. Invoking foreign JS/Swift/Kotlin callbacks while holding editor locks risks deadlocks on re-entry, foreign exception unwinding across FFI frames, and runaway faulty handlers degrading the entire editor.

## Decision
1. **Tiered Execution Model (`[Default-D1]`):**
   - `T1` Declarative (`stable` candidate): Pure Rust (`77.7 µs` WASM median, `0` callback crossings).
   - `T2` Host Handlers (`experimental`): Supported in Rust, `@ravz/core` (WASM), and `ravz-uniffi` (Swift/Kotlin/C-ABI) via `HostExtensionService` (`96.8 µs` WASM median, `+19.1 µs` callback overhead).
   - `T3` Rust-Native (`experimental`): Direct `Arc<dyn HandlerPort>` via `RustExtensionPortRegistry`.
2. **Lock-Free Snapshot-In, Validated-Proposal-Out:**
   - `EditorSlot::invoke_unlocked_callback` releases the per-editor `Mutex` and sets `in_callback = true` (`BND-007`) before invoking `HostExtensionService`.
   - Same-handle re-entry fails immediately in `< 2 µs` with `REENTRANT_CALL` -> `EXT-016` (`BND-008`, zero deadlock).
   - Foreign JS/C++/Swift/Kotlin exceptions are caught at the FFI shim (`BND-011`) and returned as `{ status: "fault" }` JSON—never faulting the editor.
   - Returned `ProposedOp`s are validated against `AssembledSchema` (`EXT-012`/`EXT-013`) and committed as a single undoable `TransactionOrigin::Command` step.
3. **Honest Non-Preemptive Budget & Rolling Quarantine (`isolation.rs`):**
   - Synchronous in-process callbacks cannot be preempted mid-call; elapsed `elapsed_us` is checked upon return against provisional `handler_budget_us = 5,000 µs` (`EXT-014` warning + `+1` fault weight).
   - `ExtensionFaultTracker` maintains a `16`-call rolling window; reaching fault weight `>= 3` transitions the extension to `Faulted` (`quarantined: true`), emits `EXT-020`, and disables its dynamic handlers while keeping `T1` schema/views and sibling extensions active until `reenable_extension`.

## Alternatives Considered
- **Async Promise-Based Command Handlers:** Rejected for synchronous editor command dispatch because async gaps race against concurrent user keystrokes and IME composition frames.
- **Faulting the Entire Editor on Handler Panic:** Rejected—a buggy third-party extension must never take down core editing (`ADR-B08` vs per-extension `EXT-020`).

## Consequences
- Verified `0 B` WASM memory growth and `0` ASan/LSan leaks across `10,000` `T2` handler create/invoke/dispose cycles.

## When to Revisit
Promote `T2` handlers from `experimental` to `stable` after Phase 08 physical iOS and Android profiling.
