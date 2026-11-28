# ADR-R10: Derived List Ordinals, Property-Matrix/Container Tables & Incremental Dependency Closure

- **Status:** Accepted
- **Date:** 2026-11-28
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 03 — `crates/ravz-render/src/derive/{list.rs,table.rs,context.rs}`

## Context

List ordinals (`1.`, `2.`, `a.`, `i.`), list set coordinates (`pos_in_set`, `set_size`), nesting depths, and table cell/header coordinates are derived semantics that depend on sibling and ancestor context. Recomputing them globally breaks `O(1)` typing, while missing downstream sibling updates breaks `REN-005` (`incremental == build_full`).

## Decision

1. **Contiguous Sibling List Runs (`derive/list.rs`, `REN-013`):** Adjacent siblings with identical `ListFamily` (`Bullet`, `Numbered`, `Todo`) form one run; non-matching siblings break the run; `numbered_list_item.start` (`1..=u32::MAX`) overrides the ordinal mid-run; `MarkerStyle` cycles by list ancestor depth (`Decimal -> LowerAlpha -> LowerRoman`, `Disc -> Circle -> Square`, `Checkbox`).
2. **Dual Table Derivation (`derive/table.rs`):** `core.table` (`PropertyMatrix`) derives `DerivedTableGrid` with 0-based `row_index`/`col_index`, 1-based counts, `row_span = col_span = 1`, and `is_header_row`; malformed/ragged recovered tables set `degraded_fallback = true` and emit `REN-013` without panicking. `ContainerTable`/`ContainerRow`/`ContainerCell` provide the v2 block-cell seam.
3. **Exact `compute_dependency_closure` (`derive/context.rs`):** Pure text/mark edits produce an empty closure (`O(1)`); structural/kind/`start`/table-header mutations compute the exact affected sibling runs and subtrees.

## Alternatives Considered

- **Storing `ordinal` inside `Block.properties`:** Rejected because inserting 1 item at the head of a 500-item list would dirty 500 persisted blocks in undo history and sync.
- **Formatting localized marker strings inside Rust:** Rejected; platforms format `Marker` descriptors using native locale rules (`ADR-R01` permitted difference #3).

## Consequences

- **Positive:** `O(1)` closure on typing; `165.96 µs` p50 for 50-item list head insert ripple; verified continuously against `O(N^2)` `naive_list_ordinals`.
- **Negative:** Inserting at the head of a `k`-item list necessarily emits `k` `BlockAttrs` patches (`O(run_len)`).
- **Trade-offs:** Accepts `O(run_len)` patch ripple on list-head structural edits to keep persisted `Block` state completely free of derived ordinals.

## When to Revisit

When v2 tables add merged cells (`row_span > 1` or `col_span > 1`) requiring 2D span-occupancy resolution.

## Related Decisions & Docs

- [ADR-D02: Base-62 Fractional Ordering](../../phase-01/adr/ADR-D02-base62-fractional-ordering-and-rebalancing.md)
- [ADR-R02: Patch Ops & Dependency Closure](ADR-R02-patch-ops-and-hash-gate.md)
- [Phase 03 Specification](../specification.md)
