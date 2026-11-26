# Phase 02 — Headless Editor Engine

> **Status:** Implemented (`crates/ravz-doc/src/kernel`, `crates/ravz-editor/src/history`, `crates/ravz-editor/src/plugins`, `crates/ravz-editor`, `contracts/schemas/v1/editor/`, `contracts/vectors/{editor-transactions,ime-composition}/`, `tests/perf/harness/core/`)

## Context

**What this phase is:** Phase 02 is the **Headless Editor Engine** (`crates/ravz-editor` + `crates/ravz-doc/src/kernel`) built directly on top of Phase 01's Block Document Engine. It owns all interactive editing state that lives in memory during an editing session and is not persisted into the document JSON.

**What it does:** It translates platform-neutral user actions (`Command` and `InputIntent`) into localized, invertible atomic transactions—managing block-addressed selections, stored formatting marks, mobile IME composition sessions, time-grouped undo/redo history, clipboard slicing/pasting, read-only mode enforcement, extension normalizers, transient decorations, and granular `ChangeSet` notifications without any UI or FFI dependency.

## 1. Purpose

Phase 02 turns platform-neutral user intents (`Command` and `InputIntent`) into validated, localized (`O(ops_in_tx)`), invertible atomic transactions over Phase 01—managing block-addressed `Selection`, `stored_marks`, mobile IME `CompositionState`, `Clock`-grouped undo/redo `HistoryStack`, bounded `Extension` normalizers, transient mapped `DecorationSet`s, and granular `ChangeSet` deltas completely independent of any UI or FFI framework.

## 2. Three State Tiers & Crate Architecture

```mermaid
flowchart TD
    subgraph Tier2["Phase 02: Headless Editor State (In-Memory, Not Serialized)"]
        EE["crates/ravz-editor (Implemented)<br/>EditorState, EditorMode, Selection, Commands, Policies,<br/>InputIntent, CompositionState, DocumentSlice, Subscribers"]
        HIS["crates/ravz-editor/src/history (Implemented)<br/>Clock Port, HistoryEntry, HistoryStack (depth & byte capped)"]
        EXT["crates/ravz-editor/src/plugins (Implemented)<br/>Extension Trait, MAX_NORMALIZE_PASSES=4, Transient DecorationSet"]
        TX["crates/ravz-doc/src/kernel (Implemented)<br/>RollbackJournal, Operation, PositionMap, ChangeSet, Executor"]
    end

    subgraph Tier1["Phase 01: Canonical Document State (Serialized on Export)"]
        DM["crates/ravz-doc (Implemented)<br/>Normalized HashMap Store, Base-62 PositionKey, BlockRegistry, Codec"]
        RT["crates/ravz-doc/src/richtext (Implemented)<br/>Normalized Runs, MarkSet, UTF-8 <-> UTF-16, UAX #29 Graphemes"]
    end

    EE --> HIS
    EE --> EXT
    EE --> TX
    HIS --> TX
    EXT --> TX
    TX --> DM
    DM --> RT
```

## 3. Atomic Journaled Transaction Pipeline

```mermaid
sequenceDiagram
    participant Adapter as Platform / Caller
    participant Engine as EditorEngine
    participant Exec as TransactionExecutor
    participant Journal as RollbackJournal
    participant Doc as Document (Phase 01)
    participant Ext as ExtensionRegistry

    Adapter->>Engine: dispatch_command / dispatch_intent
    Engine->>Engine: Check EditorMode::ReadOnly & CompositionConflictPolicy
    Engine->>Engine: Command::plan() -> TransactionPlan
    Engine->>Exec: execute_with_normalizer(plan, MAX_NORMALIZE_PASSES=4)
    Exec->>Journal: Snapshot ONLY touched blocks & touched parent lists
    Exec->>Doc: Apply primary ops + collect ExecutedOp & PositionStep
    Exec->>Doc: validate_targeted(touched_blocks, touched_parents)
    Exec->>Ext: Run bounded normalizers (<= 4 passes)
    alt Any Precondition, Invariant, or Pass-5 Loop Fails
        Exec->>Journal: Replay rollback in O(ops_in_tx)
        Exec-->>Engine: Err(TransactionError)
        Engine-->>Adapter: Err(EditorError) — EditorState unchanged, 0 notifications
    else Commit Succeeds
        Exec-->>Engine: TransactionOutcome (ExecutedOps, PositionMap, ChangeSet)
        Engine->>Engine: Map Selection & DecorationSet, record HistoryStack via Clock
        Engine-->>Adapter: Notify matching ChangeSubscribers & return Ok(ChangeSet)
    end
```

## 4. Mobile IME Composition Lifecycle (`CMP-001`..`CMP-003`)

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Composing: StartComposition(block_id, utf16_offset)
    Composing --> Composing: UpdateComposition(text, selection_utf16)<br/>(0 Document edits, 0 History entries)
    Composing --> Idle: CommitComposition(final_text)<br/>(Common prefix/suffix diff -> 1 atomic tx + 1 undo step)
    Composing --> Idle: CancelComposition<br/>(Discards transient buffer cleanly)
    Composing --> Composing: External mutation on composing block<br/>(CMP-ACTIVE-CONFLICT or AutoCancel per EditorConfig)
```

## 5. Phase 02 Document Index

- [Normative Specification](specification.md)
- [Operations, Resource Limits & Testing](operations-and-testing.md)
- [Phase 02 ADRs (`ADR-E01`..`E12`)](adr/README.md)
