# Phase 02 Architecture Decision Records (`ADR-E*`)

| ADR | Decision | Status | When to Revisit |
| --- | --- | --- | --- |
| [ADR-E01](ADR-E01-block-addressed-selection.md) | Block-addressed `TextPosition(BlockId, usize)` selection | Accepted | Never without redesigning partial mounting & FFI |
| [ADR-E02](ADR-E02-localized-rollback-journal.md) | Localized `RollbackJournal` over full-doc cloning | Accepted | Only if persistent immutable HAMT structures prove faster |
| [ADR-E03](ADR-E03-captured-prestate-invertible-ops.md) | Captured-prestate invertible `Operation`s | Accepted | When adding multi-user collaboration rebasing |
| [ADR-E04](ADR-E04-clock-injected-history-grouping.md) | `Clock`-injected history grouping & memory ceiling | Accepted | When tuning UX grouping thresholds |
| [ADR-E05](ADR-E05-ime-input-intent-and-composition.md) | `InputIntent` & `CompositionState` commit-on-end model | Accepted | If platform IMEs require live-preview decoration spans |
| [ADR-E06](ADR-E06-two-phase-commands.md) | Two-phase `Command` (`can_execute` + `plan`) | Accepted | When adding macro/batch scripting APIs |
| [ADR-E07](ADR-E07-key-behavior-editing-policies.md) | Key behavior policies (Enter/Backspace/Tab/Type conversion) | Accepted | When refining product editing UX |
| [ADR-E08](ADR-E08-bounded-extension-normalizers.md) | Bounded `Extension` normalizers (`MAX_NORMALIZE_PASSES = 4`) | Accepted | If complex extension chains need higher cap |
| [ADR-E09](ADR-E09-transient-mapped-decorations.md) | Non-persisted mapped `DecorationSet` | Accepted | When adding comment/diagnostic anchor ranges |
| [ADR-E10](ADR-E10-document-slice-clipboard-fitting.md) | `DocumentSlice` clipboard model & fitting policy | Accepted | When adding platform HTML/rich clipboard converters |
| [ADR-E11](ADR-E11-editor-mode-readonly-enforcement.md) | `EditorMode` (`Editable` / `ReadOnly`) enforcement in engine | Accepted | When adding block-level lock policies |
| [ADR-E12](ADR-E12-granular-changeset-and-topic-subscribers.md) | Granular `ChangeSet` & topic-filtered `ChangeSubscriber` | Accepted | When FFI batching requirements evolve in Part 3 |
