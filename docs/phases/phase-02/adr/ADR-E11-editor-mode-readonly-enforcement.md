# ADR-E11: `EditorMode` (`Editable` / `ReadOnly`) Enforcement & Composition Cancellation

- **Status:** Accepted
- **Date:** 2026-11-05 (updated 2026-11-26)
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 02 — `crates/ravz-editor/src/state/mod.rs`, `crates/ravz-editor/src/dispatch/mod.rs`

## Context

Read-only document viewers (`<DocumentView/>`) and mid-session permission revocations cannot rely solely on UI props (`editable={false}`), because keyboard shortcuts, paste intents, undo/redo, or programmatic commands can still reach the engine. Conversely, read-only users must still be able to select and copy text, and server-ordered `apply_remote` updates must still converge the document.

## Decision

1. **Engine-Owned `EditorMode { Editable, ReadOnly }`:** When `EditorMode::ReadOnly` is active, `can_execute` returns `false`, `Capabilities.is_read_only` is `true`, and all mutating user calls (`dispatch_command`, `dispatch_intent`, `undo`, `redo`) fail atomically with `CMD-READ-ONLY` (`0` state change).
2. **Reads, Selection, Copy & Remote Permitted:** `set_selection`, `extract_selection_slice`, `snapshot`, `changes_since`, and `apply_remote` remain active in `ReadOnly` mode.
3. **Composition Cancellation on Mode Switch:** Transitioning `set_mode(EditorMode::ReadOnly)` while an IME composition is active automatically cancels the composition, emits `TelemetryEvent::CompositionCancelled`, advances `revision`, and records a mode-change entry in `RecentChangeLog`.

## Alternatives Considered

- **UI-only `editable={false}` prop enforcement:** Rejected because programmatic commands, shortcuts, and remote revocations bypass UI flags.
- **Blocking `apply_remote` in `ReadOnly` mode:** Rejected because read-only viewers and followers must continue receiving live server updates.

## Consequences

- **Positive:** Uniform, unbypassable read-only enforcement across all 5 platforms and clean mid-session permission revocation.
- **Negative:** Fine-grained `Comment`-only or per-block ACL modes are not yet separate variants (handled by future extension policies if needed).
- **Trade-offs:** Keeps `EditorMode` binary (`0 = Editable`, `1 = ReadOnly`) for stable C-ABI `ravz_editor_set_mode` wire parity.

## When to Revisit

When adding a dedicated `Comment` mode or per-block lock permissions in future host/extension layers.

## Related Decisions & Docs

- [ADR-E05: IME Composition State](ADR-E05-ime-input-intent-and-composition.md)
- [Phase 02 Specification](../specification.md)
