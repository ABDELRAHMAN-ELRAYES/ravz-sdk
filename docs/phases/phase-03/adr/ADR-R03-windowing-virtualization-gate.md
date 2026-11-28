# ADR-R03: Windowing (Virtualization) Measured Gate Decision & Five Readiness Invariants

- **Status:** Accepted (`window/` Module Deferred to Phases 06–08; All 5 Readiness Invariants Implemented & Verified)
- **Date:** 2026-11-28
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 03 — `crates/ravz-render/src/{patch,derive,selection,ports,session,reference}`

## Context

Target document scale is `100,000` blocks / `32 MiB` default (`500,000` blocks / `128 MiB` hard ceiling). Phase 03 requires a measured gate decision on whether to build a Rust viewport-windowing controller (`window/`) now or defer it until real browser DOM and mobile native scroll views are benchmarked in Phases 06–08.

## Decision

1. **Defer `window/` Viewport Controller to Phases 06–08:** Release benchmarks (`tests/perf/baselines/phase3-render-baseline.json`) prove Rust `ravz-render` update latency is already strictly `O(1)` (`4.55 µs` p50 at `1k` blocks vs `4.24 µs` p50 at `100k` blocks; `0.41 µs` selection-only; `0.35 µs` theme-only). The virtualization bottleneck lies in host DOM/native view mounting (`build_full` at `100k` is `375.25 ms` + unmeasured DOM layout), which cannot be tuned honestly without real browser/mobile scroll physics, sticky-header rules, and find-in-page constraints.
2. **Enforce All Five Windowing Readiness Invariants in Phase 03:**
   - **Anchor-addressed sibling patches:** `SiblingAnchor::{FirstChild, AfterSibling(BlockId)}` (zero positional indices).
   - **Local context & range building:** `compute_block_context`, `build_subtree`, and `build_children_range` operate in `O(depth + run_len)` without materializing the full render tree.
   - **Lazy selection fragments:** `SelectionView::fragments()` returns `SelectionFragmentsIter` bounded by `max_fragments` (`REN-028`).
   - **Epoch-tagged height cache:** `BlockMetricsCache` records `BlockMetricsReport`s and returns `GEOMETRY_UNAVAILABLE` for unmeasured offscreen blocks.
   - **Partial-mirror consumer proof:** `ReferenceRenderer::new_partial` + `RenderSession::subtree(block_id)` maintain a windowed block subset and pull newly entered blocks on demand (`render-project-001`).

## Alternatives Considered

- **Speculative Rust `ViewportWindow` state machine in Phase 03:** Rejected because Web (`content-visibility` / virtual DOM), React Native (`FlashList`), iOS (`UICollectionView`), Android (`RecyclerView`), and Flutter (`SliverList`) have divergent overscan, recycling, and native scroll-anchoring primitives.

## Consequences

- **Positive:** Zero speculative dead code in `ravz-render`; all 5 readiness seams are tested today so virtualization is a non-breaking additive layer in Phases 06–08.
- **Negative:** Full-mirror consumers mounting `> 10,000` blocks at once will pay host UI view-creation cost until platform windowing adapters land in Phases 06–08 (`R-13`).
- **Trade-offs:** Defers viewport math to the phases with real frame-time telemetry while locking the engine invariants that make windowing possible.

## When to Revisit

In Phase 06 (Web DOM) and Phase 08 (Mobile) when profiling `10k`–`100k`-block initial mount and `60/120 Hz` scroll frame budgets.

## Related Decisions & Docs

- [ADR-R02: Anchor-Addressed Patch Ops](ADR-R02-patch-ops-and-hash-gate.md)
- [ADR-R04: GeometryPort & BlockMetricsCache](ADR-R04-geometry-ports-and-fixed-px.md)
- [Phase 03 Operations & Testing](../operations-and-testing.md)
