# Phase 02 — Normative Specification (Pillar 2)

## 1. Block-Addressed Selection (`SEL-001`, `SEL-002`)

- **`TextPosition { block_id: BlockId, offset: usize }`:** Canonical UTF-8 byte offset inside `block_id`.
- **`Selection` variants:** `None`, `Collapsed(TextPosition)`, `TextRange { anchor, focus, direction: Forward | Backward }`, `Block(Vec<BlockId>)`.
- **Capability rules (`SEL-002`):** `Collapsed` and `TextRange` may only address blocks with `TextCapability::RichText | PlainText` on validated UTF-8 boundaries (`SEL-INVALID-OFFSET` / `SEL-CAPABILITY-INVALID`). Leaf non-text blocks (`core.divider`, `core.image`, `core.file`) use `Selection::Block`.
- **Mark synchronization:** Collapsed `ToggleMark` updates `EditorState.stored_marks` with zero document mutation and zero history entry. Moving selection updates `stored_marks` from the character immediately preceding the cursor (`offset == 0` inherits the first segment's marks). Cross-block `TextRange` formatting walks pre-order document traversal, skipping non-`RichText` blocks inside one atomic transaction.

## 2. Transactions, `PositionMap` & `ChangeSet`

- **Atomicity (`TX-001`):** `RollbackJournal` snapshots first-touch `Block` slots, `ParentId` child vectors (including siblings when localized base-62 rebalancing fires), and `deleted_block_ids` flags. Failed transactions roll back bit-for-bit.
- **Localized Cost (`TX-002`):** Never clones `Document.blocks` or `ChildrenIndex`; runs `Document::validate_targeted` (`O(touched)`).
- **Batch Limit (`TX-003`):** `MAX_OPS_PER_TX = 4,096` (`TX-LIMIT-EXCEEDED`).
- **`PositionMap` (`MAP-001`):** Maps `TextPosition` with `Bias::Before | Bias::After` across `TextInsert`, `TextDelete`, `BlockSplit`, `BlockMerge`, and `BlockDelete`, clamping surviving positions to valid UTF-8 `char` boundaries and valid `InlineNode` boundaries.
- **`ChangeSet`:** Emits `revision`, disjoint sorted `inserted_blocks`, `updated_blocks`, `deleted_blocks`, `moved_blocks`, `affected_parents`, and boolean flags (`selection_changed`, `active_marks_changed`, `history_changed`, `composition_changed`).

## 3. Key Behavior & Editing Policies (`crates/ravz-editor/src/policies.rs`)

| Action / Intent | Context | Deterministic Policy |
| --- | --- | --- |
| `SplitBlockAtSelection` | Mid-`Paragraph` or mid/end-`Heading` | Splits `RichText` & marks; new block is `core.paragraph` immediately after original; cursor moves to `(new_id, 0)` |
| `SplitBlockAtSelection` | Non-empty list item (`bullet`, `numbered`, `todo`) | Splits into same list type (`checked: false` for `core.todo_item`) |
| `SplitBlockAtSelection` | Empty nested list item | Outdents one level under grandparent after former parent |
| `SplitBlockAtSelection` | Empty top-level list item | Converts in-place to `core.paragraph` |
| `DeleteBackward` | Offset `0` of nested list item | Outdents one level under grandparent |
| `DeleteBackward` | Offset `0` of `Heading` / `Quote` / `Callout` / top-level list item | Converts in-place to `core.paragraph` |
| `DeleteBackward` | Offset `0` of `Paragraph` after text-capable sibling | Merges into previous block, normalizes runs, places cursor at join offset |
| `DeleteBackward` | Offset `0` of `Paragraph` after non-text leaf (`Divider` / `Image` / `File`) | First press selects `Selection::Block(vec![prev_id])`; second press deletes that block |
| `DeleteBackward` | Inside text (`offset > 0`, `DeleteUnit::Grapheme`) | Deletes 1 complete UAX #29 extended grapheme cluster (ZWJ Emoji, Arabic tashkeel) |
| `IndentBlock` / `OutdentBlock` | List item or indentable block | Reparents under previous child-accepting sibling / lifts under grandparent after parent; rejects cycles & disallowed child types |
| `ChangeBlockType` | Container with children → leaf type | Enforces explicit `ChildConversionPolicy` (`RejectIfDisallowed` / `LiftToParent` / `CascadeDelete`) |

## 4. History, Composition, Extensions & Slices

- **`HistoryStack` (`HIS-001`..`HIS-003`):** Uses injected `Clock::now_millis()`. Coalesces contiguous same-block typing/backward deletion within `group_window_ms = 500 ms`. Undo replays `inverse_ops` and restores `selection_before`; Redo replays `forward_ops` (with `InsertPositionedBlock` / `SplitBlock` `unretire_if_deleted: true` to restore exact retired `BlockId`s) and restores `selection_after`. Capped at `MAX_HISTORY_DEPTH = 200` and `DEFAULT_MAX_HISTORY_BYTES = 16 MiB`.
- **`CompositionState` (`CMP-001`..`CMP-003`):** `UpdateComposition` mutates only transient composition state; `CommitComposition` performs common prefix/suffix diffing into one atomic transaction; `CompositionConflictPolicy::RejectWithConflict` (default) raises `CMP-ACTIVE-CONFLICT` on conflicting block mutations.
- **`ExtensionRegistry` & `DecorationSet` (`EXT-001`, `EXT-002`):** Normalization hooks capped at `MAX_NORMALIZE_PASSES = 4` (`EXT-NORMALIZE-LOOP` rolls back atomically). Transient decorations map through `PositionMap` on every commit.
- **`DocumentSlice` & `EditorMode`:** Enforces `MAX_PASTE_BLOCKS = 5,000` and `MAX_SLICE_DEPTH = 16`, validates schemas & URLs, and mints fresh IDs. `EditorMode::ReadOnly` rejects mutations with `CMD-READ-ONLY`.

## 5. Pillar 2 Error Code Catalog (`contracts/errors/codes.json`)

| Error Code | Domain | Trigger Condition |
| --- | --- | --- |
| `TX-ATOMIC-ROLLBACK` | Transactions | Custom/transaction rollback reason |
| `TX-LIMIT-EXCEEDED` | Transactions | `plan.ops.len() > MAX_OPS_PER_TX` (`4,096`) or `MAX_PASTE_BLOCKS` (`5,000`) |
| `TX-EMPTY-PLAN` | Transactions | Transaction plan contains 0 operations |
| `TX-PRECONDITION-FAILED` | Transactions | Internal operation precondition failed |
| `MAP-INVALID-BOUNDARY` | Mapping | Invalid UTF-8 boundary during position mapping |
| `MAP-DELETED-TARGET` | Mapping | Target block deleted during mapping |
| `CMD-CANNOT-EXECUTE` | Commands | Command preconditions unsatisfied in current state |
| `CMD-READ-ONLY` | Commands | Mutating command/intent dispatched while `EditorMode::ReadOnly` |
| `CMD-UNKNOWN-COMMAND` | Commands | Unregistered `Command::Custom` name |
| `SEL-INVALID-BLOCK` | Selection | Selection references non-existent block or empty block list |
| `SEL-CAPABILITY-INVALID` | Selection | Text selection addresses `TextCapability::None` block |
| `SEL-INVALID-OFFSET` | Selection | Selection byte offset out of bounds or mid-code-point |
| `CMP-NOT-ACTIVE` | Composition | `Update`/`Commit`/`CancelComposition` with no active session |
| `CMP-ACTIVE-CONFLICT` | Composition | Mutating command conflicts with active IME composition block |
| `CMP-INVALID-OFFSET` | Composition | Composition UTF-16/UTF-8 offset out of bounds |
| `HIS-NOTHING-TO-UNDO` | History | `undo()` called when undo stack is empty |
| `HIS-NOTHING-TO-REDO` | History | `redo()` called when redo stack is empty |
| `EXT-DUPLICATE-ID` | Extensions | Duplicate `Extension::id()` registered |
| `EXT-NORMALIZE-LOOP` | Extensions | Normalizers still emit ops after `MAX_NORMALIZE_PASSES` (`4`) |
| `EXT-REGISTRATION-FAILED` | Extensions | `Extension::register_blocks` returned `DocumentError` |
