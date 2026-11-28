# Phase 03 — Platform-Neutral Rendering Engine (`ravz-render`)

> **Status:** **Implemented** (`crates/ravz-render`, `crates/ravz-conformance/src/targets/render.rs`, `contracts/schemas/v1/render/`, `contracts/style/roles.json`, `contracts/a11y/semantics.json`, `contracts/vectors/render/`, `tests/security/hostile-inputs/render-corpus.json`, `tests/perf/harness/core/src/render_bench.rs`).
> **Deferred via Measured Gate ([ADR-R03](adr/ADR-R03-windowing-virtualization-gate.md)):** Viewport windowing controller (`window/` module) is **Planned** for Phases 06–08 once real browser DOM and mobile scroll frame times are measured; all 5 windowing readiness invariants are **Implemented** and verified today.
> **Host-Blocked Verification:** `wasm32-unknown-unknown` rebuild (`rustc 1.100.0` vs cached `1.99.0` sysroot), nightly `cargo-fuzz` libFuzzer campaigns (`R-15`), native 32-bit stdlib targets, and physical iOS/Android IME & screen-reader runs (`R-01`, `R-12`, `R-14`) are documented in [verification-report.md](verification-report.md).

## Context

**What this phase is:** Phase 03 is the **Platform-Neutral Rendering Engine** (`crates/ravz-render`) positioned directly above Phase 02 (`crates/ravz-editor`) and Phase 01 (`crates/ravz-doc`). It decides **what every platform must display** and **what changed since the last render epoch**, without drawing a single pixel.

**What it does:** Given an `EditorState` and zero or more `ChangeSet`s, `ravz-render` produces an immutable, structurally shared `RenderTree`, anchor-addressed `PatchOp`s, separate `DecorationPatchOp` and `SelectionView` channels, derived list ordinals/markers, derived table grids/coordinates, closed 38-role style references resolved against seed design tokens, complete 23-role accessibility `Semantics`, capability-independent native `IslandDescriptor`s, forward-compatible unknown placeholders, and `Q26.6` `FixedPx(i32)` geometry/measurement ports (`GeometryPort`, `BlockMetricsCache`).

## 1. Phase 03 Package Index

| Document | Scope | Status |
| --- | --- | --- |
| [README.md](README.md) | Architecture, subsystem inventory, structural-sharing & patch dataflow, state model, and cross-phase integration (5 inline Mermaid diagrams) | Implemented |
| [specification.md](specification.md) | `REN-001`..`REN-028` rules, 14 built-in block view matrix, dependency-closure table, style/a11y/decoration/selection/patch/geometry protocols, and platform-renderer contract (5 inline Mermaid diagrams) | Implemented |
| [operations-and-testing.md](operations-and-testing.md) | Desync/rollback runbook, `RenderLimits` ceilings, `ADR-R03` gate evidence, conformance onboarding guide, test/fuzz inventory, and release benchmarks (1 inline Mermaid diagram) | Implemented |
| [verification-report.md](verification-report.md) | Sub-phase 3.0 audit, defects caught during verification, and verified vs host-blocked gate matrix | Implemented |
| [adr/README.md](adr/README.md) | Phase 03 ADRs (`ADR-R01` through `ADR-R12`) | Implemented |

---

## 2. Architectural Purpose & Scope Boundaries

- **Derived Disposable Projection (`REN-005`):** `RenderTree` is never an authoritative store. Applying incremental `RenderSession::update` batches to `ReferenceRenderer` is guaranteed to produce canonical JSON bytes identical to a fresh `build_full` from scratch.
- **Confirmed Design B with Native Islands ([ADR-R01](adr/ADR-R01-confirm-design-b-view-model-rendering.md)):** `crates/ravz-render` contains zero font, glyph-shaping, line-breaking, UAX #9 BiDi reordering, DOM, canvas, or GPU code (enforced in CI by `checkNoGraphicsOrShapingDeps` in `tools/arch-check/verify-phase0-rules.mjs`). Each host platform renders text and handles IME with its native text stack.
- **Pure-`std` Zero-Dependency Isolation (`SYS-ADR-001`):** `crates/ravz-render` depends exclusively on `crates/ravz-editor`, `crates/ravz-doc`, and Rust `std`; enforces `#![forbid(unsafe_code)]`; bans `.unwrap()` / `.expect()` / `panic!()` in library code; and imports zero OS/time/IO APIs.
- **Capability Independence ([ADR-R06](adr/ADR-R06-view-registry-islands-and-unknowns.md)):** `PlatformCapabilities` (such as `supported_islands`) never alters `RenderTree` or `Update` patches. Fallback selection (`IslandFallback`) occurs strictly inside the consumer (`ReferenceRenderer::project`).

### Diagram 1 — Component Structure

```mermaid
flowchart TD
    subgraph Contracts["contracts/ (Language-Neutral Render Contracts - Implemented)"]
        RenSchemas["schemas/v1/render/ (9 Draft 2020-12 Float-Free Schemas)"]
        RolesJson["style/roles.json (38 Closed Style Roles)"]
        A11yJson["a11y/semantics.json (23 Roles + Dated Platform Mappings)"]
        TokensJson["tokens/tokens.json (Seed Semantic Tokens Q26.6)"]
        CodesJson["errors/codes.json (REN-001..028 + Runtime Codes)"]
        RenderVecs["vectors/render/ (51 Independent Conformance Vectors)"]
    end

    subgraph Conformance["crates/ravz-conformance (Dev-Only - Implemented)"]
        RenTarget["targets/render.rs (13 Call Adapters + Runtime Oracle Check)"]
    end

    subgraph Render["crates/ravz-render (Implemented - Pure std, forbid unsafe_code)"]
        Cfg["config.rs + error.rs (RenderConfig, OffsetUnit, FixedPx, LinkPolicy, RenderLimits)"]
        Style["style/ (BlockRole, InlineRole, DecorationRole, tokens_generated, resolve_role)"]
        Views["views/ (ViewRegistryBuilder, ViewRegistry, IslandSpec, PlaceholderDescriptor)"]
        Derive["derive/ (list.rs, table.rs, context.rs, compute_dependency_closure)"]
        Ports["ports/ (a11y Semantics, BlockMetricsCache, GeometryPort)"]
        Tree["tree/ (BlockNode, RenderTree, build_full, build_subtree, decorations)"]
        SelMod["selection.rs (SelectionView, CaretAffinity, SelectionFragmentsIter)"]
        Patch["patch/ (SiblingAnchor, PatchOp, DecorationPatchOp, diff_trees, apply_patches)"]
        Sess["session/ (RenderEpoch, CompactedChanges, RenderSession)"]
        RefRen["reference/ (ReferenceRenderer Full & Partial Mirror, RenderProjection)"]
        TestMod["testing/ (Naive Oracles, FakeLayout, Random Session Generator)"]
    end

    subgraph Upstream["Upstream Core Engines (Phases 01 & 02 - Implemented)"]
        Editor["crates/ravz-editor (EditorState, Selection, DecorationSet, EditorMode)"]
        Doc["crates/ravz-doc (Document, DocumentSnapshot, ChangeSet, BlockRegistry, Meter)"]
    end

    RenTarget --> RefRen
    RenTarget --> Sess
    RenTarget --> TestMod
    Sess --> Tree
    Sess --> Patch
    Sess --> Derive
    Sess --> SelMod
    RefRen --> Patch
    RefRen --> Tree
    Tree --> Views
    Tree --> Derive
    Tree --> Ports
    Tree --> Style
    Tree --> Cfg
    Render --> Editor
    Render --> Doc
    Render -. "schema & code parity" .-> Contracts
    RenTarget -. "executes" .-> RenderVecs
```

---

## 3. Subsystem Inventory

| Path | Responsibility & Owned State | Key Exported Types / Functions | Dependencies | Status |
| --- | --- | --- | --- | --- |
| `crates/ravz-render/src/config.rs` | Session configuration, `Q26.6` fixed-point coordinates, host offset units, URL scheme policy, resource ceilings, and capability declarations | `RenderConfig`, `FixedPx`, `OffsetUnit`, `LinkPolicy`, `LinkClassification`, `RenderLimits`, `RenderMeter`, `PlatformCapabilities`, `ToggleExpansionMap` | `error`, `ravz-doc`, `ravz-editor` | Implemented |
| `crates/ravz-render/src/error.rs` | Total structured error taxonomy mapping every failure to registered `Code`s | `RenderError` (`code()`, `invariant_code()`) | `config`, `ravz-doc::codes` | Implemented |
| `crates/ravz-render/src/style/` | Closed 38-role vocabulary, generated `Q26.6` semantic token lookup, and total role fallback resolver | `BlockRole`, `InlineRole`, `DecorationRole`, `StyleRef`, `StyleSet`, `ResolvedStyle`, `resolve_role`, `ALL_ROLE_SPECS` | `config`, `ravz-doc` | Implemented |
| `crates/ravz-render/src/views/` | Declarative `ViewSpec` builder, frozen SHA-256-fingerprinted `ViewRegistry` (14 built-ins), native islands, and unknown placeholders | `ViewRegistryBuilder`, `ViewRegistry`, `ViewSpec`, `ViewClass`, `ContentMapping`, `AttrKey`, `AttrTransform`, `IslandSpec`, `IslandDescriptor`, `PlaceholderDescriptor` | `config`, `ports::a11y`, `style`, `ravz-doc` | Implemented |
| `crates/ravz-render/src/derive/` | Contiguous list run ordinals/markers, `core.table` rectangular/degraded grid, container-table coords, nesting depth, and incremental dependency closure | `Marker`, `MarkerStyle`, `ListItemDerived`, `DerivedTableGrid`, `TablePos`, `BlockDerivedContext`, `derive_list_runs_for_siblings`, `compute_block_context`, `compute_dependency_closure` | `error`, `views`, `ravz-doc` | Implemented |
| `crates/ravz-render/src/ports/` | 23-role accessibility `Semantics` derivation, epoch-tagged `BlockMetricsCache`, and `GeometryPort` pull interface | `A11yRole`, `A11yState`, `A11yAction`, `Semantics`, `DecorationA11yPolicy`, `BlockMetricsReport`, `BlockMetricsCache`, `GeometryPort`, `HitTestQuery`, `HitTestResult`, `CaretRectQuery`, `SelectionRectsQuery`, `ScrollRequest` | `config`, `derive`, `selection`, `views`, `ravz-doc` | Implemented |
| `crates/ravz-render/src/tree/` | Structurally shared `Arc<BlockNode>` with iterative `Drop`, `build_full` / `build_subtree` / `build_children_range`, decoration clamping, and `O(k log k)` sweep-line segment merge | `BlockNode`, `BlockNodeHandle`, `RenderTree`, `Content`, `Run`, `LinkRef`, `AtomRef`, `RenderInput`, `build_full`, `build_subtree`, `build_children_range`, `project_decorations`, `segments_for_block` | `config`, `derive`, `ports`, `style`, `views`, `ravz-doc`, `ravz-editor` | Implemented |
| `crates/ravz-render/src/selection.rs` | Inert `SelectionView` projection in host `OffsetUnit` and lazy pre-order `fragments()` iterator | `SelectionView`, `SelectionEndpoint`, `CaretAffinity`, `SelectionFragment`, `SelectionFragmentsIter`, `project_selection` | `config`, `error`, `views`, `ravz-doc` | Implemented |
| `crates/ravz-render/src/patch/` | Anchor-addressed `PatchOp` & `DecorationPatchOp` vocabularies, `O(n log n)` patience-LIS `diff_trees`, and atomic `apply_patches` | `SiblingAnchor`, `PatchOp`, `DecorationPatchOp`, `diff_trees`, `diff_decorations`, `apply_patches`, `apply_decoration_patches` | `config`, `derive`, `ports`, `style`, `tree`, `views`, `ravz-doc` | Implemented |
| `crates/ravz-render/src/session/` | Monotonic `RenderEpoch`, multi-`ChangeSet` compaction, economy reset check, and `O(1)` in-place `RenderSession` driver | `RenderEpoch`, `ResetReason`, `ResetUpdate`, `Update`, `UpdateBody`, `ContextSignals`, `CompactedChanges`, `should_emit_economy_reset`, `RenderSession` | `config`, `derive`, `patch`, `selection`, `tree`, `views`, `ravz-doc` | Implemented |
| `crates/ravz-render/src/reference/` | Full-mirror and partial-mirror reference consumer verifying epoch/patch/windowing contracts and canonical `RenderProjection` | `ReferenceRenderer`, `RenderProjection`, `ProjectedBlockView`, `build_projection`, `encode_projection_canonical`, `pretty_print_projection` | `config`, `patch`, `selection`, `session`, `tree`, `ravz-doc` | Implemented |
| `crates/ravz-render/src/testing/` | Independent naive oracles, monospace/wrap/RTL/island `FakeLayout`, and seeded `EditorEngine` session fuzzer (`feature = "testing"`) | `naive_list_ordinals`, `naive_per_scalar_segments`, `naive_selection_fragments`, `naive_semantics_role_for_kind`, `FakeLayout`, `run_random_editor_render_session` | All `ravz-render` modules + `ravz-editor` | Implemented |
| `crates/ravz-render/src/window/` | Viewport virtualization controller (`ViewportWindow`, overscan, sticky context) | Deferred per measured gate ([ADR-R03](adr/ADR-R03-windowing-virtualization-gate.md)); readiness APIs live in `session`, `tree`, `selection`, `ports`, and `reference` | — | Planned (Phases 06–08) |

### Diagram 2 — Runtime Component Interaction

```mermaid
flowchart LR
    Ed["EditorEngine State & ChangeSets (Phase 02)"] -->|"RenderInput + ChangeSet slice"| Sess["RenderSession::reset / update"]
    Sess -->|"1. Compact frames"| Comp["CompactedChanges"]
    Comp -->|"2. Expand dirty closure"| Clos["compute_dependency_closure"]
    Clos -->|"3. Surgical subtree rebuild"| Build["build_subtree_with_reuse / TreeUpdate"]
    Sess -->|"4. Separate channels"| DecSel["project_decorations + project_selection"]
    Build --> Upd["Update (fromEpoch -> toEpoch, PatchOps, DecorationOps, SelectionView, Signals)"]
    DecSel --> Upd
    Upd -->|"apply_reset / apply_update"| Cons["ReferenceRenderer or Platform Adapter"]
    Cons -->|"project() / Native Text Stack"| Out["Canonical RenderProjection or Native Views"]
    Cons -. "Push BlockMetricsReport (epoch, Q26.6)" .-> Cache["BlockMetricsCache"]
    Cons -. "Pull hit_test / caret_rect / selection_rects" .-> Geom["GeometryPort (FakeLayout or Host Layout)"]
```

---

## 4. Render Tree, Structural Sharing, Patching & Windowing Readiness

1. **Structural Sharing & Staged `O(1)` In-Place Session Commit ([ADR-R07](adr/ADR-R07-render-tree-memory-and-arc-sharing.md)):**
   - Every node is wrapped in `BlockNodeHandle = Arc<BlockNode>` and inline text uses `Arc<str>`. At `100,000` blocks (`~806 B/block`, `~78.8 MiB`), typing 1 character shares `39,999 / 40,000` (`99.9975%`) root subtrees untouched.
   - `RenderSession::fast_in_place_path_update` rebuilds only `dirty_self` (`O(|dirty_self| * depth)`), stages `TreeUpdate::InPlaceRoots` and `IndexUpdate::Patch`, validates op counts (`REN-024`) and canonical payload bytes (`REN-025`), and swaps `state.tree.root[root_pos[&rid]]` at the final atomic commit step—achieving **`4.24 µs` p50** single-character typing at `100,000` blocks.
2. **Two-Channel Patching & Separate Selection Projection ([ADR-R02](adr/ADR-R02-patch-ops-and-hash-gate.md), [ADR-R09](adr/ADR-R09-decorations-and-selection-projection.md)):**
   - Content edits emit `PatchOp`s (`TextEdit`, `TextRestyle`, `BlockInsert`, `BlockRemove`, `BlockMove`, `BlockRetag`, `BlockAttrs`, `ContentReplace`) addressed via `SiblingAnchor::{FirstChild, AfterSibling(BlockId)}`.
   - Search/diagnostic/collab overlays emit `DecorationPatchOp`s (`Set`, `Clear`, `ClearAll`) with `0` content ops; selection moves emit `Some(SelectionView)` in `0.41 µs` p50; theme switches emit `ContextSignals.theme_changed` in `0.35 µs` p50.
3. **Windowing Readiness Architecture ([ADR-R03](adr/ADR-R03-windowing-virtualization-gate.md)):**
   - Partial-mirror consumers (`ReferenceRenderer::new_partial`) retain only blocks in their active `BTreeSet<BlockId>` window, apply incoming `PatchOp`s to materialized blocks without array-index drift, and pull newly scrolled blocks in `O(log N)` via `RenderSession::subtree(block_id)`.

### Diagram 3 — Incremental Update & Patch Data Flow

```mermaid
flowchart LR
    Start["RenderSession::update(input, changes)"] --> CheckReset{"Registry changed, Doc replaced, or Revision gap?"}
    CheckReset -->|"Yes"| AutoReset["emit_auto_reset -> UpdateBody::Reset (toEpoch)"]
    CheckReset -->|"No"| Compact["CompactedChanges::from_changesets"]
    Compact --> ZeroCheck{"0 doc changes & same EditorMode?"}
    ZeroCheck -->|"Yes (0.35-0.41 us)"| FastZero["TreeUpdate::InPlaceRoots (empty) + 0 contentOps"]
    ZeroCheck -->|"No"| StructCheck{"Pure in-place update (no insert/delete/move)?"}
    StructCheck -->|"Yes (4.24 us at 100k)"| FastInPlace["fast_in_place_path_update -> diff_single_block + spine bubble"]
    StructCheck -->|"No"| StructPath["build_full_at_epoch(reuse_pool) + patience-LIS diff_trees"]
    FastZero --> Channels["project_decorations + diff_decorations + project_selection"]
    FastInPlace --> Channels
    StructPath --> Channels
    Channels --> Econ{"Economy Rule (patch >= tree bytes)?"}
    Econ -->|"Yes"| EconReset["Promote to UpdateBody::Reset (EconomyRule)"]
    Econ -->|"No"| Guard["Meter check REN-024 / REN-025 + Atomic State Swap"]
    EconReset --> Guard
    Guard --> Emit["Return Update (fromEpoch -> toEpoch)"]
```

### Diagram 4 — Render Tree, Session, Ports & Projection State Model

```mermaid
classDiagram
    class RenderSession {
        +RenderConfig cfg
        +Arc~ViewRegistry~ views
        -Option~SessionState~ committed
        +reset(RenderInput) ResetUpdate
        +update(RenderInput, ChangeSets) Update
        +subtree(BlockId) BlockNodeHandle
    }
    class SessionState {
        +RenderEpoch epoch
        +Option~u64~ last_seen_revision
        +DocumentSnapshot doc_snapshot
        +RenderTree tree
        +BTreeMap~BlockId, usize~ root_pos
        +BTreeMap~BlockId, BlockNodeHandle~ node_index
        +ProjectedDecorationSet decorations
        +SelectionView selection
    }
    class RenderTree {
        +RenderEpoch epoch
        +TreeContext context
        +Vec~BlockNodeHandle~ root
    }
    class BlockNode {
        +BlockId id
        +String kind
        +ViewClass class
        +BlockRole role
        +u16 nesting_depth
        +bool editable
        +Attrs attrs
        +Content content
        +Option~Marker~ marker
        +Option~DerivedTableGrid~ table_grid
        +Option~IslandDescriptor~ island
        +Option~PlaceholderDescriptor~ placeholder
        +Semantics semantics
        +Vec~BlockNodeHandle~ children
    }
    class ViewRegistry {
        +fingerprint() str
        +get(BlockTypeId) Option~ViewSpec~
    }
    class ReferenceRenderer {
        +PlatformCapabilities capabilities
        +Option~RenderEpoch~ epoch
        +Option~BTreeSet_BlockId~ partial_window
        +apply_reset(ResetUpdate)
        +apply_update(Update) Result
        +project() RenderProjection
    }
    class GeometryPort {
        <<interface>>
        +hit_test(HitTestQuery) HitTestResult
        +caret_rect(CaretRectQuery) LogicalRect
        +selection_rects(SelectionRectsQuery) Vec~LogicalRect~
        +resolve_scroll_offset(ScrollRequest, FixedPx, FixedPx) FixedPx
    }

    RenderSession *-- SessionState
    RenderSession --> ViewRegistry
    SessionState *-- RenderTree
    RenderTree *-- BlockNode
    BlockNode o-- BlockNode : Arc children
    ReferenceRenderer --> RenderTree : mirrors full or partial
    ReferenceRenderer ..> GeometryPort : epoch-tagged queries
```

---

## 5. Cross-Phase Integration & Known Limitations

- **Upstream Seams Consumed (Phases 01 & 02):**
  - `ravz-doc`: `Document`, `DocumentSnapshot`, `BlockRegistry`, `UnknownBlockPolicy::PreserveInert`, `ChangeSet`, `Meter`, `Limits`, `CancellationHook`, `utf8_to_utf16` / `utf16_to_utf8` / `grapheme_boundaries`.
  - `ravz-editor`: `EditorState`, `EditorMode`, `Selection`, `CompositionState`, and `DecorationSet` (including the additive Phase 03 seam `DecorationTarget::Widget { block_id, offset, bias }` in `crates/ravz-editor/src/plugins/decorations.rs`).
- **Downstream Seams Exported (Phases 04–09):**
  - Phase 04 (`bindings/` & public facade): Canonical float-free JSON encoders (`encode_render_tree_canonical`, `encode_update_canonical`, `encode_reset_update_canonical`, `encode_projection_canonical`) and `RenderSession`.
  - Phase 05 (`ravz-extension`): `ViewRegistryBuilder::register(ViewSpec)` + `IslandSpec` (`untrusted: true` property snapshots).
  - Phases 06–09 (Web, React Native, iOS, Android, Flutter): Platform-renderer contract (`contracts/README.md`), `GeometryPort`, `BlockMetricsCache`, `Semantics`, and 51 `contracts/vectors/render/` conformance vectors.
- **Known Limitations & Active Boundaries:**
  1. **Export Stability:** All `ravz-render` Rust APIs are internal engine contracts until Phase 04–05 freeze the public SDK facade.
  2. **Viewport Virtualization Deferred (`ADR-R03`):** `window/` is intentionally unbuilt in Phase 03; mounting `> 10,000` live UI views without a platform virtual scroller will incur host DOM/view-allocation latency (`R-13`).
  3. **Merged Table Cells (`row_span` / `col_span > 1`):** Fixed to `1` in v1 matching `ravz-doc` `core.table` schema; `TablePos` already carries `row_span` and `col_span` fields for additive v2 support.
  4. **Seed Design Tokens (`ADR-R08`):** `contracts/tokens/tokens.json` dimensions and hex values are provisional Phase 03 seeds pending Phase 07 visual design polish.
  5. **Host Toolchain & Hardware Verification Gaps:** `wasm32` sysroot rebuild (`1.99.0` vs `1.100.0`), multi-hour nightly `cargo-fuzz`, 32-bit native targets, and physical mobile IME/screen-reader runs remain open CI/hardware items (`verification-report.md`).

### Diagram 5 — Cross-Phase Integration

```mermaid
flowchart LR
    subgraph Upstream["Phases 00–02 Foundations (Implemented)"]
        P0["Phase 00: Contracts, Tokens Gen & Arch Checks"]
        P1["Phase 01: ravz-doc (Model, Schema, Ordering, Codec)"]
        P2["Phase 02: ravz-editor (Transactions, IME, History, Plugins)"]
    end

    subgraph Phase3["Phase 03 Rendering Engine (Implemented)"]
        RenCore["crates/ravz-render (Tree, Derive, Patch, Session, Ports)"]
        RenContracts["contracts/schemas/v1/render + roles.json + semantics.json"]
        RenConf["51 Render Conformance Vectors + ReferenceRenderer"]
    end

    subgraph Deferred["Deferred via ADR-R03 (Planned)"]
        Win["crates/ravz-render/src/window/ (Viewport Virtualization)"]
    end

    subgraph LegacyBridge["Pre-Phase-0 Bridge & Packages (Legacy)"]
        LegacyFFI["bindings/ffi + packages/react + packages/react-native"]
    end

    subgraph Downstream["Phases 04–09 Consumers (Planned)"]
        P45["Phases 04–05: Unified Facade, Bindings & Extension Host"]
        P69["Phases 06–09: Web, RN, iOS, Android & Flutter Renderers"]
    end

    P0 --> P1 --> P2 --> RenCore
    P0 --> RenContracts --> RenConf
    RenCore --> RenConf
    RenCore -. "5 readiness invariants proven" .-> Win
    P2 --> LegacyFFI
    RenCore --> P45 --> P69
    Win -. "feeds Phases 06-08" .-> P69
```
