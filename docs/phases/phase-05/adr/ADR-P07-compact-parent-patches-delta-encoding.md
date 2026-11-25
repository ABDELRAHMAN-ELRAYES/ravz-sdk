# ADR-P07: Compact `O(touched)` `parentPatches` FFI Delta Optimization for Large Parents

- **Status:** Accepted (Phase 05)
- **Context:** Phase 0 profiling of `ravz-ffi-bench` revealed that although `InsertText` on 50,000 blocks took `18.74 µs` across FFI, a single `SplitBlockAtSelection`, `Undo`, or `Redo` took **`24.1 ms` / `23.0 ms`** (violating `PERF-001 < 10 ms`) because `encode_delta` re-serialized all 50,000 root child IDs (~`1.75 MiB` JSON) into `parentChildren["root"]`. In addition, `validate_targeted` in `crates/ravz-doc/src/invariants.rs` cloned every sibling `PositionKey` during parent order checks.
- **Decision:**
  1. In `bindings/ffi/src/wire.rs` (`encode_delta`), when an affected parent exceeds `INLINE_PARENT_CHILDREN_THRESHOLD` (`256` children) and `<= MAX_PARENT_PATCH_ITEMS` (`64`) blocks were inserted/deleted/moved in that parent, emit compact `O(log N)` binary-searched `parentPatches[parentKey] = { remove, insert: [{ id, index }], expectedLen }` instead of full `parentChildren`.
  2. Update `EditorStore.applyDelta` to splice `parentPatches` incrementally while keeping `parentChildren` compatibility for small parents and bulk pastes.
  3. Eliminate unnecessary `PositionKey::clone()` allocations inside `validate_targeted` by borrowing `(&PositionKey, BlockId)`.
- **Consequences:** 50,000-block `SplitBlock` FFI delta wire payload dropped from **`~1.75 MiB` to `1,550 bytes` (`1,100×` reduction)**, and 10,000-block FFI `Split` / `Undo` / `Redo` dropped to **`1.20 ms` / `1.08 ms` / `1.05 ms`**.
- **When to Revisit:** Never unless replacing JSON wire encoding with binary FlatBuffers/Cap'n Proto in a future `ffiAbiVersion`.
