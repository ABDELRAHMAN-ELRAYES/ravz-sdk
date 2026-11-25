# ADR-E12: Granular `ChangeSet` & Topic-Filtered `ChangeSubscriber`

- **Status:** Accepted
- **Phase:** Phase 02 (`crates/ravz-doc/src/kernel/src/changeset.rs`, `crates/ravz-editor/src/engine.rs`)

## Context

Re-rendering or serializing an entire 10,000-block document on every keystroke breaks mobile 60/120 FPS budgets.

## Decision

Emit a compact `ChangeSet` on every committed transaction (`inserted_blocks`, `updated_blocks`, `deleted_blocks`, `moved_blocks`, `affected_parents`, and state flags) and dispatch synchronously only to `ChangeSubscriber`s whose `SubscriberTopics` match—never on failed/rolled-back dispatches.

## Consequences

- **Positive:** Part 3's JSI `EditorStore` updates only touched `BlockSnapshot` references (`0` unaffected block re-renders).
- **Negative:** Subscribers must inspect `affected_parents` to refresh ordered child lists when blocks are inserted, removed, or moved.

## When to Revisit

When designing binary FFI `ChangeSet` framing in Part 3.
