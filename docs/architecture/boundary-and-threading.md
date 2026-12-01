# Boundary Protocol, Safety & Threading Architecture

**Status:** `Implemented` (`crates/ravz-api`, `bindings/wasm`, `bindings/uniffi`, `packages/wasm`, `packages/core`, `native/ios/Sources/RavzCore`, `native/android/ravz-core`).

---

## 1. Architectural Law: One Facade, Thin Carriers (`§3.2`, `ADR-B01`)

Every host binding (`ravz-wasm`, `ravz-uniffi`, and legacy `ravz-ffi`) depends **exclusively** on `crates/ravz-api` (enforced by [verify-architecture.sh](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/tools/arch-check/verify-architecture.sh) and [verify-phase0-rules.mjs](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/tools/arch-check/verify-phase0-rules.mjs)). Carriers contain zero domain, diffing, unit-conversion, or transaction logic.

```text
  Host Platforms (@ravz/core, Swift RavzCore, Kotlin dev.ravz.core, Phase 7 RN, Phase 9 Flutter)
        │
        │  5-Function Narrow Carrier (negotiate, create, call, drain, dispose [+ cancel])
        ▼
  Thin Binding Carriers: bindings/wasm (wasm32)  |  bindings/uniffi (C-ABI RustBuffer/RustCallStatus)
        │
        │  Canonical UTF-8 JSON BatchEnvelope / BatchResult (Protocol v1.0)
        ▼
  crates/ravz-api (#![forbid(unsafe_code)], HandleRegistry, PanicGuard, LifecycleState, EventStream)
        │
        ├──► crates/ravz-render (RenderSession, RenderTree, PatchOp, SelectionView)
        ├──► crates/ravz-editor (EditorEngine, EditorCheckpoint, Command, InputIntent)
        └──► crates/ravz-doc    (Document,Bounded JSON Codec, AtomicCancellationToken)
```

---

## 2. Per-Platform Threading & Reentrancy Rules (`§12`, `ADR-B09`)

| Target | Execution Model | Same-Handle Concurrent Calls | Cross-Handle Concurrent Calls | Reentrant Call Inside Callback (`on_geometry` / `on_notify`) | Cross-Thread `cancel` |
| --- | --- | --- | --- | --- | --- |
| **Web (`@ravz/core` + WASM)** | Single-threaded main or Web Worker event loop | Impossible on single JS thread; store listener dispatches queued via `CoreStoreController` (`§13.6`) | Independent handles in same WASM instance | Immediately rejected with `REENTRANT_CALL` (`BND-008`) | Cooperative `cancel` request |
| **iOS (`RavzCore` Swift)** | `@unchecked Sendable` handle with `NSLock` close fence + Rust `EditorSlot` `Mutex` | Serialized safely by per-slot `Mutex` | Parallel (zero global execution lock) | Immediately rejected with `REENTRANT_CALL` (`BND-008`); sibling handles succeed (`BND-007`) | Non-blocking `ravz_uniffi_cancel` |
| **Android (`dev.ravz.core` Kotlin)** | Thread-safe JNA `Native.load` + `AtomicBoolean` `Closeable` + Rust `EditorSlot` `Mutex` | Serialized safely by per-slot `Mutex` | Parallel (zero global execution lock) | Immediately rejected with `REENTRANT_CALL` (`BND-008`); sibling handles succeed (`BND-007`) | Non-blocking `ravz_uniffi_cancel` |
| **React Native / Flutter (Readiness)** | UI thread + JS/ShadowTree thread or Dart main isolate + helper isolates | Serialized safely by per-slot `Mutex` | Parallel | Immediately rejected with `REENTRANT_CALL` (`BND-008`) | Non-blocking `ravz_uniffi_cancel` |

### Lock-Release & Callback Discipline (`BND-007`, `BND-008`, `BND-011`)

```text
  Host Thread ──► call(handle, batch)
                     │
                     ├─ 1. Acquire EditorSlot::state Mutex; inspect state / execute mutations; RELEASE Mutex
                     ├─ 2. Set in_callback = true (AtomicBool AcqRel — ZERO Mutex held!)
                     ├─ 3. Invoke host callback (on_geometry or on_notify)
                     │       ├─ Host throws exception? ──► Caught in JS/Swift/Kotlin/C++ shim ──► return -1 ──► HOST_CALLBACK_FAILED
                     │       ├─ Callback calls SAME handle? ──► in_callback == true ──► instant REENTRANT_CALL (no deadlock)
                     │       ├─ Callback calls OTHER handle? ──► Acquires other slot's Mutex ──► OK
                     │       └─ Callback calls dispose(handle)? ──► Sets pending_dispose = true
                     ├─ 4. Set in_callback = false; if pending_dispose == true ──► finalize_dispose()
                     └─ 5. Validate callback answer (epoch, BlockId, UTF-8 boundary — BND-019) under fresh short lock
```

---

## 3. Editor Lifecycle, Fault Containment & Recovery (`§7.2`, `§10`, `ADR-B08`)

```text
                  create()
                     │
                     ▼
              ┌─────────────┐
              │    Ready    │◄── replace_document() (fresh epoch reset)
              └──────┬──────┘
                     │
        ┌────────────┴──────────────────────────┐
        │ Contained internal panic (BND-011)    │ dispose() / close()
        ▼                                       ▼
 ┌─────────────┐                         ┌─────────────┐
 │   Faulted   │──── dispose() / close()►│  Disposed   │ (Terminal; idempotent repeat dispose -> OK;
 └─────────────┘                         └─────────────┘  any call/drain -> DISPOSED)
   Permits ONLY:
   • export_document (serves pre-batch RecoveryCache JSON)
   • replace_document (transitions back to Ready)
   • query_capabilities
   • dispose
   All other requests -> EDITOR_FAULTED
```

---

## 4. Memory Ownership & Disposal Rules (`§11`, `ADR-B07`)

1. **Zero Raw Pointers on Wire:** Handles are monotonic `u64` decimal strings (`1, 2, ...`). `HandleId(0)` and `id >= next_id` fail with `INVALID_ARGUMENT`; retired `id < next_id` fails with `DISPOSED` using `O(1)` comparison and **zero retained tombstones**.
2. **Buffer Ownership:**
   - **WASM (`bindings/wasm`):** Host allocates input slice via `ravz_wasm_alloc`, copies UTF-8, calls `ravz_wasm_*`, reads `WasmResultBuf`, and frees both buffers in `finally` blocks (`ravz_wasm_dealloc` + `ravz_wasm_result_free`).
   - **Native (`bindings/uniffi`):** Inputs are created via `ravz_uniffi_rustbuffer_from_bytes` and consumed by Rust (`into_string_and_free`, even on invalid handle or panic); returned `RavzRustBuffer` and `error_buf` are freed once via `ravz_uniffi_rustbuffer_free`.
3. **Explicit-First Disposal:** Host callers must invoke `editor.dispose()` (`@ravz/core`) or `editor.close()` / `use {}` (Swift / Kotlin). `FinalizationRegistry`, `deinit`, and `Cleaner` exist strictly as last-resort leak backstops.
