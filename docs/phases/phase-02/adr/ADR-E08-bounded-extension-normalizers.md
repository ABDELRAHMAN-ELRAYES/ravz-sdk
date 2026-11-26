# ADR-E08: Bounded `Extension` Normalizers (`MAX_NORMALIZE_PASSES = 4`)

- **Status:** Accepted
- **Date:** 2026-11-05 (verified 2026-11-26)
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 02 — `crates/ravz-editor/src/plugins/extension.rs`, `crates/ravz-doc/src/kernel/executor/`

## Context

Extensions need a hook to enforce domain-specific document invariants after primary transaction operations apply (for example, auto-fixing custom block properties or maintaining structural constraints). However, two poorly written normalizers that mutually trigger each other can cause an infinite loop, freezing the editor thread and exhausting memory.

## Decision

1. **Bounded Normalization Loop:** Run `Extension::normalize_transaction(doc, touched_blocks)` inside the active `TransactionExecutor::execute_with_normalizer` `RollbackJournal` scope, strictly capped at `MAX_NORMALIZE_PASSES = 4` (PROVISIONAL).
2. **Atomic Non-Convergence Rollback (`EXT-NORMALIZE-LOOP`):** If pass 5 still emits normalization operations, abort execution, replay `RollbackJournal` to restore pre-transaction `Document` state bit-for-bit, emit zero subscriber notifications, and return `ExtensionError::NormalizeLoop` (`EXT-NORMALIZE-LOOP`).
3. **Deterministic Hook Ordering & Registration (`EXT-DUPLICATE-ID`, `EXT-REG-SEALED`):** Extensions run in deterministic registration order, reject duplicate IDs, and seal immediately after `EditorEngine` initialization.

## Alternatives Considered

- **Unbounded normalization until fixpoint:** Rejected because non-terminating extension pairs hang the UI thread indefinitely.
- **Accepting partial normalization after N passes:** Rejected because committing a half-normalized document violates atomic transaction invariants and corrupts extension assumptions.

## Consequences

- **Positive:** Extension invariants converge atomically within 1–4 passes or roll back completely with zero corrupted state (`plugins_tests.rs`).
- **Negative:** Multi-step normalizer chains must be designed to stabilize within 4 passes.
- **Trade-offs:** Small hard pass ceiling guarantees bounded latency and termination on every commit.

## When to Revisit

Only if real-world Phase 4/5 extension compositions demonstrate a legitimate need to raise `MAX_NORMALIZE_PASSES` via `EditorConfig`.

## Related Decisions & Docs

- [ADR-E02: Localized Rollback Journal](ADR-E02-localized-rollback-journal.md)
- [ADR-E09: Transient Decorations, Input Rules, Keymaps & Search](ADR-E09-transient-mapped-decorations.md)
- [Phase 02 Specification](../specification.md)
