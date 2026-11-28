# Phase 03 Architecture Decision Records (`ADR-R*`)

| ADR | Decision | Status | When to Revisit |
| --- | --- | --- | --- |
| [ADR-R01](ADR-R01-confirm-design-b-view-model-rendering.md) | Confirmation of Design B (Platform-Neutral View-Model Rendering with Native Islands) | Accepted with unproven assumptions (`R-01`) | Immediately if physical iOS/Android IME device spikes (`S-5`/`S-6`) uncover an unresolvable blocker |
| [ADR-R02](ADR-R02-patch-ops-and-hash-gate.md) | Two-Channel Anchor-Addressed Patch Vocabulary, Economy Reset & Closure of `D06` Hash Gate | Accepted | If unindexed external-store whole-document mutations bypass `ChangeSet`s |
| [ADR-R03](ADR-R03-windowing-virtualization-gate.md) | Windowing (Virtualization) Measured Gate Decision & Five Readiness Invariants | Accepted (Deferred `window/` to Phases 06–08) | During Phase 06 Web DOM and Phase 08 Mobile `10k`–`100k` scroll profiling |
| [ADR-R04](ADR-R04-geometry-ports-and-fixed-px.md) | `GeometryPort`, `BlockMetricsCache` & `Q26.6` `FixedPx(i32)` Coordinate Contract | Accepted | Only if vertical document coordinates exceed `33,554,431` logical px |
| [ADR-R05](ADR-R05-accessibility-semantics-and-toggle-state.md) | Platform-Neutral Accessibility `Semantics` Contract & Transient `ToggleExpansionMap` | Accepted | When WAI-ARIA 1.3 or mobile SDKs standardize rich-text annotation roles |
| [ADR-R06](ADR-R06-view-registry-islands-and-unknowns.md) | Declarative `ViewRegistry`, Capability-Independent Native Islands & Unknown Content Policy | Accepted | In Phase 05 when binding cross-FFI extension manifests to `ViewSpec` |
| [ADR-R07](ADR-R07-render-tree-memory-and-arc-sharing.md) | `Arc<BlockNode>` Structural Sharing, Iterative `Drop` & `O(1)` In-Place Session Commit | Accepted | If `< 2 GiB` mobile RAM profiling requires compacting `BlockNode` below `512 B` |
| [ADR-R08](ADR-R08-style-roles-and-token-seed.md) | Closed 38-Role Style Vocabulary (`roles.json`) & Phase 03 Seed Token Resolution | Accepted (Seed token values provisional) | In Phase 07 when finalizing production visual themes and WCAG contrast palettes |
| [ADR-R09](ADR-R09-decorations-and-selection-projection.md) | Separate Decoration/Selection Channels, `O(k log k)` Sweep-Line Merge & Lazy `fragments()` | Accepted | If inline widgets require multi-block anchoring or custom layout reservation |
| [ADR-R10](ADR-R10-derived-list-table-and-closure.md) | Derived List Ordinals, Property-Matrix/Container Tables & Incremental Dependency Closure | Accepted | When v2 tables add merged `row_span > 1` / `col_span > 1` cells |
| [ADR-R11](ADR-R11-offset-units-32bit-and-float-free-contracts.md) | Multi-Unit Host Offsets (`Utf8`/`Utf16`/`Scalar`), 32-Bit Width Parity & Float-Free Contracts | Accepted | Never expected within `RenderLimits` (`<= 128 MiB`) |
| [ADR-R12](ADR-R12-hostile-input-safety-and-limits.md) | Hostile-Input Safety, `REN-019`..`REN-028` Resource Ceilings, `LinkPolicy` & Session Atomicity | Accepted | When provisioning multi-hour nightly `cargo-fuzz` CI runners |
