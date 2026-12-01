# ADR-B09: Per-Editor Locking, Lock-Free Callbacks (`BND-007`), Reentrancy (`BND-008`) & Queued Listeners

- **Status:** Accepted (`2026-12-01`) — *Phase 4 Engineering Addition (`§22`)*
- **Owners:** Concurrency & Store (`crates/ravz-api/src/handles.rs`, `packages/core/src/store.ts`)
- **Implements:** `BND-007`, `BND-008`, `Phase 4 §12`, `§13.6`

## Context
Holding a non-reentrant Rust `Mutex` while invoking synchronous host callbacks (`on_geometry`, `on_notify`, `on_entropy`) causes instant deadlocks if the host callback queries another handle, inspects state, or dispatches back into the SDK. Similarly, React/UI store subscribers that call `editor.dispatch(...)` synchronously inside a store notification listener risk state tearing if executed mid-fanout.

## Decision
1. **Per-editor `Mutex` with zero global execution lock:** Separate `HandleId` instances execute concurrently across OS threads without contending on a global lock (`HandleRegistry` locks only briefly for `Arc<EditorSlot>` lookup/insert/remove). Calls targeting the **same** `HandleId` from multiple threads serialize cleanly through `EditorSlot::state`.
2. **Zero locks held during host callbacks (`BND-007`) + atomic reentrancy guard (`BND-008`):** Before invoking `on_geometry` or `on_notify`, `EditorSlot` releases its `Mutex` and sets `in_callback = true` via `AtomicBool::compare_exchange`. Any reentrant call into **that same** `HandleId` fails immediately in `< 1 µs` with `REENTRANT_CALL` (zero deadlock), while calls to sibling handles succeed concurrently. If `dispose()` is requested during a callback, `pending_dispose` defers teardown until the callback returns.
3. **Queued store-listener dispatches in `@ravz/core` (`§13.6`):** If a subscriber calls `editor.dispatch(...)` while `CoreStoreController.isNotifying` is true, `@ravz/core` queues the follow-up command onto `queuedDuringNotify` and flushes it immediately after all current listeners observe a consistent snapshot.

## Consequences
- Proven live under 16-thread C++17 ASan/UBSan stress and reentrant callback tests in `phase4_uniffi_cabi_test.cpp` and `phase4_core_and_wasm.test.mjs`.

## When to Revisit
During Phase 08 React Native Fabric ShadowTree profiling if concurrent read-only snapshot queries warrant `RwLock`.
