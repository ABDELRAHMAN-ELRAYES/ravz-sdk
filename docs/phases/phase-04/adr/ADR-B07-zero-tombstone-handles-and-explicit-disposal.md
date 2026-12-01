# ADR-B07: `O(1)` Zero-Tombstone Monotonic `HandleRegistry` & Explicit-First Disposal

- **Status:** Accepted (`2026-12-01`) — *Phase 4 Engineering Addition (`§22`)*
- **Owners:** Runtime Facade (`crates/ravz-api/src/handles.rs`, `packages/core`, `RavzCore`, `dev.ravz.core`)
- **Implements:** `BND-006`, `BND-020`

## Context
Passing raw Rust pointers across WASM or FFI risks undefined behavior on use-after-free or forged integers. Conversely, recording every disposed handle ID inside a `BTreeSet<HandleId>` tombstone set causes unbounded `O(N)` heap growth across long-lived processes creating and disposing thousands of editors (measured at `+196 KiB` over `10,000` cycles during initial prototyping).

## Decision
1. **Monotonic non-reused `HandleId(u64)` with `O(1)` retired classification:** `HandleId(0)` is reserved as invalid (`INVALID_ARGUMENT`). Live handles allocate strictly increasing `u64` IDs (`1 .. next_id`) stored in `active: BTreeMap<HandleId, Arc<EditorSlot<T>>>`. When a lookup misses `active`:
   - If `id < next_id`, the handle was previously created and disposed -> return `DISPOSED` (`BND-006`).
   - If `id >= next_id`, the handle was never created -> return `INVALID_ARGUMENT` (`hostile-bnd-forged-handle-007`).
   Zero tombstones are retained after `dispose()`.
2. **Explicit-first host disposal + GC backstop (`§11`):** Every host wrapper (`editor.dispose()` in `@ravz/core`, `editor.close()` in Swift & Kotlin `AutoCloseable`) is idempotent and releases Rust memory immediately. JS `FinalizationRegistry`, Swift `deinit`, and Java `Cleaner` act strictly as diagnostic leak-prevention backstops, never as the primary lifecycle mechanism.

## Consequences & Measured Evidence
- `10,000` WASM `create` + `dispose` cycles (`E4`) exhibit **exact `0` bytes linear-memory growth** after warm-up (`44,564,480 B` -> `44,564,480 B`), and `10,000` C-ABI cycles pass LeakSanitizer with `0` leaked bytes (`BND-020`).

## When to Revisit
Never expected (`u64` monotonic counter cannot wrap in realistic process lifetimes).
