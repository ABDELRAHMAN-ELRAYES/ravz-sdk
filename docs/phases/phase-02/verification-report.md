# Phase 02 — Headless Editor Engine Verification Report

Recorded on `2026-11-26` (Linux x86_64 host, `rustc 1.100.0`, pure-`std`, zero external dependencies).

## 1. Sub-Phase 2.0 Audit & Architecture Alignment

- **Existing Foundation Verified:** `crates/ravz-doc/src/kernel` (`RollbackJournal`, `TransactionExecutor`, `PositionMap`, `ChangeSet`) and `crates/ravz-editor` (35 built-in `Command`s, `InputIntent`, `CompositionState`, `HistoryStack`, `ExtensionRegistry`, `DecorationSet`, `DocumentSlice`) existed and passed all 1,050-seed PRNG oracle and conformance suites.
- **Backward-Compatible Boundary Preservation:** Kept top-level module layout (`state`, `selection`, `commands`, `dispatch`, `input`, `clipboard`, `history`, `plugins`) intact so `bindings/ffi`, `packages/react`, `packages/react-native`, and `tools/arch-check/verify-architecture.sh` continue passing with zero breaking changes.
- **Minimal `ravz-doc` Addition (Section 17):** Added `TransactionOrigin::Remote` (`"remote"`) in `crates/ravz-doc/src/kernel/changeset.rs` to distinguish foreign-origin transactions from local user/API commits without leaking editor concepts into `ravz-doc`.

## 2. Production-Grade Hardening Added & Verified

| Capability | Module / Artifact | Verification Evidence |
| --- | --- | --- |
| Immutable `Send + Sync` `EditorSnapshot` + `EditorStateDump` | `crates/ravz-editor/src/state/snapshot.rs` | Compile-time `Send + Sync` assert, cross-thread read isolation, and bit-identical `EditorStateDump` on failed/refused dispatches |
| Bounded `RecentChangeLog` & `changes_since(rev)` | `crates/ravz-editor/src/state/snapshot.rs` | Aggregated block/flag delta verification + `EDT-RESYNC-REQUIRED` on ring eviction and `replace_document` |
| Privacy-Safe `TelemetryPort`, `CommitSink`, & `LayoutQuery` + `FixedWidthFakeLayout` | `crates/ravz-editor/src/state/ports.rs` | Sentinel-string telemetry privacy proof, `CommitSink` forward-op replay parity, `CMD-LAYOUT-UNAVAILABLE` refusal, `GoalColumn` retention, and RTL visual arrow inversion |
| Grapheme Snapping (`SEL-002`), Contiguous Sibling Check (`SEL-003`), `SelectionSummary`, `AnchorTable`, & StepMap Verifier | `crates/ravz-editor/src/selection/anchors.rs` | Mid-ZWJ-emoji snapping, composing-block exemption, `SEL-NON-CONTIGUOUS-BLOCKS`, `MAX_ANCHORS` ceiling, bias-aware anchor tracking, and `MAP-INCONSISTENT-STEPMAP` |
| Cached & Incrementally Invalidated `Capabilities` | `crates/ravz-editor/src/commands/capabilities.rs` | Differential test asserting `capabilities() == capabilities_uncached()` and `can_execute == dispatch.is_ok()` across state/mode/mark/history transitions |
| Foreign-Origin History Rebasing (`HIS-003`) | `crates/ravz-editor/src/history/rebase.rs` | Interleaved `User` + `Remote` test proving `undo()` reverses only user edits while preserving remote edits intact |
| Remote Application, IME Remote Queueing, & `revert_pending` Seams | `crates/ravz-editor/src/dispatch/seams.rs` | Queued remote flush on `CommitComposition`, `CMP-QUEUE-OVERFLOW` auto-cancel & flush, prefix-atomic `apply_remote`, `acknowledge_pending`, `revert_pending`, and mode-change composition cancel |
| `InputRuleSet` (with immediate Undo), `Keymap`, & Reference `SearchPlugin` | `crates/ravz-editor/src/{input/rules.rs, plugins/keymap.rs, plugins/search.rs}` | Heading/bold live rules + single-step Undo back to literal text, `Apple` vs `Standard` `Mod` resolution + `PLG-DUPLICATE-KEYBINDING`, and `PositionMap`-shifted search decorations |
| Bounded `ravz.slice.v1` Clipboard JSON Codec + Hostile Corpus | `crates/ravz-editor/src/clipboard/codec.rs`, `tests/security/hostile-inputs/editor-corpus.json` | JSON & plain-text round-trips + 6 hostile clipboard cases (BOM, bad version, empty nodes, `javascript:` URL, CSS color injection, unknown `core.*`) rejected with exact codes and 0 panics |
| Deferred `ChangeSubscriber` FIFO Queue | `crates/ravz-editor/src/dispatch/subscribers.rs` | Verified non-reentrant FIFO follow-up command execution after notification round |

## 3. Not Executed / Deferred on Host

- **Coverage-guided fuzzing (`cargo-fuzz`):** Not executed (requires Rust nightly + external `libfuzzer-sys` crate prohibited in workspace `Cargo.lock`; verified instead via deterministic hostile corpora + 1,050-seed PRNG `FullCloneTxOracle` and `MarkerPositionOracle`).
- **32-bit native target execution:** 32-bit target stdlib not installed on host; `wasm32` sysroot rebuild blocked on host by Arch `rustc 1.100.0` vs `.cache/rust-wasm-sysroot` `1.99.0` (`E0514`), while GitHub Actions CI runs `wasm32-unknown-unknown` on `dtolnay/rust-toolchain@stable`.
- **Table commands (`Selection::Cell`):** Deferred until `core.table` is added to `contracts/schemas/v1/document/builtin-blocks.json`.
- **Physical mobile IME hardware matrix (`R-01`):** Recorded as `Accepted with unproven assumptions` in `ADR-E05` pending physical iOS/Android device runs.
