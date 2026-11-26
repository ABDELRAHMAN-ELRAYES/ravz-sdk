# Phase 02 Architecture Decision Records (`ADR-E*`)

| ADR | Decision | Status | When to Revisit |
| --- | --- | --- | --- |
| [ADR-E01](ADR-E01-block-addressed-selection.md) | Block-Addressed `TextPosition`, Grapheme Snapping & Tracked `AnchorTable` | Accepted | When adding `core.table` `Selection::Cell` support |
| [ADR-E02](ADR-E02-localized-rollback-journal.md) | Localized `RollbackJournal` Over Full-Document Cloning | Accepted | Only if pure-`std` persistent HAMT proves faster |
| [ADR-E03](ADR-E03-captured-prestate-invertible-ops.md) | Captured-Prestate Invertible `Operation`s, `PositionMap` & Step-Map Verification | Accepted | When adding OT/CRDT causal tombstones |
| [ADR-E04](ADR-E04-clock-injected-history-grouping.md) | `Clock`-Injected History Grouping, Memory Ceilings & Foreign-Origin Rebasing | Accepted | When tuning UX grouping thresholds or Phase 10 sync |
| [ADR-E05](ADR-E05-ime-input-intent-and-composition.md) | `InputIntent`, Commit-on-End `CompositionState` & Remote Queueing | Accepted with unproven assumptions (`R-01`) | Immediately if physical iOS/Android IME hardware runs require deviation |
| [ADR-E06](ADR-E06-two-phase-commands.md) | Two-Phase `Command` (`can_execute` + `plan`) & Incremental `CapabilitiesCache` | Accepted | When adding compound FFI macro command chains |
| [ADR-E07](ADR-E07-key-behavior-editing-policies.md) | Centralized Key Behavior Editing Policies (Enter/Backspace/Tab/Type Conversion) | Accepted | When exposing per-custom-block policy overrides |
| [ADR-E08](ADR-E08-bounded-extension-normalizers.md) | Bounded `Extension` Normalizers (`MAX_NORMALIZE_PASSES = 4`) | Accepted | If Phase 4/5 extension chains require higher pass ceiling |
| [ADR-E09](ADR-E09-transient-mapped-decorations.md) | Transient Mapped `DecorationSet`, `InputRuleSet`, Data-Only `Keymap` & `SearchPlugin` | Accepted | When formalizing Phase 5 public plugin lifecycle |
| [ADR-E10](ADR-E10-document-slice-clipboard-fitting.md) | `DocumentSlice` Clipboard Model, Bounded `ravz.slice.v1` Codec & Fitting Policy | Accepted | When Phase 10 adds HTML/Markdown clipboard interchange |
| [ADR-E11](ADR-E11-editor-mode-readonly-enforcement.md) | `EditorMode` (`Editable` / `ReadOnly`) Enforcement & Composition Cancellation | Accepted | When adding `Comment` mode or per-block lock permissions |
| [ADR-E12](ADR-E12-granular-changeset-and-topic-subscribers.md) | Granular `ChangeSet`, Topic-Filtered `ChangeSubscriber` & `DeferredCommandQueue` | Accepted | When binary FFI framing or per-block change stamps are profiled |
| [ADR-E13](ADR-E13-layout-query-port-snapshots-and-seams.md) | `LayoutQuery` Port, `EditorSnapshot`, Privacy-Safe `TelemetryPort`, `CommitSink` & Sync Seams | Accepted | When Phase 3/6 implement `LayoutQuery` and Phase 10 wires sync |
