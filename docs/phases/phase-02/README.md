# Phase 02 — Headless Editor Engine

> **Status:** **Implemented** (`crates/ravz-editor`, `crates/ravz-doc/src/kernel`, `contracts/schemas/v1/editor/`, `contracts/errors/codes.json`, `docs/invariants.md`, `tests/security/hostile-inputs/editor-corpus.json`, `tests/perf/harness/core/`).
> **Host-Blocked / Deferred Verification:** Nightly `cargo-fuzz` libFuzzer targets, 32-bit native targets, and physical iOS/Android OEM IME device runs (`R-01`) are not available on this Linux host environment (see [Verification Report](verification-report.md)).

## Context

**What this phase is:** Phase 02 is the **Headless Editor Engine** (`crates/ravz-editor` + `crates/ravz-doc/src/kernel`) built directly on top of Phase 01's Block Document Engine. It owns all interactive editing state that lives in memory during an editing session and is never persisted into the canonical document JSON.

**What it does:** It translates platform-neutral user actions (`Command` and `InputIntent`) into localized, invertible atomic transactions—managing block-addressed selections, grapheme snapping, tracked `AnchorId`s, cached toolbar `Capabilities`, stored formatting marks, mobile IME composition with remote transaction queueing, `Clock`-grouped undo/redo with foreign-origin rebasing, live input rules, platform-normalized keymaps, transient mapped decorations, reference search, untrusted-safe clipboard slices, and external-store seams (`EditorSnapshot`, `changes_since`, `CommitSink`, `apply_remote`, `revert_pending`) without any UI or OS coupling.

## 1. Phase 02 Package Index

| Document | Scope | Status |
| --- | --- | --- |
| [README.md](README.md) | Architecture, module inventory, in-memory state model, seams, and cross-phase integration (5 inline Mermaid diagrams) | Implemented |
| [specification.md](specification.md) | Selection, mapping, dispatch, 35 built-in commands, key policies, IME composition, history rebasing, plugins, clipboard, and error catalog (5 inline Mermaid diagrams) | Implemented |
| [operations-and-testing.md](operations-and-testing.md) | Failure/refusal runbook, provisional resource bounds, oracle/corpus inventory, and release benchmarks (1 inline Mermaid diagram) | Implemented |
| [verification-report.md](verification-report.md) | Phase 2 gap audit, hardening summary, and exact verification command results | Implemented |
| [adr/README.md](adr/README.md) | Phase 2 ADRs (`ADR-E01` through `ADR-E13`) | Implemented |

---

## 2. Architectural Purpose & Scope Boundaries

- **Single Dispatch Funnel:** Every state mutation (`dispatch_command`, `dispatch_intent`, `set_selection`, `set_mode`, `undo`, `redo`, `apply_remote`, `revert_pending`, `replace_document`) flows through `EditorEngine` in `crates/ravz-editor/src/dispatch/`, leaving `EditorStateDump` bit-for-bit unchanged on any refusal or failure.
- **Pure-`std` Zero-Dependency Isolation (`SYS-ADR-001`):** `crates/ravz-editor` depends exclusively on `crates/ravz-doc` and Rust `std`, enforces `#![forbid(unsafe_code)]`, bans `.unwrap()` / `.expect()` / `panic!()` in library code, and reaches outside only through injected ports (`IdGenerator`, `Clock`, `TelemetryPort`, `CommitSink`, `LayoutQuery`).
- **Scope Boundary:** HTML/Markdown clipboard parsing, DOM/native view rendering, storage persistence, and OT/CRDT concurrent operation transformation are outside Phase 02 scope (handled by platform/interchange phases; Phase 02 provides `DocumentSlice`, `LayoutQuery`, `apply_remote`, and `revert_pending` seams).

### Diagram 1 — Component Structure

```mermaid
flowchart TD
    subgraph Contracts["contracts/ (Schemas, Error Registry, Vectors - Implemented)"]
        EdSchemas["schemas/v1/editor/ (selection, commands, intents, slice, commit-entry)"]
        Codes["errors/codes.json (TX, MAP, CMD, SEL, CMP, CLP, HIS, EXT, PLG, EDT)"]
        Vectors["vectors/ (editor-transactions, ime-composition)"]
    end

    subgraph Editor["crates/ravz-editor (Implemented - Pure std, forbid unsafe_code)"]
        State["state/ (EditorState, EditorSnapshot, RecentChangeLog, Ports)"]
        Sel["selection/ (Selection, Grapheme Snap, AnchorTable, StepMap Verify)"]
        Cmd["commands/ (35 Commands, Planner, Policies, CapabilitiesCache)"]
        Disp["dispatch/ (EditorEngine, Seams, DeferredCommandQueue)"]
        Inp["input/ (InputIntent, CompositionState, InputRuleSet)"]
        Hist["history/ (Clock, HistoryStack, Foreign-Origin Rebase)"]
        Clip["clipboard/ (DocumentSlice, Bounded JSON Codec, Plain Text)"]
        Plg["plugins/ (ExtensionRegistry, DecorationSet, Keymap, SearchPlugin)"]
    end

    subgraph KernelDoc["crates/ravz-doc (Phase 01 + Kernel - Implemented)"]
        Kern["kernel/ (RollbackJournal, TransactionExecutor, PositionMap, ChangeSet)"]
        Doc["model, richtext, schema, ordering, serialize"]
    end

    Disp --> State
    Disp --> Sel
    Disp --> Cmd
    Disp --> Inp
    Disp --> Hist
    Disp --> Clip
    Disp --> Plg
    Disp --> Kern
    Hist --> Kern
    Sel --> Kern
    Kern --> Doc
    Cmd -. "contract parity" .-> EdSchemas
    Editor -. "stable codes" .-> Codes
```

---

## 3. Subsystem Inventory

| Module Path | Responsibility & Owned State | Key Exported Types / Functions | Internal Dependencies |
| --- | --- | --- | --- |
| `crates/ravz-editor/src/state/` | Canonical + transient `EditorState`, `O(1)` `Send + Sync` snapshots, whole-state dumps, bounded `changes_since` log, and external ports | `EditorState`, `EditorConfig`, `EditorMode`, `EditorSnapshot`, `EditorStateDump`, `RecentChangeLog`, `ChangeSummary`, `TelemetryPort`, `TelemetryEvent`, `CommitSink`, `CommitEntry`, `LayoutQuery`, `FixedWidthFakeLayout`, `GoalColumn` | `history`, `plugins`, `selection`, `ravz-doc` |
| `crates/ravz-editor/src/selection/` | Block-addressed selection validation, UTF-8 ↔ UTF-16 helpers, UAX #29 grapheme snapping, contiguous-block check, accessibility summary, tracked `AnchorTable`, and step-map verifier | `Selection`, `TextPosition`, `AnchorId`, `AnchorTable`, `SelectionSummary`, `SnapDirection`, `validate_selection`, `normalize_selection_grapheme`, `validate_contiguous_block_selection`, `verify_supplied_step_map` | `state::ports`, `ravz-doc` |
| `crates/ravz-editor/src/commands/` | 35 built-in editing commands, two-phase `can_execute` + `plan`, Notion-style structural key policies, and cached toolbar `Capabilities` | `Command`, `CommandRegistry`, `Capabilities`, `CapabilitiesCache`, `compute_capabilities_uncached`, `policies::*` | `selection`, `state`, `ravz-doc` |
| `crates/ravz-editor/src/dispatch/` | Single-owner `EditorEngine` facade, atomic commit pipeline, topic-filtered subscribers with FIFO deferred queue, and remote/pending/layout seams | `EditorEngine`, `ChangeSubscriber`, `SubscriberTopics`, `DeferredCommandQueue`, `PendingCommit`, `RevertReport`, `RemoteBatchError` | All `ravz-editor` modules + `ravz-doc::kernel` |
| `crates/ravz-editor/src/input/` | Platform-neutral `InputIntent` vocabulary, IME commit-on-end `CompositionState` + `minimal_common_diff`, and live Markdown `InputRuleSet` | `InputIntent`, `DeleteUnit`, `CompositionState`, `CompositionConflictPolicy`, `minimal_common_diff`, `InputRuleSet` | `clipboard`, `state`, `ravz-doc` |
| `crates/ravz-editor/src/history/` | `Clock`-injected 500 ms coalescing `HistoryStack`, depth/byte eviction, and foreign-origin `PositionMap` rebasing (`HIS-003`) | `Clock`, `HistoryConfig`, `HistoryEntry`, `HistoryStack`, `HistoryError`, `rebase_history_stack`, `rebase_operation` | `ravz-doc::kernel` |
| `crates/ravz-editor/src/clipboard/` | ID-less `DocumentSlice` model, inline/block paste fitting with fresh IDs, bounded iterative `ravz.slice.v1` JSON codec, and plain-text flavor | `DocumentSlice`, `SliceNode`, `encode_slice_json`, `decode_slice_json`, `slice_to_plain_text`, `slice_from_plain_text` | `error`, `selection`, `ravz-doc` |
| `crates/ravz-editor/src/plugins/` | Declarative + trait `ExtensionRegistry` (`MAX_NORMALIZE_PASSES = 4`), mapped `DecorationSet`, platform-normalized `Keymap`, and reference `SearchPlugin` | `Extension`, `ExtensionRegistry`, `ExtensionManifest`, `DecorationSet`, `Decoration`, `Keymap`, `KeyChord`, `KeyPlatform`, `SearchPlugin` | `commands`, `error`, `ravz-doc` |
| `crates/ravz-doc/src/kernel/` | Localized `RollbackJournal`, `TransactionExecutor`, `PositionMap` (`Bias::Before`/`After`), and disjoint sorted `ChangeSet` | `TransactionExecutor`, `TransactionPlan`, `Operation`, `ExecutedOp`, `PositionMap`, `PositionStep`, `ChangeSet` | `ravz-doc` model/schema/invariants |

### Diagram 2 — Runtime Component Interaction

```mermaid
flowchart LR
    Caller["Adapter or Host Caller"] --> Engine["EditorEngine (Single Writer)"]
    Engine --> ModeGuard["Mode & Composition Guard"]
    ModeGuard --> Planner["Command::plan / Intent Planner"]
    Planner --> Exec["TransactionExecutor + RollbackJournal"]
    Exec --> Norm["ExtensionRegistry Normalizers (<= 4 passes)"]
    Exec --> PosMap["PositionMap (Step Sequence)"]
    PosMap --> MapTargets["Map Selection, DecorationSet, AnchorTable, HistoryRebase"]
    Engine --> Hist["HistoryStack (Clock Coalescing)"]
    Engine --> Log["RecentChangeLog + PendingCommits + CommitSink"]
    Engine --> Subs["ChangeSubscribers + DeferredCommandQueue"]
    Engine --> Caps["CapabilitiesCache + EditorSnapshot"]
```

---

## 4. In-Memory State, Dispatch & External-Store Architecture

- **Canonical vs. Transient Separation:** `EditorState.doc` (`ravz_doc::Document`) is the sole persisted artifact; `selection`, `stored_marks`, `composition`, `decorations`, `anchors`, `history`, `mode`, `revision`, `change_log`, and `pending_commits` live exclusively in memory per `EditorEngine` instance.
- **Localized `O(touched)` Transactions (`ADR-E02`):** `RollbackJournal` snapshots only first-touch `Block` slots and affected `ParentId` child vectors rather than cloning the whole document, keeping `InsertText` latency flat (~`5 µs` median from 1,000 to 50,000 blocks).
- **External-Store Contract (`ADR-E12`, `ADR-E13`):**
  - `EditorSnapshot` wraps `DocumentSnapshot` + immutable state inside `Arc` (`Send + Sync`, `O(1)` clone).
  - `changes_since(rev)` aggregates touched/deleted blocks and boolean domain flags across `RecentChangeLog` (`DEFAULT_MAX_CHANGE_LOG = 256`), returning `EDT-RESYNC-REQUIRED` when evicted or after `replace_document`.
  - `CommitSink` receives serializable `CommitEntry` records (`forward_ops`, `inverse_ops`, `change_set`, selections, `timestamp_ms`); sink errors emit `TelemetryEvent::CommitSinkError` without rolling back commits.

### Diagram 3 — Atomic Dispatch & Remote Queue Data Flow

```mermaid
flowchart LR
    In["Command, InputIntent, or Remote Tx"] --> CheckMode{"ReadOnly & User Origin?"}
    CheckMode -->|"Yes"| RefRO["Reject: CMD-READ-ONLY (0 state change)"]
    CheckMode -->|"No"| CompCheck{"Touches Composing Block?"}
    CompCheck -->|"User Conflict"| Pol{"Conflict Policy?"}
    Pol -->|"RejectWithConflict"| RefCmp["Reject: CMP-ACTIVE-CONFLICT"]
    Pol -->|"AutoCancel"| CancelAndRun["Clear Composition + Continue"]
    CompCheck -->|"Remote Tx"| Queue["Queue in queued_remote_txs (<= 128) or Overflow Flush"]
    CompCheck -->|"No Conflict"| Plan["Plan Operations + RollbackJournal Execute"]
    CancelAndRun --> Plan
    Plan --> NormLoop{"Normalizers <= 4 Passes?"}
    NormLoop -->|"No"| Rollback["Replay RollbackJournal -> Err(EXT-NORMALIZE-LOOP)"]
    NormLoop -->|"Yes"| Commit["Advance revision, Map Selection/Anchors/Decorations, Record History/Sink/Log"]
    Commit --> Notify["Notify Matching Subscribers + Run FIFO Deferred Queue"]
```

### Diagram 4 — Editor State Domain Model

```mermaid
erDiagram
    EDITOR_ENGINE ||--|| EDITOR_STATE : "owns"
    EDITOR_ENGINE ||--|| ANCHOR_TABLE : "tracks"
    EDITOR_ENGINE ||--|| RECENT_CHANGE_LOG : "retains"
    EDITOR_ENGINE ||--o{ PENDING_COMMIT : "tracks unacked"
    EDITOR_STATE ||--|| DOCUMENT : "mutates via kernel"
    EDITOR_STATE ||--|| HISTORY_STACK : "owns"
    EDITOR_STATE ||--|| DECORATION_SET : "maps"
    EDITOR_STATE ||--o| COMPOSITION_STATE : "active IME"
    HISTORY_STACK ||--o{ HISTORY_ENTRY : "undo and redo"
    ANCHOR_TABLE ||--o{ ANCHOR_RECORD : "maps"
    DECORATION_SET ||--o{ DECORATION : "overlays"

    EDITOR_STATE {
        u64 revision "Monotonic local revision"
        string mode "Editable or ReadOnly"
        string selection "None, Collapsed, TextRange, Block"
        string stored_marks "Sorted MarkSet"
    }
    COMPOSITION_STATE {
        u128 block_id FK "Composing BlockId"
        usize range_start "UTF-8 start offset"
        string composing_text "Transient IME text"
        usize selection_utf16 "UTF-16 caret inside composition"
    }
    HISTORY_ENTRY {
        u64 group_id PK "Coalesced group ID"
        u64 last_timestamp_ms "Injected Clock timestamp"
        usize approx_bytes "Tracked memory footprint"
    }
    ANCHOR_RECORD {
        u64 id PK "Opaque AnchorId"
        string bias "Before or After"
        bool deleted "True if span deleted"
    }
    DECORATION {
        u64 id PK "DecorationId"
        string kind "Semantic overlay key"
        i32 priority "Render sort priority"
    }
    PENDING_COMMIT {
        u64 tx_id PK "Local transaction ID"
        u64 revision "Committed revision"
    }
```

---

## 5. Cross-Phase Integration & Known Limitations

### Diagram 5 — Cross-Phase Integration

```mermaid
flowchart LR
    subgraph P1["Phase 01: Block Document Engine (Implemented)"]
        Doc["crates/ravz-doc (Document, RichText, BlockRegistry, Codec)"]
    end

    subgraph P2["Phase 02: Headless Editor Engine (Implemented)"]
        Ed["crates/ravz-editor (EditorEngine, Commands, Intents, History, Slice, Seams)"]
    end

    subgraph P35["Phases 03-05: FFI, Extensions & Packaging (Implemented)"]
        Ffi["bindings/ffi (C-ABI & WASM) + packages/react & packages/react-native"]
    end

    subgraph P6["Phase 06+: Native Mobile & Sync Adapters (Planned)"]
        Nat["Kotlin / Swift / Flutter Adapters (Implement LayoutQuery & CommitSink)"]
    end

    Doc --> Ed
    Ed --> Ffi
    Ed -. "ports & seams" .-> Nat
```

### Known Limitations & Active Boundaries

1. **No Built-In Table Block Schema Yet:** `BlockRegistry::with_builtins()` ships the 12 v1 block kinds (`paragraph`, `heading`, `bullet_list_item`, `numbered_list_item`, `todo_item`, `quote`, `callout`, `toggle`, `divider`, `image`, `file`, `code`). Rectangular table blocks (`TBL-*` / `Selection::Cell`) are deferred until a `core.table` schema is added to `builtin-blocks.json`.
2. **Mapping-Only Foreign Rebasing (No OT/CRDT):** `apply_remote` and `rebase_history_stack` map offsets across already-ordered remote transactions (`HIS-003`) and `revert_pending` rolls back rejected optimistic commits, whereas concurrent operational transformation / CRDT merging remains out of SDK scope (`SYS-ADR-002`).
3. **HTML & Markdown Clipboard Deferred:** Phase 02 implements the structured `ravz.slice.v1` JSON codec and plain-text flavor; HTML DOM sanitization and Markdown parsing belong to platform/interchange layers.
4. **Mobile Physical-Device IME Matrix Pending (`R-01`):** `CompositionState` commit-on-end and remote queueing are verified by deterministic scenario tests on Linux, while physical iOS `UITextView` and Android OEM keyboard verification remains tracked in [`docs/risk-register.md`](../../risk-register.md).
