# Phase 02 — Operations, Resource Limits & Testing

## 1. Refusal, Rollback & Synchronization Runbook

### 1.1 Refusal vs. Rollback Guarantees

- **Zero Partial State (`EditorStateDump`):** Every refused command (`CMD-READ-ONLY`, `CMD-CANNOT-EXECUTE`, `CMD-LAYOUT-UNAVAILABLE`, `CMP-ACTIVE-CONFLICT`) and every rolled-back transaction (`EXT-NORMALIZE-LOOP`, `TX-LIMIT-EXCEEDED`, `STR-*`, `SCH-*`) leaves `EditorStateDump` (canonical document bytes + SHA-256, selection, stored marks, tracked anchors, decorations, history stacks, composition, mode, and revision) **bit-for-bit identical** and emits **zero** `ChangeSubscriber` notifications.
- **Late Subscriber & Bridge Reconnection (`changes_since`):** Consumers tracking `revision` call `engine.changes_since(last_seen_rev)`. If `Err(EditorError::ResyncRequired { .. })` (`EDT-RESYNC-REQUIRED`) is returned—because more than `max_change_log` (`256`) commits elapsed or `replace_document` occurred—the consumer captures a fresh `engine.snapshot()` and resets its local revision watermark.
- **Optimistic Sync & `revert_pending`:** Sync layers record `engine.last_tx_id()` on local commits, call `acknowledge_pending(&[tx_id])` when confirmed by a server, or call `revert_pending(&[tx_id])` on server rejection to apply rebased inverse operations in reverse order.
- **Privacy Guarantee on `TelemetryPort`:** `TelemetryEvent` variants carry only numeric block IDs, byte offsets, counts, and static error codes—never document text (verified with sentinel-string tests).

### Diagram 1 — Error, Refusal & Recovery Classification

```mermaid
flowchart TD
    Action["Incoming Command, Intent, Selection, or Remote Batch"] --> Gate{"Failure / Edge Condition?"}

    Gate -->|"ReadOnly mode on User edit"| RO["Refuse: CMD-READ-ONLY (State unchanged)"]
    Gate -->|"Missing LayoutQuery on visual/line move"| NoLay["Refuse: CMD-LAYOUT-UNAVAILABLE (State unchanged)"]
    Gate -->|"Mid-grapheme adapter selection"| Snap["Snap to UAX #29 boundary + emit SelectionRepaired"]
    Gate -->|"Active IME composition conflict"| CmpPol{"Conflict Policy?"}
    CmpPol -->|"RejectWithConflict"| CmpErr["Refuse: CMP-ACTIVE-CONFLICT"]
    CmpPol -->|"AutoCancel or Mode->ReadOnly"| CmpCancel["Cancel composition + emit CompositionCancelled"]
    Gate -->|"Remote tx hits composing block"| RemQ{"Queue < 128?"}
    RemQ -->|"Yes"| Enq["Queue until Commit/CancelComposition"]
    RemQ -->|"No (Overflow)"| FlushQ["Emit RemoteQueueOverflow + cancel composition + flush FIFO"]
    Gate -->|"Normalizer > 4 passes or TX/Doc error"| Journal["Replay RollbackJournal -> EXT-NORMALIZE-LOOP / TX-* (0 notifications)"]
    Gate -->|"Hostile clipboard JSON / unsafe URL"| ClipErr["Reject: CLP-MALFORMED-SLICE / CLP-LIMIT-EXCEEDED / TXT-*"]
    Gate -->|"Stale changes_since(rev)"| Resync["Return EDT-RESYNC-REQUIRED -> caller takes fresh EditorSnapshot"]
```

---

## 2. Provisional Resource Limits & Ceilings (`EditorConfig`)

All numeric defaults are **PROVISIONAL** (configurable on `EditorConfig`, ratified against device telemetry in Phase 05 / release gates):

| Limit / Constant | Provisional Default | Enforced In | Behavior / Code on Violation |
| --- | --- | --- | --- |
| `MAX_OPS_PER_TX` | `4,096` ops | `crates/ravz-doc/src/ops/operation.rs` | `TX-LIMIT-EXCEEDED` (atomic rollback) |
| `MAX_NORMALIZE_PASSES` | `4` passes | `crates/ravz-editor/src/plugins/extension.rs` | `EXT-NORMALIZE-LOOP` (atomic rollback) |
| `MAX_HISTORY_DEPTH` | `200` groups | `crates/ravz-editor/src/history/stack.rs` | Oldest undo group evicted + `HistoryTrimmed` telemetry |
| `DEFAULT_MAX_HISTORY_BYTES` | `16 MiB` | `crates/ravz-editor/src/history/stack.rs` | Oldest undo/redo groups evicted |
| `DEFAULT_GROUP_WINDOW_MS` | `500 ms` | `crates/ravz-editor/src/history/stack.rs` | Starts a new `HistoryEntry` group |
| `MAX_PASTE_BLOCKS` | `5,000` blocks | `crates/ravz-editor/src/clipboard/` | `CLP-LIMIT-EXCEEDED` / `TX-LIMIT-EXCEEDED` |
| `MAX_SLICE_DEPTH` | `16` levels | `crates/ravz-editor/src/clipboard/` | `CLP-LIMIT-EXCEEDED` / `CMD-CANNOT-EXECUTE` |
| `MAX_ANCHORS` | `4,096` anchors | `crates/ravz-editor/src/selection/anchors.rs` | `EDT-LIMIT-EXCEEDED` |
| `DEFAULT_MAX_CHANGE_LOG` | `256` revisions | `crates/ravz-editor/src/state/snapshot.rs` | Oldest revision evicted -> `EDT-RESYNC-REQUIRED` |
| `DEFAULT_MAX_QUEUED_REMOTE_TXS` | `128` txs | `crates/ravz-editor/src/dispatch/seams.rs` | `RemoteQueueOverflow` telemetry + cancel composition + FIFO flush |
| `DEFAULT_MAX_PENDING_COMMITS` | `128` commits | `crates/ravz-editor/src/dispatch/seams.rs` | Oldest pending entry evicted |
| `DEFAULT_MAX_DEFERRED_COMMANDS` | `64` commands | `crates/ravz-editor/src/dispatch/subscribers.rs` | `SubscriberDeferredOverflow` telemetry; excess dropped |

---

## 3. Verification & Test Suite Inventory

| Gate / Suite | Command | What It Verifies |
| --- | --- | --- |
| **Zero-Dep & Architecture** | `./tools/arch-check/verify-zero-deps.sh && ./tools/arch-check/verify-architecture.sh` | 0 external crates, `ravz-editor` depends exclusively on `ravz-doc` + `std`, `#![forbid(unsafe_code)]`, zero OS/time/IO imports. |
| **Invariants Doc Parity** | `node tools/contracts-check/gen-invariants-doc.mjs --check` | Verifies [`docs/invariants.md`](../../invariants.md) matches [`contracts/errors/codes.json`](../../../contracts/errors/codes.json). |
| **Core Editing & Policies** | `cargo test -p ravz-editor --test editor_tests` | Enter/Backspace/Tab/Shift+Tab policies, two-step leaf deletion, cross-block marks, `stored_marks`, ZWJ Emoji grapheme delete, IME composition, `ReadOnly`, declarative manifests. |
| **History & Plugins** | `cargo test -p ravz-editor --test history_tests --test plugins_tests` | `Clock` 500 ms coalescing, depth/byte eviction, `EXT-DUPLICATE-ID`, `EXT-NORMALIZE-LOOP` rollback, `DecorationSet::map_through`. |
| **Phase 2 Hardening Suite** | `cargo test -p ravz-editor --test phase2_hardening_tests` | `Send + Sync` `EditorSnapshot`, `EditorStateDump` failure atomicity, `changes_since` + `EDT-RESYNC-REQUIRED`, grapheme snapping + contiguous blocks + telemetry privacy, `AnchorTable` + forged step-map rejection, differential `CapabilitiesCache`, `FixedWidthFakeLayout` + `GoalColumn` + RTL, `HIS-003` foreign-origin history rebasing, IME remote queueing + overflow + mode cancel, `InputRuleSet` + immediate Undo, `Keymap` + `SearchPlugin`, `ravz.slice.v1` codec + [`editor-corpus.json`](../../../tests/security/hostile-inputs/editor-corpus.json), `CommitSink` replay + `revert_pending` + deferred subscribers. |
| **1,050-Seed Oracles** | `cargo test -p ravz-conformance --test property_tests` | `FullCloneTxOracle` + 1,050 seeded `EditorEngine` sequences (full undo-all to exact start JSON and redo-all to exact final JSON) + `MarkerPositionOracle` on Arabic & ZWJ Emoji. |
| **Conformance Vectors** | `cargo test -p ravz-conformance --test conformance` | Language-neutral JSON vectors in `contracts/vectors/{editor-transactions,ime-composition}/`. |

---

## 4. Verified Release Benchmark Evidence (`make bench-core`)

Measured live on this Linux host (`rustc 1.100.0`, `--release`, `cargo test --release -p ravz-core-bench -- --nocapture`):

| Workload | Document Scale | Mean (`µs`) | p50 (`µs`) | p95 (`µs`) | p99 (`µs`) | Provisional Budget (`< 1,000 µs` typing / `< 10 ms` structural) | Status |
| --- | ---: | ---: | ---: | ---: | ---: | --- | --- |
| `InsertText` (1,000 keystrokes) | 100 blocks | 15.63 | 12.46 | 44.95 | 64.95 | `< 1,000 µs` (`O(1)` in doc size) | PASS |
| `InsertText` (1,000 keystrokes) | 1,000 blocks | 5.63 | 5.51 | 7.98 | 10.54 | `< 1,000 µs` (`O(1)` in doc size) | PASS |
| `InsertText` (1,000 keystrokes) | 10,000 blocks | 5.22 | 5.11 | 7.96 | 10.45 | `< 1,000 µs` (`O(1)` in doc size) | PASS |
| `InsertText` (1,000 keystrokes) | 50,000 blocks | 5.09 | 4.95 | 8.10 | 9.18 | `< 1,000 µs` (`O(1)` in doc size) | PASS |
| `SplitBlockAtSelection` | 10,000 blocks | 5.20 | 4.36 | 8.95 | 13.66 | `< 10,000 µs` | PASS |
| `MergeWithPreviousBlock` | 10,000 blocks | 5.04 | 3.95 | 9.69 | 13.64 | `< 10,000 µs` | PASS |
| `MoveBlock` (Subtree) | 10,000 blocks | 442.66 | 437.85 | 481.89 | 501.66 | `< 10,000 µs` | PASS |
| `Undo` | 10,000 blocks | 438.91 | 434.57 | 478.70 | 502.14 | `< 10,000 µs` | PASS |
| `Redo` | 10,000 blocks | 438.71 | 434.42 | 457.96 | 567.50 | `< 10,000 µs` | PASS |

Per-keystroke latency at **50,000 blocks** (`4.95 µs` median, `8.10 µs` p95) is completely flat relative to 1,000 blocks (`5.51 µs` median), confirming zero `O(document_size)` work on the typing path.
