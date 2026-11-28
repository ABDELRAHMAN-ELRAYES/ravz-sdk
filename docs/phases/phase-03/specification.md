# Phase 03 — Normative Specification (`ravz-render`)

> **Authority:** Source of truth is `crates/ravz-render` paired with [`contracts/schemas/v1/render/`](../../../contracts/schemas/v1/render/), [`contracts/style/roles.json`](../../../contracts/style/roles.json), [`contracts/a11y/semantics.json`](../../../contracts/a11y/semantics.json), and [`contracts/errors/codes.json`](../../../contracts/errors/codes.json) (rendered to [`docs/invariants.md`](../../invariants.md)).

## 1. Render Tree Identity, Canonical Runs, Views & Unknown Content (`tree/` & `views/`)

### 1.1 Identity, Pre-Order & Canonical Inline Runs (`REN-001`..`003`, `REN-007`..`008`)
- **1-to-1 Block Coverage (`REN-001`) & Pre-Order (`REN-002`):** Every active `Block` in `Document` produces exactly one `BlockNode` in `RenderTree`, ordered in depth-first document pre-order with children in `PositionKey` sibling order.
- **Stable Node Identity (`REN-003`):** Each `BlockNode` carries `id: BlockId` (never reused across deletions). Derived sub-slots use deterministic `RenderId { block_id, slot: RenderSlot }`.
- **Canonical Inline `Run`s (`REN-007`, `REN-008`):**
  - Zero empty text runs (`Content::Rich(vec![])` represents an empty rich block).
  - Adjacent text runs with identical `(StyleSet, Option<LinkRef>, atom == None, is_hard_break == false)` coalesce into one `Run`.
  - `StyleSet` sorts `StyleRef` canonically without duplicates.
  - Hard breaks emit a dedicated `Run { text: "\n", is_hard_break: true }`; inline atoms emit `Run { text: "\u{FFFC}", atom: Some(AtomRef { kind, is_known, label }) }` (`3` UTF-8 bytes, `1` UTF-16 code unit, `1` scalar).
- **Link Safety Classification (`REN-015`):** `LinkPolicy::classify` labels every inline `Mark::Link` and `AttrTransform::ClassifiedUrl` as:
  - `Safe`: `https:`, `http:`, `mailto:`, `tel:` (unless restricted in `RenderConfig.link_policy`), plus explicit relative paths (`/`, `./`, `../`, `#`, `?` when `allow_relative = true`).
  - `Unsafe`: `javascript:`, `vbscript:`, `data:`, `file:`, `blob:`, protocol-relative `//`, ASCII control bytes, or length `> 4,096` bytes (`MAX_RENDER_URL_BYTES`). Strips `inline.link` styling and emits `REN-015`.
  - `Unknown`: Other syntactically valid RFC 3986 schemes not in `allowed_schemes`. Marked inert and emits `REN-015`.

### 1.2 Built-In Block View, Island & Placeholder Matrix (`ViewRegistry`)

All 14 built-in `ravz-doc` block kinds plus native islands and preserved unknown blocks resolve declaratively through `ViewRegistry`:

| Block Kind / Class | `ViewClass` | `BlockRole` | `ContentMapping` | `ChildrenLayoutHint` | `A11yRole` & State Carrier |
| --- | --- | --- | --- | --- | --- |
| `core.paragraph` | `Text` | `block.paragraph` | `RichText` | `Stack` | `paragraph` (`state.read_only`) |
| `core.heading` (`1..=6`) | `Text` | `block.heading.1`..`6` | `RichText` | `None` | `heading` (`level = 1..=6`) |
| `core.bullet_list_item` | `Text` | `block.list_item.bullet` | `RichText` | `NestedIndented` | `listItem` (`pos_in_set`, `set_size`) |
| `core.numbered_list_item` | `Text` | `block.list_item.numbered` | `RichText` | `NestedIndented` | `listItem` (`pos_in_set`, `set_size`, `AttrKey::ListStart`) |
| `core.todo_item` | `Text` | `block.list_item.todo` | `RichText` | `NestedIndented` | `checkboxItem` (`state.checked`, `ToggleCheckbox` in `Editable`) |
| `core.quote` | `Container` | `block.quote` | `RichText` | `NestedIndented` | `blockquote` (`state.read_only`) |
| `core.callout` | `Container` | `block.callout.*` | `RichText` | `NestedIndented` | `note` (`AttrKey::CalloutTone`, `CalloutIcon`) |
| `core.toggle` | `Container` | `block.toggle` | `RichText` | `NestedIndented` | `disclosure` (`state.expanded` via `ToggleExpansionMap` or `!collapsed_default`, `ExpandCollapse`) |
| `core.code` | `Text` | `block.code` | `PlainText` | `None` | `codeBlock` (`AttrKey::CodeLanguage`, `language`) |
| `core.divider` | `Leaf` | `block.divider` | `None` | `None` | `separator` (`editable = false`) |
| `core.image` | `Leaf` | `block.image` | `None` | `None` | `image` (`name = alt`, `ClassifiedUrl`, `Width`/`Height`) |
| `core.file` | `Leaf` | `block.file` | `None` | `None` | `attachment` (`name = fileName`, `ByteSize`, `MimeType`) |
| `core.bookmark` | `Leaf` | `block.bookmark` | `None` | `None` | `bookmark` (`ClassifiedUrl`, `Title`, `Description`) |
| `core.table` | `Container` | `block.table` | `None` | `TableGrid` | `table` (`DerivedTableGrid`, `A11yTableSemantics`) |
| Custom `IslandSpec` | `Island` | Declared `BlockRole` | `None` | Declared | Declared `A11yRole` (`untrusted: true` props, mandatory `IslandFallback`) |
| Unknown / Unmapped (`REN-009`) | `Placeholder` | `block.unsupported` | Preserved `RichText`/`None` | `Stack` | `unsupported` (`editable = false`, children & text offsets preserved) |

### Diagram 1 — Block View Resolution, Island Capability & Fallback State Machine

```mermaid
stateDiagram-v2
    [*] --> LookupSchemaAndView
    LookupSchemaAndView --> UnknownPlaceholder : Absent from Schema or ViewRegistry (emit REN-009)
    LookupSchemaAndView --> TextOrContainerNode : ViewClass Text or Container
    LookupSchemaAndView --> LeafNode : ViewClass Leaf (divider, image, file, bookmark)
    LookupSchemaAndView --> IslandNode : ViewClass Island (untrusted_props_json, REN-027)

    UnknownPlaceholder --> ConsumerRender : editable=false, role=unsupported, children preserved
    TextOrContainerNode --> ConsumerRender : Canonical Runs + Derived List/Table + Semantics
    LeafNode --> ConsumerRender : Closed Attrs + ClassifiedUrl (REN-015)
    IslandNode --> CapabilityCheck : RenderTree stays 100% capability-independent
    CapabilityCheck --> MountNativeIsland : island.kind in supported_islands
    CapabilityCheck --> RenderIslandFallback : island.kind unsupported -> IslandFallback placeholder
```

---

## 2. Derived List Ordinals, Table Grids & Dependency Closure (`derive/`)

### 2.1 List Run & Table Derivation Rules (`REN-013`)
- **Contiguous List Runs:** Sibling blocks under the same `ParentId` with equal `ListFamily` (`Bullet`, `Numbered`, `Todo`) share one run (`set_size = run.len()`, `pos_in_set = 1..=set_size`). Any non-list or different-family sibling terminates the run.
- **Explicit `start` & Depth Cycling:** On `ListFamily::Numbered`, `start: 1..=u32::MAX` resets the running ordinal for that item and subsequent items in the run. `MarkerStyle` cycles by 1-based list ancestor depth (`1 => Decimal/Disc`, `2 => LowerAlpha/Circle`, `3 => LowerRoman/Square`, repeating modulo 3; `Todo => Checkbox`).
- **Property-Matrix & Container Tables:** `core.table` derives `DerivedTableGrid { row_count, col_count, has_header_row, degraded_fallback, rows }`. Ragged row lengths or invalid column counts set `degraded_fallback = true`, pad/clamp safely, and emit a `REN-013` diagnostic.

### 2.2 Incremental Dependency-Closure Table (`compute_dependency_closure`)

| `ChangeSet` Mutation | Directly Dirty | Indirectly Dirty Closure | Complexity |
| --- | --- | --- | --- |
| Text or mark edit (`updated_blocks`, same kind & props) | Edited block(s) | Empty (`∅`) | `O(1)` |
| Non-list, non-container-table property edit | Edited block(s) | Empty (`∅`) | `O(1)` |
| `core.numbered_list_item.start` change | Edited block | Downstream contiguous numbered siblings under same parent | `O(run_len)` |
| Block kind retag (`paragraph <-> list_item` or family switch) | Retagged block | Affected sibling list runs under parent + list descendants if `list_ancestor_depth` changed | `O(run_len + subtree)` |
| Block insert or delete under `parent` | Inserted block | Sibling list/table runs under `parent` whose `ordinal`, `pos_in_set`, `set_size`, or `TablePos` changed | `O(siblings)` |
| Block move (`old_parent -> new_parent`) | Moved block | Affected sibling runs under `old_parent` & `new_parent` + moved descendants whose `nesting_depth` or `list_ancestor_depth` changed | `O(siblings + subtree)` |
| `ContainerTable` header property edit | Table block | Child rows and cells (`is_header_row`) | `O(rows * cols)` |
| `EditorMode` switch (`Editable <-> ReadOnly`) | All blocks | Global `editable`, `semantics.state.read_only`, and `actions` refresh | `O(N)` |
| `ThemeMode` switch (`Light` / `Dark` / `HighContrast`) | None (`0` content ops) | Empty (`ContextSignals.theme_changed` only) | `O(1)` |

---

## 3. Style-Role Vocabulary, Accessibility Semantics, Decorations & Selection

### 3.1 Style Roles & Seed Tokens (`style/`, `REN-012`)
- `contracts/style/roles.json` defines **38 closed roles** (`21` `block.*`, `9` `inline.*`, `8` `decoration.*`), each bound to semantic tokens in `contracts/tokens/tokens.json` (`light`, `dark`, `high-contrast`) and declaring its `nonStyleStateCarrier`.
- `resolve_role(role_key, mode)` returns integer `FixedPx` (`Q26.6`) typography/spacing dimensions and hex/font strings. Unknown role keys fall back deterministically to `block.generic`, `inline.unknown`, or `decoration.ext` with a `REN-012` warning diagnostic.

### 3.2 Accessibility Semantics (`ports/a11y.rs`, `REN-006`)
- `contracts/a11y/semantics.json` defines **23 closed `A11yRole`s** mapped to WAI-ARIA 1.2, iOS 18 `UIAccessibility`, Android API 35 `AccessibilityNodeInfo`, and Flutter 3.24+ `SemanticsProperties`, read strictly in **document pre-order**.
- `DecorationA11yPolicy` defaults to `Hidden` for passive search matches and remote carets/selections, and `Described { hint }` for active search matches and diagnostics.

### 3.3 Decoration Validation, Sweep-Line Merge & Selection Projection (`REN-011`, `REN-017`)
- **Clamping & Dropping Rules (`project_decorations`):**
  - Exceeding `max_decorations_per_set` (`16,384`) or `max_decorations_per_block` (`1,024`) returns `Err(REN-022)`.
  - Missing `block_id`, inverted `start > end`, `start > block_utf8_len`, mid-UTF-8 scalar offset, or strictly interior `InlineNode` (`U+FFFC`) offset drops the decoration and emits `REN-011`.
  - `start < block_utf8_len < end` clamps `end = block_utf8_len` and emits `REN-011`.
  - Valid decorations convert to `cfg.offset_unit` and sort per block by `(Reverse(priority), ascending DecorationId)`.
- **Sweep-Line Merge (`segments_for_block`):** Partitions a block's canonical text into non-overlapping `DecorationSegment`s in `O(k log k)`, bounded by `max_segments_per_block` (`REN-023`) and cross-checked against `naive_per_scalar_segments`.
- **Additive Phase 02 Seam (`DecorationTarget::Widget`):** Zero-width inline widget targets (`block_id`, `offset`, `bias`) project to `ProjectedDecorationTarget::Widget { block_id, offset }` in host `OffsetUnit`.
- **Selection Projection (`SelectionView`, `REN-017`):** Maps `Selection` into `None | Caret { block_id, offset, affinity } | Range { anchor, focus, direction } | Node { block_id } | Blocks(Vec<BlockId>)`. `SelectionView::fragments()` lazily yields per-block `SelectionFragment`s in pre-order bounded by `max_fragments` (`REN-028`).

### Diagram 2 — Decoration Validation, Clamping & Sweep-Line Merge Sequence

```mermaid
sequenceDiagram
    participant Plugin as Search and Diag Plugin
    participant DecProj as project_decorations
    participant Sweep as segments_for_block
    participant Consumer as ReferenceRenderer or Host View

    Plugin->>DecProj: Raw DecorationSet (UTF-8 offsets, priorities)
    DecProj->>DecProj: Check set and per-block caps (REN-022)
    DecProj->>DecProj: Drop missing, inverted, or mid-atom and clamp past-end (REN-011)
    DecProj->>DecProj: Convert to host OffsetUnit and sort by Reverse(priority), id
    DecProj-->>Sweep: ProjectedDecorationSet.for_block(block_id)
    Sweep->>Sweep: Collect Run boundaries and InlineRange start/end events
    Sweep->>Sweep: Sweep active set and coalesce equal neighbors (check REN-023)
    Sweep-->>Consumer: DecorationSegment list and Widget anchors
```

---

## 4. Epoch Protocol, Patch Operations & Session Lifecycle (`patch/` & `session/`)

### 4.1 Epoch & Automatic Reset Rules (`REN-014`, `RESYNC_REQUIRED`)
- `RenderSession::new` starts uninitialized (`current_epoch() == None`); calling `update()` before `reset()` returns `Err(RESYNC_REQUIRED)` (`REN-014`).
- `reset()` emits `ResetUpdate` at `RenderEpoch(1)` (or `prev_epoch + 1` on explicit reset).
- Every `update()` transitions `from_epoch -> to_epoch` (`from_epoch + 1`), automatically emitting `UpdateBody::Reset` on `DocumentReplaced`, `RegistryChanged`, `DiscontinuousChanges`, or `EconomyRule`.

### 4.2 Content & Decoration Patch Operations (`REN-004`, `PATCH_INVALID`)
- **Content Ops (`PatchOp`):**
  1. `BlockInsert { parent, anchor: SiblingAnchor, subtree: BlockNodeHandle }`
  2. `BlockRemove { block_id }`
  3. `BlockMove { block_id, new_parent, anchor: SiblingAnchor }`
  4. `BlockRetag { block_id, kind, class, role, children_layout, nesting_depth, editable, attrs, marker, table, table_grid, island, placeholder, semantics }`
  5. `BlockAttrs { block_id, nesting_depth, editable, set_attrs, unset_attrs, marker, table, table_grid, island, semantics }`
  6. `TextEdit { block_id, offset, deleted_len, inserted_runs, unit }`
  7. `TextRestyle { block_id, start, end, add_styles, add_link, remove_roles, unit }`
  8. `ContentReplace { block_id, content }`
- **Atomic `apply_patches`:** Clones touched paths in a candidate tree, rejects missing targets, duplicate block IDs, ancestor-into-descendant cycles, unit mismatches, or mid-scalar/out-of-bounds offsets with `PATCH_INVALID` (`REN-004`), and leaves the input `RenderTree` bit-for-bit untouched on failure.

### Diagram 3 — RenderSession Epoch & Synchronization State Machine

```mermaid
stateDiagram-v2
    [*] --> Uninitialized
    Uninitialized --> SyncedEpoch : session.reset() -> ResetUpdate (epoch = 1)
    Uninitialized --> RejectedResync : session.update() before reset -> RESYNC_REQUIRED

    SyncedEpoch --> SyncedEpoch : Incremental Update (fromEpoch -> toEpoch, atomic commit)
    SyncedEpoch --> SyncedEpoch : Auto Reset (DocumentReplaced / RegistryChanged / EconomyRule)
    SyncedEpoch --> SyncedEpoch : Err(REN-019..028) or Unwind -> SessionState unchanged

    state ConsumerMirror {
        [*] --> Unmounted
        Unmounted --> MirrorSynced : apply_reset(toEpoch)
        MirrorSynced --> MirrorSynced : apply_update (local_epoch == fromEpoch)
        MirrorSynced --> Desynced : Epoch gap/dup -> Err(RESYNC_REQUIRED)
        MirrorSynced --> PatchRejected : Invalid op/cycle/offset -> Err(PATCH_INVALID, tree intact)
        Desynced --> MirrorSynced : Request session.reset() -> apply_reset
        PatchRejected --> MirrorSynced : Request session.reset() -> apply_reset
    }
```

### Diagram 4 — Session Reset, Localized Edit & Reference Projection Sequence

```mermaid
sequenceDiagram
    participant Host as Host / Conformance Driver
    participant Eng as EditorEngine (Phase 02)
    participant Sess as RenderSession (Phase 03)
    participant Ref as ReferenceRenderer

    Host->>Sess: reset(RenderInput from EditorState)
    Sess-->>Host: ResetUpdate (toEpoch = 1, RenderTree)
    Host->>Ref: apply_reset(ResetUpdate)
    Host->>Eng: dispatch_intent(InsertText "!")
    Eng-->>Host: ChangeSet (updated_blocks = [b1])
    Host->>Sess: update(RenderInput, [&ChangeSet])
    Sess->>Sess: fast_in_place_path_update (O(depth), 4.24 us at 100k)
    Sess-->>Host: Update (1 -> 2, [TextEdit], selection = Caret)
    Host->>Ref: apply_update(Update)
    Ref->>Ref: Verify epoch 1 == fromEpoch & apply_patches atomically
    Host->>Ref: project()
    Ref-->>Host: Canonical RenderProjection (matches fresh build_full)
```

---

## 5. Geometry Ports, Error Catalog & Platform-Renderer Contract (`ports/`)

### 5.1 `GeometryPort` & `BlockMetricsCache` (`REN-018`)
- Coordinates use `FixedPx(i32)` (`1/64` logical px, `Q26.6`).
- `BlockMetricsCache::record_report` validates `report.epoch == active_epoch` (returning `STALE_GEOMETRY` on mismatch) and `width/height >= 0`. Uncached blocks return `GEOMETRY_UNAVAILABLE`.
- `GeometryPort` queries (`hit_test`, `caret_rect`, `selection_rects`, `resolve_scroll_offset`, `line_boxes`, `measure_text`) validate epoch freshness (`STALE_GEOMETRY`), block availability (`GEOMETRY_UNAVAILABLE`), and grapheme boundaries (`HitTestResult::validate` -> `REN-010`).

### Diagram 5 — Geometry Query & BlockMetricsReport Epoch Protocol Sequence

```mermaid
sequenceDiagram
    participant Core as RenderSession or Caller
    participant Cache as BlockMetricsCache
    participant Port as GeometryPort (Platform or FakeLayout)

    Port->>Cache: record_report(epoch 2, block_id, width64, height64)
    alt report.epoch != cache.epoch
        Cache-->>Port: Err(STALE_GEOMETRY / REN-018)
    else matching epoch
        Cache-->>Port: Ok(())
    end

    Core->>Port: caret_rect(epoch 2, block_id, offset, affinity)
    alt query.epoch != port.epoch
        Port-->>Core: Err(STALE_GEOMETRY / REN-018)
    else block unmaterialized or offscreen
        Port-->>Core: Err(GEOMETRY_UNAVAILABLE)
    else measured block
        Port-->>Core: LogicalRect (Q26.6 FixedPx and VisualDirection)
        Core->>Port: hit_test(caret_rect.center(), epoch 2)
        Port-->>Core: HitTestResult (validated on UAX 29 grapheme boundary, REN-010)
    end
```

### 5.2 Normative Platform-Renderer Contract (Phases 06–09)
1. **Strict Epoch Gate (`REN-014`):** Reject any `Update` where `local_epoch != update.from_epoch` with `RESYNC_REQUIRED` and recover via `ResetUpdate`.
2. **Atomic Batch Application (`REN-004`):** Validate all `PatchOp`s and `DecorationPatchOp`s before mutating UI state; on `PATCH_INVALID`, leave rendered state unchanged.
3. **Anchor-Addressed Siblings:** Resolve `SiblingAnchor::{FirstChild, AfterSibling(BlockId)}` by `BlockId`, never array offsets.
4. **Lossless Text & Segment Layering (`REN-007`, `REN-008`, `REN-011`):** Preserve all Unicode scalars, `\n` hard breaks, and `U+FFFC` atoms; layer decorations by `(Reverse(priority), DecorationId)`.
5. **Untrusted Content & Link Containment (`REN-009`, `REN-015`, `REN-027`):** Render `Unsafe`/`Unknown` links inertly; treat `IslandDescriptor.untrusted_props_json` as untrusted data (never `innerHTML`); render `IslandFallback` when `island.kind` is unsupported; render `PlaceholderDescriptor` non-editably.
6. **Assistive-Technology Mapping (`REN-006`):** Expose `Semantics` in document pre-order per `contracts/a11y/semantics.json`.
7. **Epoch-Tagged `Q26.6` Geometry (`REN-018`):** Implement `GeometryPort` and push `BlockMetricsReport`s in `FixedPx(i32)` (`1/64` px) with `hit_test(caret_rect(pos).center()) == pos` round-trip accuracy on grapheme boundaries.
8. **Test Projection Extraction (`REN-005`):** Implement test-mode `extractProjection()` matching `contracts/schemas/v1/render/projection.schema.json` across all applicable `contracts/vectors/render/` vectors (modulo the 5 permitted differences in [ADR-R01](adr/ADR-R01-confirm-design-b-view-model-rendering.md)).
