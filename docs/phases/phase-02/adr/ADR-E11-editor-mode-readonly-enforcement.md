# ADR-E11: `EditorMode` (`Editable` / `ReadOnly`) Enforcement in Engine

- **Status:** Accepted
- **Phase:** Phase 02 (`crates/ravz-editor/src/state.rs`, `engine.rs`)

## Context

Read-only document viewers (`<DocumentView/>`) and locked states must prevent accidental edits uniformly rather than relying only on UI `editable={false}` props.

## Decision

Add `EditorMode { Editable, ReadOnly }` directly to `EditorState`. When `ReadOnly`, `can_execute` returns `false` and mutating `dispatch_command` / `dispatch_intent` / `undo` / `redo` calls reject with `CMD-READ-ONLY`, while selection and read APIs remain active.

## Consequences

- **Positive:** Uniform read-only protection at the shared Rust core boundary.
- **Negative:** None.

## When to Revisit

When adding per-block lock permissions in future extensions.
