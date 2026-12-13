# Phase 7 Normative Specification

**Purpose:** Record the platform-neutral Complete Editor behavioral contract, `<RavzEditor>` props and imperative handle, dynamic vs. reinitializing props, Layer 1 public-API additions (`§22.4`), and styling contract summary.

## 1. Platform-Neutral Complete Editor Contract

1. Initializes from `defaultDocument` (or empty) with an accessible loading state until the Rust/WASM engine is ready.
2. Emits `onReady`, `onChange`, `onSelectionChange`, `onFocus`, `onBlur`, and `onError` notifications carrying **summaries only** (never document text).
3. Exposes `RavzEditorHandle` (`focus`, `blur`, `getDocument`, `replaceDocument`, `run`, `canRun`, `undo`, `redo`, `getSelectionSummary`, `getEditor`).
4. Switches `readOnly` / `mode`, `theme`, `toolbar`, `layout`, `icons`, `messages`, `dir`, `locale`, `shortcuts`, `assets`, and `statusSlot` dynamically without losing document content, selection, or undo history.
5. Owns and disposes self-created editors once; never disposes externally supplied `editor` instances.
6. Isolates chrome rendering failures inside `ShellErrorBoundary` and per-surface `ChromeSurfaceBoundary` while keeping engine ownership outside every boundary.

## 2. Additive Layer 1 Public-API Seams (`§22.4`)

All additions are backward-compatible, tested in their own packages, and snapshotted in `contracts/api/`:
- `crates/ravz-api`: wire decode for existing `Command::ExecuteSlashCommand`; additive fields in `encode_capabilities_json` (`partialMarks`, `activeBlockId`, `activeBlockType`, `headingLevel`, `todoChecked`, `activeLink`, `tableContext`, `schemaFeatures`, `refusalReasons`).
- `@ravz/core`: `commands.{insertBlockBefore, insertBlockAfterTarget, deleteBlocks, duplicateBlocks, moveBlock, moveBlockUp, moveBlockDown, changeBlockType, updateBlockProperties, executeSlashCommand}` and `preloadWasm()`.
- `@ravz/web`: `WebGeometryPort.{blockRect, blockIdAtPoint}` and `RAVZ_BLOCK_DRAG_MIME` delegated block-move drop handling.
- `@ravz/react`: `useCapabilityDetails`, `useSchemaFeatures`, `useSurfaceGeometry`, `useEffectiveShortcuts`, `formatShortcutChord`, `preloadRavz`, `assertSingleReactCopy`, and public re-exports of `commands`, `RavzError`, `isRavzError`, `PROTOCOL_VERSION`, `SDK_VERSION`, `CONTRACT_BUILD_HASH`, `DOM_CONTRACT_ATTRIBUTES`, `RAVZ_BLOCK_DRAG_MIME`, and wire types so `@ravz/react-kit` never imports `@ravz/core` or `@ravz/web`.
