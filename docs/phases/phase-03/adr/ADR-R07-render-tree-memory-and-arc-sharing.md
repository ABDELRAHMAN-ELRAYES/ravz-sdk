# ADR-R07: `Arc<BlockNode>` Structural Sharing, Iterative `Drop` & `O(1)` In-Place Session Commit

- **Status:** Accepted
- **Date:** 2026-11-28
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 03 — `crates/ravz-render/src/tree/node.rs`, `crates/ravz-render/src/session/driver.rs`

## Context

`RenderTree` snapshots must be immutable and `Send + Sync`, safe to drop at arbitrary nesting depths on constrained OS thread stacks, memory-bounded (`<= 1 KiB/block`), and capable of `O(1)` single-character typing latency at `100,000` blocks.

## Decision

1. **Structurally Shared `Arc<BlockNode>` & `Arc<str>`:** `BlockNodeHandle = Arc<BlockNode>` and `Run.text: Arc<str>`. Unchanged subtrees share heap allocations across epochs, enabling `O(1)` `Arc::ptr_eq` skips inside `diff_trees`.
2. **Heap-Stack Iterative `Drop`:** Custom `Drop` on `BlockNode` unlinks unique `Arc::try_unwrap` child chains onto an iterative `Vec` worklist—verified on a `3,000`-deep chain inside a `256 KiB` thread stack.
3. **Staged `O(1)` In-Place Session Commit (`TreeUpdate::InPlaceRoots`, `IndexUpdate::Patch`):** On localized edits (`fast_in_place_path_update`), `RenderSession` stages only the `O(|dirty_self| * depth)` rebuilt handles and swaps `state.tree.root[root_pos[&rid]]` + `state.node_index` at the final atomic commit step—avoiding cloning 40,000 root `Arc`s, a 100,000-entry `BTreeMap`, or a 100,000-block `DocumentSnapshot`.

## Alternatives Considered

- **Flat `Vec<BlockNode>` arena with `u32` indices:** Rejected because it complicates `O(1)` subtree handle extraction (`RenderSession::subtree`) and `Arc::ptr_eq` cross-tree diffing.
- **Cloning `prev.tree.root` + `prev.node_index` + `DocumentSnapshot` per update:** Rejected after release benchmarks showed `153,013 µs` p50 at `100,000` blocks (`36,088x` slower than the staged in-place commit at `4.24 µs`).

## Consequences

- **Positive:** `~806 B/block` (`78.8 MiB` at `100k` blocks), `99.9975%` (`39,999/40,000`) root sharing, `4.24 µs` p50 typing at `100k` blocks, and 100% panic/error atomicity.
- **Negative:** Maintaining `root_pos: BTreeMap<BlockId, usize>` adds one pointer-sized map entry per root block (`~40k` entries at `100k` blocks).
- **Trade-offs:** Uses `Arc` atomic reference counts on touched spine nodes (`O(depth)`) to gain lock-free `Send + Sync` subtree sharing.

## When to Revisit

If `< 2 GiB` mobile RAM profiling requires boxing cold fields (`table_grid`, `island`, `placeholder`, `semantics.table`) to shrink `BlockNode` below `512 B/block`.

## Related Decisions & Docs

- [ADR-E02: Localized Rollback Journal](../../phase-02/adr/ADR-E02-localized-rollback-journal.md)
- [ADR-R02: Patch Ops & Economy Reset](ADR-R02-patch-ops-and-hash-gate.md)
- [tests/perf/baselines/phase3-render-baseline.json](../../../../tests/perf/baselines/phase3-render-baseline.json)
