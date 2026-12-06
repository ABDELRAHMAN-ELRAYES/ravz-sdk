# ADR-X07: Creation-Time Schema Fixation, Reconfiguration by Recreation & Degradable Persistence Interplay

**Purpose:** Prevent mid-session schema invalidation hazards while guaranteeing lossless document round-trips when custom extensions are absent or upgraded (`§8.5`, `§9.8`).

- **Status:** Accepted (`2026-12-06`)
- **Owners:** `crates/ravz-extension/src/contributions/schema.rs`, `crates/ravz-extension/src/registry.rs`, `crates/ravz-api`
- **Related:** `ADR-D06`, `ADR-D10`, `ADR-R06`

## Context
Mutating `BlockRegistry` or `ViewRegistry` while undo/redo history stacks, active selections, and incremental `RenderSession` epochs reference existing blocks introduces severe state-invalidation complexity. At the same time, documents authored with custom blocks (`acme.alert.banner`) or inline atoms (`acme.badge.pill`) must open safely in editors that do not have those extensions installed, allow editing surrounding content, and save back without losing custom block payloads.

## Decision
1. **Creation-Time Schema Fixation (`EXT-017`):** Extensions contributing `blocks`, `inlines`, `marks`, or `nodeViews` must be supplied in `CreateConfig.extensions` at editor creation, producing an immutable `schemaFingerprint` and `canonicalMarkOrder`. Post-create `register_extension` rejects schema-contributing manifests with `EXT-017` while permitting dynamic non-schema extensions (commands, keymaps, UI items).
2. **Reconfiguration by Recreation:** Changing the active schema set uses the deterministic `exportDocument() -> createEditor({ documentJson, extensions: nextSet }) -> dispose(old)` pattern (measured at `< 1.5 ms` for typical documents).
3. **Two-Tier Persistence Metadata (`EXT-018`, `EXT-019`):**
   - `ravz-doc`'s top-level `requiredExtensions` remains reserved for hard-mandatory extensions where load **must** fail (`UnsupportedExtension`) if absent.
   - Degradable Phase 5 extensions stamp `metadata.attributes["ext.usedExtensions"]` and `metadata.attributes["ext.kindVersions"]` upon export.
   - Opening such a document with `preserveUnknownBlocks: true` (`UnknownBlockPolicy::PreserveInert`) without the authoring extension preserves unknown blocks/inlines opaquely, projects `ViewClass::Placeholder`, emits `EXT-019` warnings (`EXT-018` on `kindVersion` skew), and restores full custom typing/views losslessly when reloaded with the extension installed.

## Alternatives Considered
- **Hot-Mutating `BlockRegistry` In-Place:** Rejected because historical undo `DocOp`s and cached `RenderSession` subtrees assume a stable `BlockRegistry` per session epoch.
- **Using Hard `requiredExtensions` for All Custom Blocks:** Rejected because missing optional UI/callout extensions would lock users out of opening their documents.

## Consequences
- Schema invariants remain immutable throughout an editor handle's lifetime, and cross-host persistence is provably lossless (`ext-schema-004` & `test-reference-extensions.mjs`).

## When to Revisit
In Phase 10 if declarative `kindVersion` N -> N+1 property-migration transforms are added to extension manifests.
