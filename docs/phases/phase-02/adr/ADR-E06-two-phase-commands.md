# ADR-E06: Two-Phase `Command` (`can_execute` + `plan`) & Incremental `CapabilitiesCache`

- **Status:** Accepted
- **Date:** 2026-11-05 (updated 2026-11-26 with `CapabilitiesCache`)
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 02 — `crates/ravz-editor/src/commands/{mod.rs, planner.rs, capabilities.rs}`

## Context

Toolbars, slash menus, context menus, and keyboard shortcuts across Web, React Native, Android, iOS, and Flutter must never duplicate editing precondition logic or guess active marks/block types from rendered UI trees. However, recomputing every command's availability from scratch on repeated UI reads without caching wastes CPU cycles on low-end mobile devices.

## Decision

1. **Two-Phase `Command` Contract:** Every `Command` implements `can_execute(&self, state: &EditorState) -> bool` (dry-run precondition check using `ProbeIdGen`, mutating nothing) and `plan(&self, state: &EditorState, id_gen: &mut dyn IdGenerator) -> Result<PlannedAction, EditorError>` (`CMD-CANNOT-EXECUTE`, `CMD-READ-ONLY`, `CMD-UNKNOWN-COMMAND`), guaranteeing agreement between `can_execute` and `dispatch_command`.
2. **Engine-Computed `Capabilities` & `CapabilitiesCache`:** `EditorEngine::capabilities()` computes `{ revision, is_read_only, is_composing, can_undo, can_redo, can_split, can_merge_backward, can_indent, can_outdent, active_block_type, heading_level, todo_checked, active_marks, partial_marks }` cached by `(revision, selection, stored_marks, mode, is_composing, can_undo, can_redo)` and verified by differential tests against `capabilities_uncached()`.

## Alternatives Considered

- **Imperative command closures mutating `Document` directly:** Rejected because closures cannot be dry-run for `can_execute`, cannot be serialized across FFI, and bypass centralized rollback/notification machinery.
- **UI-computed toolbar state:** Rejected because cross-block partial mark rules (`resolve_selection_marks`) and schema child constraints would drift across 5 platforms.

## Consequences

- **Positive:** 100% consistent command availability and toolbar state across all platforms, zero stale cache hits (proven by differential tests), and `O(1)` repeated reads at a resting cursor.
- **Negative:** Adding a new built-in command requires registering it in `Command`, `CommandRegistry`, `planner`, and JSON contracts.
- **Trade-offs:** Dry-run planning allocates nothing on cache hits and minimal stack state on selection changes.

## When to Revisit

When adding compound macro/batch command chaining (`Command::Chain`) across FFI in future phases.

## Related Decisions & Docs

- [ADR-E07: Key Behavior Editing Policies](ADR-E07-key-behavior-editing-policies.md)
- [Phase 02 Specification](../specification.md)
