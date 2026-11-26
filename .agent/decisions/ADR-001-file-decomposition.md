# ADR-001: File Decomposition & Sub-Directory Structure

**Status:** Accepted  
**Date:** 2026-11-24  
**Deciders:** Engineering Team

---

## Context

Several source files had grown to 500–1 500 lines each, mixing multiple orthogonal concepts in one file:

| File | Lines | Mixed concepts |
|---|---|---|
| `platforms/react-web/src/adapter/ClipboardSanitizer.ts` | 519 | HTML tokenizer · mark serializer · block mapper · HTML serializer |
| `platforms/react-web/src/types/wire.ts` | 366 | Primitive types · snapshots · delta/event types · command input union · intent input union · selection input · `RavzSdkError` |
| `platforms/react-web/src/wasm/WasmBridge.ts` | 459 | WASM exports interface · memory helpers · lifecycle (init/load) · host factory |
| `platforms/react-web/src/store/EditorStore.ts` | 424 | Equality helpers · block/selection/toolbar/composition state · subscriber registry · delta applicator |
| `platforms/react-web/src/dom/RichTextEditableBlock.tsx` | 881 | CSS helpers · caret helpers · trigger-menu sync · inline-run renderer · main editable component |
| `platforms/react-web/src/ui/FloatingToolbar.tsx` | 470 | Toolbar spec · mark button list · formatting logic · overlay layout |
| `platforms/react-web/src/public/EditorSurface.tsx` | 674 | Surface hooks · drag preview · overlay snapshot · block view orchestration · full surface render |
| `core/editor-engine/src/commands/planner.rs` | 1 489 | ID gen helper · anchor resolver · insert-op builder · subtree clone · move validator · main dispatch match · transform inner · slash-command executor |
| `bindings/ffi/src/wire/decode.rs` | 673 | Config decoder · command decoder · intent decoder · selection decoder · rich-text primitives |
| `bindings/ffi/src/wire/encode.rs` | 658 | Delta encoder · snapshot encoder · slice encoder · block writer · mark writer · props writer · selection writer · toolbar writer |

Finding a specific concept required reading many lines before locating it; editing one concept risked adjacent unrelated code.

## Decision

Apply **single-responsibility decomposition**: each file owns exactly one concept; files sharing a domain live in a named sub-directory. The rule:

> **One concept, one file. Related files, one sub-directory.**

Code is **moved, not rewritten**. No logic changes, no API changes — only physical file layout.

---

## New Directory Layout

### `platforms/react-web/src/adapter/clipboard/`

| New file | Concept |
|---|---|
| `HtmlTokenizer.ts` | Iterative bounded HTML tokenizer: `sanitizeHtmlToSlice` |
| `InlineSegmentMapper.ts` | Mark inheritance walk: `collectInlineSegments` |
| `BlockMapper.ts` | HTML → `SliceNodeWire` tree: `collectBlocksFromChildren` |
| `HtmlSerializer.ts` | `SliceNodeWire` → HTML: `serializeSliceToHtml` |
| `index.ts` | Barrel: re-exports `sanitizeHtmlToSlice`, `serializeSliceToHtml` |

> `ClipboardSanitizer.ts` becomes a barrel re-exporting from `./clipboard` (zero consumer breakage).

### `platforms/react-web/src/types/`

| New file | Concept |
|---|---|
| `primitives.ts` | Type aliases (`BlockIdString`, `ParentKey`, etc.) and `MarkSnapshot` |
| `snapshots.ts` | `BlockSnapshot`, `SelectionSnapshot`, `ToolbarSnapshot`, `CompositionSnapshot`, `DeltaPayload`, `ChangeSetSnapshot`, `FullStateSnapshot`, `DocumentSnapshot` |
| `slice.ts` | `WireSegmentInput`, `SliceNodeWire`, `DocumentSliceWire` |
| `commands.ts` | `CommandInput` union (all command variants) |
| `intents.ts` | `InputIntentInput`, `SelectionInput` |
| `errors.ts` | `RavzSdkError` class |
| `wire.ts` | Barrel: re-exports from all above (unchanged import paths for all consumers) |

### `platforms/react-web/src/wasm/`

| New file | Concept |
|---|---|
| `exports.ts` | `RavzWasmExports` interface + constants + encoder/decoder singletons |
| `hostFactory.ts` | `createHostFromExports`, `nowMonotonicMs` |
| `lifecycle.ts` | `initRavzWasm`, `initRavzWasmSync`, `isRavzWasmInitialized`, `getRavzWasmHost`, `getRavzWasmMemoryBytes` |
| `WasmBridge.ts` | Barrel: re-exports public lifecycle API (unchanged import paths) |

### `platforms/react-web/src/store/`

| New file | Concept |
|---|---|
| `equality.ts` | `marksEqual`, `selectionsEqual`, `toolbarEqual` (pure equality helpers) |
| `EditorStore.ts` | `EditorStore` class (imports from `equality.ts`) |

### `platforms/react-web/src/dom/`

| New file | Concept |
|---|---|
| `inlineRunStyles.ts` | `buildInlineRunCss`, `isLinkAllowed`, `getCaretRectOrBlockRect` |
| `triggerMenuSync.ts` | `syncTriggerMenus` |
| `RichTextEditableBlock.tsx` | `RichTextEditableBlock` React component (trimmed, imports helpers) |

### `platforms/react-web/src/ui/toolbar/`

| New file | Concept |
|---|---|
| `toolbarSpec.ts` | `ToolbarItemSpec` interface, `INLINE_MARKS` constant array |
| `FloatingToolbar.tsx` | `FloatingToolbar` React component (trimmed, imports spec) |
| `index.ts` | Barrel re-export |

> `ui/FloatingToolbar.tsx` becomes a barrel import from `./toolbar`.

### `core/editor-engine/src/commands/`

| New file | Concept |
|---|---|
| `helpers.rs` | `ProbeIdGen`, `resolve_anchor_sibling`, `build_validated_insert_op`, `clone_subtree_ops`, `validate_single_move_preconditions` |
| `dispatch.rs` | `plan_command_inner` — the routing `match` arm |
| `transform.rs` | `plan_transform_blocks_inner` |
| `slash.rs` | `plan_execute_slash_command` |
| `planner.rs` | Barrel: `mod helpers; mod dispatch; mod transform; mod slash;` + re-exports |

### `bindings/ffi/src/wire/decode/`

| New file | Concept |
|---|---|
| `config_command.rs` | `decode_create_config`, `decode_command` |
| `intent_selection.rs` | `decode_intent`, `decode_selection` |
| `primitives.rs` | `decode_text_position`, `decode_slice`, `decode_slice_node`, `decode_inline_segment`, mark/prop decoders |
| `mod.rs` | Barrel: `mod config_command; mod intent_selection; mod primitives;` + `pub use` |

> `wire/decode.rs` becomes `wire/decode/mod.rs`.

### `bindings/ffi/src/wire/encode/`

| New file | Concept |
|---|---|
| `delta_snapshot.rs` | `encode_delta`, `encode_full_snapshot` |
| `slice_block.rs` | `encode_slice`, `write_slice_node`, `write_block_snapshot` |
| `primitives.rs` | `write_rt_segments_for_wire`, `write_marks`, `write_props`, `write_prop_value`, `write_inline_attrs`, block-id/parent-id writers |
| `state_writers.rs` | `write_selection_snapshot`, `write_toolbar_snapshot`, `write_convertible_targets`, `write_composition_snapshot` |
| `mod.rs` | Barrel: modules + `pub use` |

> `wire/encode.rs` becomes `wire/encode/mod.rs`.

### `platforms/react-native/src/adapter/clipboard/`

Mirrors the web split exactly (identical file, same 4-file structure + barrel).

---

## Consequences

**Positive:**
- Each file is ≤ ~250 lines with a single concept clearly named in the filename.
- Sub-directories serve as navigation units — open the folder, pick the concept.
- Barrel files preserve all existing import paths; zero consumer-side import changes required.

**Neutral:**
- More files in the tree, but grouped in named sub-directories so IDE navigation is equivalent or better.

**Risk:**
- Rust helpers that were private `fn` within one file become `pub(super)` when moved to sibling modules — verified no visibility violations.
- Circular imports: `InlineSegmentMapper` depends on types from `HtmlTokenizer` — dependency flows inward only.
