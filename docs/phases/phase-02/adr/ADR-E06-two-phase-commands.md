# ADR-E06: Two-Phase `Command` (`can_execute` + `plan`)

- **Status:** Accepted
- **Phase:** Phase 02 (`crates/ravz-editor`)

## Context

Toolbars, slash menus, and keyboard handlers across React Native, Android, iOS, and Flutter need to know whether an action is enabled without duplicating Rust editing rules in UI code.

## Decision

Every `Command` implements `can_execute(&self, state: &EditorState) -> bool` and `plan(&self, state: &EditorState, id_gen: &mut dyn IdGenerator) -> Result<PlannedAction, EditorError>`, never mutating `Document` directly.

## Consequences

- **Positive:** Identical command availability and execution semantics across every platform and menu.
- **Negative:** Probing `can_execute` runs dry-run precondition validation.

## When to Revisit

When adding batch/macro scripting APIs.
