# ADR-E05: `InputIntent` & `CompositionState` Commit-on-End Model

- **Status:** Accepted
- **Phase:** Phase 02 (`crates/ravz-editor`)

## Context

Mobile IMEs (CJK, Indic, autocorrect) emit rapid intermediate syllables that must neither pollute undo history nor trigger block re-renders that tear down the OS keyboard session.

## Decision

Model `StartComposition -> UpdateComposition -> CommitComposition | CancelComposition` explicitly in `EditorState.composition`. Only `CommitComposition` diffs via `minimal_common_diff` and executes one atomic transaction. Conflicting external mutations on the composing block default to `CMP-ACTIVE-CONFLICT` (`CompositionConflictPolicy::RejectWithConflict`).

## Consequences

- **Positive:** Clean single-step undo for composed words and zero broken mobile IME sessions.
- **Negative:** Platform adapters must render or preserve the OS marked-text span during active composition in Part 3.

## When to Revisit

If platform IMEs require Rust-managed transient decoration underlines during composition.
