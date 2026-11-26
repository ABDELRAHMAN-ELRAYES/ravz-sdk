# Phase 02 — Normative Specification

> **Authority:** Source of truth is `crates/ravz-editor` and `crates/ravz-doc/src/kernel` paired with [`contracts/schemas/v1/editor/`](../../../contracts/schemas/v1/editor/) and [`contracts/errors/codes.json`](../../../contracts/errors/codes.json) (rendered to [`docs/invariants.md`](../../invariants.md)).

## 1. Selection, Normalization & Tracked Anchors (`crates/ravz-editor/src/selection/`)

- **`TextPosition { block_id: BlockId, offset: usize }`:** Canonical UTF-8 byte offset inside `block_id`. Never uses global flattened tree offsets.
- **`Selection` Variants:**
  - `Selection::None` (empty document fallback)
  - `Selection::Collapsed(TextPosition)`
  - `Selection::TextRange { anchor: TextPosition, focus: TextPosition, direction: Forward | Backward }`
  - `Selection::Block(Vec<BlockId>)` (non-empty contiguous siblings sharing one `ParentId`)
- **Invariants & Deterministic Normalization (`SEL-*`):**
  - `SEL-INVALID-BLOCK` (`SEL-001`): Referenced `BlockId` must exist in `Document`.
  - `SEL-CAPABILITY-INVALID` (`SEL-006`): `Collapsed` and `TextRange` may only address blocks with `TextCapability::RichText | PlainText`; `TextCapability::None` leaf blocks (`divider`, `image`, `file`) use `Selection::Block`.
  - `SEL-INVALID-OFFSET`: Offset must lie within `[0, len_utf8()]` and never split a UTF-8 scalar or 3-byte `InlineNode` (`\u{FFFC}`).
  - **Grapheme Snapping (`SEL-002`):** `normalize_selection_grapheme` snaps mid-grapheme offsets in `SnapDirection::{Backward, Forward}` and emits `TelemetryEvent::SelectionRepaired`—**exempting** the active composing block during IME composition.
  - `SEL-NON-CONTIGUOUS-BLOCKS` (`SEL-003`): `validate_contiguous_block_selection` rejects block selections spanning different parents or skipping siblings.
- **Accessibility Seam (`SelectionSummary`):** `engine.selection_summary()` returns `{ kind, touched_blocks, covered_utf8_bytes, crosses_blocks, at_block_start, at_block_end }`.
- **Tracked `AnchorTable` (`MAX_ANCHORS = 4,096`):** `create_anchor(pos, Bias::{Before, After})` returns an `AnchorId` mapped automatically across every local and remote `PositionMap`, setting `deleted = true` when its underlying span or block is removed.

### Diagram 1 — Selection & Anchor Lifecycle State Machine

```mermaid
stateDiagram-v2
    [*] --> RawSelection
    RawSelection --> RejectedError : Missing block, non-text capability, or non-contiguous siblings
    RawSelection --> GraphemeSnapped : Mid-grapheme offset snapped (SelectionRepaired telemetry)
    RawSelection --> ValidActive : Already on valid grapheme boundary (or composing block)
    GraphemeSnapped --> ValidActive : Stored in EditorState + stored_marks synced
    ValidActive --> MappedAlive : Commit maps position via PositionMap (Bias Before or After)
    ValidActive --> FallbackRepaired : Target block deleted -> nearest surviving block or None
    MappedAlive --> ValidActive : Selection and AnchorRecords updated atomically
    FallbackRepaired --> ValidActive : Deterministic fallback applied
```

---

## 2. `PositionMap`, `RollbackJournal` & Atomic Dispatch (`kernel/` & `dispatch/`)

### 2.1 `PositionMap` Semantics (`MAP-001`)

| Step Variant | `Bias::Before` Behavior | `Bias::After` Behavior |
| --- | --- | --- |
| `TextInsert { block_id, offset, len }` | Shifts `+len` only if `pos.offset > offset` | Shifts `+len` if `pos.offset >= offset` |
| `TextDelete { block_id, start, end }` | Collapses `[start..=end]` to `start`; shifts `> end` left by `end - start` | Same; `AnchorTable` marks strictly interior offsets `deleted = true` |
| `BlockSplit { old_block_id, offset, new_block_id }` | Stays at end of `old_block_id` when `pos.offset == offset`; `> offset` moves to `new_block_id` (`pos - offset`) | Moves to `(new_block_id, 0)` when `pos.offset == offset`; `> offset` moves to `new_block_id` |
| `BlockMerge { target_id, source_id, target_prev_len }` | Positions in `source_id` move to `target_id` at `pos.offset + target_prev_len` | Same |
| `BlockDelete { deleted_ids, fallback }` | Returns `MappedPosition::Deleted { fallback }` (clamped to valid UTF-8 / `InlineNode` boundary) | Same |

Supplied step maps are verified against `ChangeSet` touched/inserted/deleted sets via `verify_supplied_step_map`, failing with `MAP-INCONSISTENT-STEPMAP` on forged steps.

### 2.2 All-or-Nothing Dispatch Pipeline

1. **Mode Check:** Mutating `User`-origin commands/intents in `EditorMode::ReadOnly` fail immediately with `CMD-READ-ONLY`.
2. **Composition Conflict Check:** Mutations targeting an actively composing block enforce `CompositionConflictPolicy` (`RejectWithConflict` -> `CMP-ACTIVE-CONFLICT`, or `AutoCancel`).
3. **Two-Phase Plan:** `Command::plan` validates preconditions and builds a `TransactionPlan` (`MAX_OPS_PER_TX = 4,096`).
4. **Journaled Execution + Normalizers:** `TransactionExecutor::execute_with_normalizer` records first-touch pre-states in `RollbackJournal`, executes primary operations, validates touched blocks/parents, and runs `Extension::normalize_transaction` up to `MAX_NORMALIZE_PASSES = 4`. Non-convergence or any error replays the journal in reverse (`EXT-NORMALIZE-LOOP` / `TX-*`), leaving `EditorStateDump` bit-for-bit unchanged.
5. **Post-Commit Mapping & Side Effects:** Advances `revision`, maps `Selection`, `DecorationSet`, and `AnchorTable` through `PositionMap`, syncs `stored_marks`, records `HistoryStack` (if `add_to_history`), appends `RecentChangeLog` and `PendingCommit`, emits `CommitEntry` to `CommitSink`, notifies matching `ChangeSubscriber`s, and drains `DeferredCommandQueue` (`MAX_DEFERRED_COMMANDS = 64`) in FIFO order.

### Diagram 2 — Command Availability, Capabilities & Dispatch Sequence

```mermaid
sequenceDiagram
    participant UI as Toolbar or Adapter
    participant Engine as EditorEngine
    participant Cache as CapabilitiesCache
    participant Cmd as Command Planner
    participant Exec as TransactionExecutor

    UI->>Engine: capabilities()
    Engine->>Cache: get_or_compute(state)
    Cache-->>UI: Capabilities (active_marks, can_undo, can_indent, heading_level)
    UI->>Engine: can_execute(Command)
    Engine->>Cmd: dry-run plan with ProbeIdGen
    Cmd-->>UI: true or false (agrees with dispatch_command)
    UI->>Engine: dispatch_command(Command)
    Engine->>Cmd: plan(state, id_gen)
    Cmd-->>Engine: PlannedAction Transaction(plan)
    Engine->>Exec: execute_with_normalizer(plan, 4)
    Exec-->>Engine: Ok(TransactionOutcome)
    Engine-->>UI: Ok(ChangeSet)
```

### Diagram 3 — Atomic Journaled Rollback Sequence

```mermaid
sequenceDiagram
    participant Caller
    participant Engine as EditorEngine
    participant Exec as TransactionExecutor
    participant Journal as RollbackJournal
    participant Doc as Document
    participant Ext as ExtensionRegistry

    Caller->>Engine: dispatch_command(cmd)
    Engine->>Exec: execute_with_normalizer(plan, 4)
    Exec->>Journal: snapshot touched blocks and parent child lists
    Exec->>Doc: apply operations
    Exec->>Ext: collect_normalizations(doc, touched)
    alt Pass 5 Still Emits Ops or Invariant Fails
        Exec->>Journal: rollback(doc) in reverse order
        Exec-->>Engine: Err(EXT-NORMALIZE-LOOP or Domain Error)
        Engine-->>Caller: Err(EditorError) - EditorStateDump bit-identical, 0 notifications
    else Converges Within 4 Passes
        Exec-->>Engine: Ok(TransactionOutcome)
        Engine->>Engine: advance revision, map selection/anchors/decorations, push history
        Engine-->>Caller: Ok(ChangeSet)
    end
```

---

## 3. Built-In Command Catalog & Key Behavior Policies (`commands/`)

### 3.1 Built-In Commands (`35` Variants)

| Family | Commands | Availability & Refusal Rules |
| --- | --- | --- |
| **Text & Inline** | `InsertText`, `DeleteBackward`, `DeleteForward`, `InsertInlineNode`, `UpdateBlockContent` | Requires editable mode and valid text selection (`CMD-READ-ONLY`, `CMD-CANNOT-EXECUTE`, `SEL-*`) |
| **Formatting Marks** | `ToggleMark`, `ApplyMark`, `RemoveMark`, `ApplyLink`, `RemoveLink` | Collapsed `ToggleMark` mutates `stored_marks` only; `ApplyLink` validates `TXT-UNSAFE-URL`; skips non-`RichText` blocks across multi-block ranges |
| **Block Structure** | `SplitBlockAtSelection`, `MergeWithPreviousBlock`, `InsertBlockBefore`, `InsertBlockAfter`, `InsertBlockAfterTarget`, `InsertChildBlock`, `DeleteSelectionOrBlock`, `DeleteBlocks`, `DuplicateBlocks`, `ReplaceBlock` | Preserves `BlockId` on survivor; `DuplicateBlocks` mints fresh IDs; prevents deleting last remaining root text block cleanly |
| **Hierarchy & Reorder** | `IndentBlock`, `OutdentBlock`, `MoveBlock`, `MoveBlocks`, `MoveBlockUp`, `MoveBlockDown` | Preserves `BlockId`; rejects ancestor cycles (`STR-CYCLE-DETECTED`) and disallowed parent-child pairs (`SCH-*`) |
| **Type & Properties** | `ChangeBlockType`, `TransformBlocks`, `ToggleTodo`, `ToggleCollapse`, `UpdateBlockProperties`, `UpdateDocumentMetadata` | `ChangeBlockType` enforces `ChildConversionPolicy` (`RejectIfDisallowed`, `LiftToParent`, `CascadeDelete`) |
| **Slash, History & Custom** | `ExecuteSlashCommand`, `Undo`, `Redo`, `Custom` | `Undo`/`Redo` check `HIS-NOTHING-TO-UNDO`/`REDO`; `Custom` checks `CMD-UNKNOWN-COMMAND` |

### 3.2 Key Behavior Contract (`commands/policies/`)

| Trigger | Context | Deterministic Engine Behavior |
| --- | --- | --- |
| `Enter` (`SplitBlockAtSelection`) | Mid-`Paragraph` or mid/end-`Heading` | Splits rich text and marks; trailing block is `core.paragraph`; caret at `(new_id, 0)` |
| `Enter` | Non-empty list item (`bullet`, `numbered`, `todo`) | Creates sibling of same list kind (`checked: false` for new `todo_item`) |
| `Enter` | Empty nested list item | Outdents one level under grandparent |
| `Enter` | Empty top-level list item | Converts in-place to `core.paragraph` (preserves `BlockId`) |
| `Shift+Enter` (`InsertHardBreak`) | Text selection | Inserts `InlineSegment::HardBreak` (`1` UTF-8 byte, `1` UTF-16 unit) |
| `Backspace` (`DeleteBackward`) | Inside text (`offset > 0`, `Grapheme`) | Deletes one full UAX #29 extended grapheme cluster (ZWJ Emoji, Arabic tashkeel) |
| `Backspace` | Offset `0` of nested list item | Outdents one level |
| `Backspace` | Offset `0` of `Heading` / `Quote` / `Callout` / top-level list | Converts in-place to `core.paragraph` |
| `Backspace` | Offset `0` of `Paragraph` after compatible text block | Merges into previous block (`prev_id` survives); caret at join offset |
| `Backspace` | Offset `0` after non-text leaf (`Divider` / `Image` / `File`) | First press selects `Selection::Block(vec![prev_id])`; second press deletes it |
| `Tab` / `Shift+Tab` | List item or indentable block | `IndentBlock` under previous container sibling / `OutdentBlock` under grandparent |
| Vertical / Line / Visual Caret | `move_caret_vertical`, `move_caret_line_boundary`, `move_caret_visual` | Delegates to `LayoutQuery` preserving `GoalColumn` and RTL visual inversion; refuses with `CMD-LAYOUT-UNAVAILABLE` when `LayoutQuery` is `None` |

---

## 4. Input Intents, IME Composition, History Rebasing, Plugins & Clipboard

### 4.1 `InputIntent` & IME Composition (`CMP-001`..`CMP-003`, `CMP-QUEUE-OVERFLOW`)

- **Commit-on-End:** `StartComposition` and `UpdateComposition` mutate only `EditorState.composition` (`0` document ops, `0` history entries). `CommitComposition { final_text }` computes `minimal_common_diff` against the initial span and commits **one** atomic transaction and **one** history group.
- **Queued Foreign Changes:** `apply_remote` transactions touching `comp.block_id` are queued in `queued_remote_txs` (`max_queued_remote_txs = 128`) and flushed in order once `CommitComposition` or `CancelComposition` finishes. Exceeding `128` emits `RemoteQueueOverflow` + `CompositionCancelled`, clears composition, and flushes the queue.
- **Mode & Replace Cancellation:** Switching `set_mode(EditorMode::ReadOnly)` or calling `replace_document` cancels any active composition cleanly.

### Diagram 4 — IME Composition & Queued Remote Flush Sequence

```mermaid
sequenceDiagram
    participant IME as Mobile or Browser IME
    participant Peer as Remote Sync Caller
    participant Engine as EditorEngine
    participant Doc as Document

    IME->>Engine: StartComposition(block_id, offset_utf16)
    Engine->>Engine: set CompositionState(active = true)
    IME->>Engine: UpdateComposition(pending_text, sel_utf16)
    Engine->>Engine: update transient pending_text only (0 Doc ops)
    Peer->>Engine: apply_remote([remote_tx on block_id])
    Engine->>Engine: enqueue remote_tx in queued_remote_txs
    IME->>Engine: CommitComposition(final_text)
    Engine->>Doc: minimal_common_diff -> 1 atomic tx + 1 undo group
    Engine->>Doc: flush queued_remote_txs in FIFO order + rebase HistoryStack
    Engine-->>IME: Ok(ChangeSet)
```

### 4.2 `HistoryStack` Grouping & Foreign-Origin Rebasing (`HIS-001`..`HIS-003`)

- **Grouping:** Coalesces contiguous same-block typing or backward deletion within `group_window_ms = 500 ms` (via injected `Clock`), capped at `max_depth = 200` and `max_bytes = 16 MiB`.
- **Foreign-Origin Isolation (`HIS-003`):** When `apply_remote` commits a `Remote` transaction, `rebase_history_stack` maps every local `HistoryEntry` (`forward_ops`, `inverse_ops`, `selection_before`, `selection_after`) across the remote `PositionMap`. Operations whose target block or span was deleted by the remote change are dropped (`TelemetryEvent::PendingDropped`), guaranteeing **`undo()` never reverses remote peer edits**.

### Diagram 5 — History Grouping & Foreign-Origin Rebase State Machine

```mermaid
stateDiagram-v2
    [*] --> EmptyHistory
    EmptyHistory --> OpenGroup : User typing commit (creates group_id)
    OpenGroup --> OpenGroup : Contiguous typing within 500ms on same block (coalesced)
    OpenGroup --> SeparateGroup : Pause > 500ms, cursor jump, or structural command
    SeparateGroup --> OpenGroup : Subsequent typing
    OpenGroup --> RebasedGroup : Remote tx applied -> rebase_history_stack maps offsets
    RebasedGroup --> UndoneToRedo : undo() replays rebased inverse_ops (remote edits preserved)
    UndoneToRedo --> OpenGroup : redo() replays rebased forward_ops
    UndoneToRedo --> OpenGroup : New User edit clears redo stack
```

### 4.3 Input Rules, Keymaps, Search Plugin & Clipboard Codec

- **`InputRuleSet` (`input/rules.rs`):** Converts `# `..`### ` -> Heading, `- ` / `* ` -> Bullet list, `1. ` -> Numbered list, `[] ` / `[x] ` -> Todo item, `> ` -> Quote, ```` ``` ```` -> Code block, and `**bold**` / `*italic*` / `` `code` `` / `~~strike~~` into a separate history group (skipped inside `core.code` and during composition) so immediate `Undo` restores the literal trigger characters.
- **`Keymap` (`plugins/keymap.rs`):** Normalizes `Mod` (`Meta` on `KeyPlatform::Apple`, `Ctrl` on `KeyPlatform::Standard`) and rejects duplicate chords with `PLG-DUPLICATE-KEYBINDING`.
- **`SearchPlugin` (`plugins/search.rs`):** Emits `"search.match"` and `"search.active"` `Decoration`s mapped across edits via `PositionMap` without entering `HistoryStack`.
- **Clipboard Slice Codec (`clipboard/codec.rs`):** `encode_slice_json` / `decode_slice_json` (`application/x-ravz-slice+json`, `sliceVersion: 1`) uses the bounded iterative parser, enforcing `CodecLimits`, `MAX_PASTE_BLOCKS = 5,000`, `MAX_SLICE_DEPTH = 16`, URL allowlisting (`TXT-UNSAFE-URL`), and safe color tokens (`TXT-INVALID-MARK`), minting fresh `BlockId`s on paste.

---

## 5. Normative Phase 02 Error & Invariant Code Catalog

Machine-readable source: [`contracts/errors/codes.json`](../../../contracts/errors/codes.json) (rendered to [`docs/invariants.md`](../../invariants.md)).

| Error Code | Domain | Trigger Condition |
| --- | --- | --- |
| `TX-ATOMIC-ROLLBACK` | Transactions | Explicit transaction rollback reason |
| `TX-LIMIT-EXCEEDED` | Transactions | `plan.ops.len() > MAX_OPS_PER_TX` (`4,096`) or `MAX_PASTE_BLOCKS` (`5,000`) |
| `TX-EMPTY-PLAN` | Transactions | `TransactionPlan` contains `0` operations |
| `TX-PRECONDITION-FAILED` | Transactions | Internal operation precondition failed |
| `MAP-INVALID-BOUNDARY` | Mapping | Invalid UTF-8 boundary encountered during position mapping |
| `MAP-DELETED-TARGET` | Mapping | Target block deleted during mapping |
| `MAP-INCONSISTENT-STEPMAP` | Mapping | Supplied `PositionStep` references untouched block or invalid range |
| `CMD-CANNOT-EXECUTE` | Commands | Command preconditions unsatisfied in current `EditorState` |
| `CMD-READ-ONLY` | Commands | Mutating user command/intent dispatched while `EditorMode::ReadOnly` |
| `CMD-UNKNOWN-COMMAND` | Commands | Unregistered `Command::Custom` name |
| `CMD-LAYOUT-UNAVAILABLE` | Commands | Visual/line caret navigation invoked without an attached `LayoutQuery` port |
| `SEL-INVALID-BLOCK` | Selection | Selection addresses missing `BlockId` or empty block vector |
| `SEL-CAPABILITY-INVALID` | Selection | Text selection addresses a `TextCapability::None` block |
| `SEL-INVALID-OFFSET` | Selection | Byte offset out of bounds or mid-scalar / mid-`InlineNode` |
| `SEL-NON-CONTIGUOUS-BLOCKS` | Selection | Block selection IDs span multiple parents or non-contiguous siblings |
| `CMP-NOT-ACTIVE` | Composition | `Update` / `Commit` / `CancelComposition` with no active IME session |
| `CMP-ACTIVE-CONFLICT` | Composition | Mutating command targets active composing block under `RejectWithConflict` |
| `CMP-INVALID-OFFSET` | Composition | Composition UTF-16 or UTF-8 offset out of bounds |
| `CMP-QUEUE-OVERFLOW` | Composition | Queued remote transactions during active composition exceeded ceiling |
| `CLP-MALFORMED-SLICE` | Clipboard | Clipboard slice JSON failed syntax, BOM, version, or schema check |
| `CLP-LIMIT-EXCEEDED` | Clipboard | Clipboard slice exceeded byte, depth (`16`), or block (`5,000`) ceiling |
| `HIS-NOTHING-TO-UNDO` | History | `undo()` invoked with empty undo stack |
| `HIS-NOTHING-TO-REDO` | History | `redo()` invoked with empty redo stack |
| `EXT-DUPLICATE-ID` | Extensions | Duplicate `Extension::id()` registered |
| `EXT-NORMALIZE-LOOP` | Extensions | Extension normalizers failed to converge within `MAX_NORMALIZE_PASSES` (`4`) |
| `EXT-REGISTRATION-FAILED` | Extensions | `Extension::register_blocks` returned `DocumentError` |
| `PLG-DUPLICATE-KEYBINDING` | Plugins | `Keymap::bind` called with an already-bound `KeyChord` |
| `EDT-LIMIT-EXCEEDED` | Editor | Exceeded `max_anchors`, `max_pending_commits`, or `max_deferred_commands` |
| `EDT-RESYNC-REQUIRED` | Editor | `changes_since(rev)` requested evicted or pre-`replace_document` revision |
| `EDT-REMOTE-REJECTED` | Editor | Remote transaction in `apply_remote` failed atomic execution |
