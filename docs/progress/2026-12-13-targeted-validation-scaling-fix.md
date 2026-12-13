# 2026-12-13 — `validate_targeted` `O(touched * log N)` Scaling Fix

## Impact
- **CI Runtime Reduction:** Reduced CI workflow runtime by ~2 minutes and eliminated `PERF-001` 50,000-block structural budget flakes on shared CI runners.
- **50,000-Block FFI Structural Ops (`ravz-ffi-bench`, release):**
  - `Split`: `21,896.34 µs` → `132.33 µs` (**~165× faster**)
  - `Undo`: `21,272.86 µs` → `72.32 µs` (**~294× faster**)
  - `Redo`: `21,573.26 µs` → `66.01 µs` (**~327× faster**)
- **50,000-Block Host JS + FFI + Store (`make bench-rn`, `bench_store_and_bridge.mjs`):**
  - `Split`: `26.01 ms` → `2.9792 ms` (budget `< 25.0 ms`)
  - `Undo`: `20.35 ms` → `2.5830 ms`
  - `Redo`: `17.58 ms` → `2.4911 ms`
  - `InsertText p95`: `0.0275 ms`

## Root Cause
`validate_targeted` in `crates/ravz-doc/src/invariants/check.rs` ran on every committed transaction and performed two `O(N)` operations over the entire sibling list of each touched parent:
1. A linear `.contains(&id)` scan over `doc.children_of(block.parent_id)`.
2. A full-bucket `HashSet::with_capacity(children.len())` allocation and sequential scan across all children of `ParentId::Root` (up to 50,000 blocks).

## Resolution
- Replaced `.contains(&id)` with `binary_search_by` on `(position, id)` plus adjacent-neighbor (`idx - 1` and `idx + 1`) parent-parity and strict-ordering checks (`O(touched * log N)`).
- Scoped the full-bucket `HashSet` scan to sibling buckets with `children.len() <= 256`, preserving exhaustive invariant checks for small/medium buckets without incurring `O(N)` per-transaction overhead at 10k–50k scale.
