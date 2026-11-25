# Phase 02 — Operations, Resource Limits & Testing

## 1. Resource Bounds & Ceilings

| Limit / Constant | Default Value | Enforced In | Error Code on Violation |
| --- | --- | --- | --- |
| `MAX_OPS_PER_TX` | `4,096` ops | `crates/ravz-doc/src/kernel/src/executor.rs` | `TX-LIMIT-EXCEEDED` |
| `MAX_NORMALIZE_PASSES` | `4` passes | `crates/ravz-editor/src/plugins/src/extension.rs`, `executor.rs` | `EXT-NORMALIZE-LOOP` |
| `MAX_HISTORY_DEPTH` | `200` entries | `crates/ravz-editor/src/history/src/stack.rs` | Oldest entry evicted |
| `DEFAULT_MAX_HISTORY_BYTES` | `16 MiB` | `crates/ravz-editor/src/history/src/stack.rs` | Oldest entries evicted |
| `DEFAULT_GROUP_WINDOW_MS` | `500 ms` | `crates/ravz-editor/src/history/src/stack.rs` | Starts new `HistoryEntry` |
| `MAX_PASTE_BLOCKS` | `5,000` blocks | `crates/ravz-editor/src/slice.rs` | `TX-LIMIT-EXCEEDED` |
| `MAX_SLICE_DEPTH` | `16` levels | `crates/ravz-editor/src/slice.rs` | `CMD-CANNOT-EXECUTE` |

## 2. Verification & Test Suite Inventory

| Suite | Scope Verified |
| --- | --- |
| **`ravz-doc` unit tests** | Multi-op atomic rollback across sibling rebalance, `MAX_OPS_PER_TX` rejection, `PositionMap` split/Arabic UTF-8 clamping. |
| **`ravz-editor` unit tests** | `MockClock` coalescing window & cursor-jump split, `max_depth` & byte-budget eviction, `HIS-NOTHING-TO-UNDO` / `HIS-NOTHING-TO-REDO`. |
| **`ravz-editor` unit tests** | `EXT-DUPLICATE-ID`, `EXT-NORMALIZE-LOOP` rollback, `DecorationSet::map_through` across insert/delete. |
| **`ravz-editor` unit tests** | All Section 6.4 policies (Enter/Backspace/Tab/Shift+Tab/Type conversion), two-step non-text leaf deletion, cross-block Bold skipping Divider/Code, `stored_marks`, ZWJ Emoji grapheme deletion, IME composition lifecycle + conflict guard, `ReadOnly`, `PasteSlice` URL check, custom `Extension` block/command/normalizer + undo/redo. |
| **`FullCloneTxOracle` + `EditorEngine` PRNG (`1,050` seeds)** | Random multi-op valid/invalid transactions compared against full-document cloning + full `validate()`, plus random `EditorEngine` + `MockClock` command sequences verified through full `undo()` back to initial state and `redo()` back to final state. |
| **`MarkerPositionOracle`** | Private-Use-Area sentinel verification of `PositionMap::map_position` (`Bias::Before` / `Bias::After`) on Arabic + ZWJ Emoji inserts and splits. |
| **Conformance Vectors (`make conformance`)** | `contracts/vectors/editor/transactions/` and `ime-composition/` plus `contracts/schemas/v1/editor/*` JSON Schema & `errors.json` validation. |

## 3. Release Transaction Latency Summary (`tests/perf/baselines/RESULTS.md`)

Measured on 12th Gen Intel Core i7-12700H (`rustc 1.99.0`, `--release`, `make bench`):

| Workload | Document Scale | Mean (`µs`) | p50 (`µs`) | p95 (`µs`) | Provisional Target (`< 10 ms`) |
| --- | --- | ---: | ---: | ---: | --- |
| `InsertText` (1,000 keystrokes) | 100 blocks | 15.10 | 9.89 | 42.31 | **PASS** |
| `InsertText` (1,000 keystrokes) | 1,000 blocks | 12.98 | 11.33 | 22.04 | **PASS** |
| `InsertText` (1,000 keystrokes) | 10,000 blocks | 10.08 | 9.21 | 15.26 | **PASS** |
| `InsertText` (1,000 keystrokes) | 50,000 blocks | 11.54 | 11.08 | 18.27 | **PASS** |
| `SplitBlockAtSelection` | 10,000 blocks | 12.19 | 8.43 | 25.55 | **PASS** |
| `MergeWithPreviousBlock` | 10,000 blocks | 9.42 | 6.72 | 22.59 | **PASS** |
| `MoveBlock` (Subtree) | 10,000 blocks | 530.92 | 509.59 | 631.76 | **PASS** |
| `Undo` / `Redo` | 10,000 blocks | ~514 | ~501 | ~626 | **PASS** |
