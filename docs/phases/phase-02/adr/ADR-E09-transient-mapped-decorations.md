# ADR-E09: Non-Persisted Mapped `DecorationSet`

- **Status:** Accepted
- **Phase:** Phase 02 (`crates/ravz-editor/src/plugins/src/decorations.rs`)

## Context

Search highlights, spellcheck underlines, and drop indicators track document ranges during editing but must never pollute saved documents or undo history.

## Decision

Store decorations in `EditorState.decorations` (`DecorationSet`), automatically mapped through `PositionMap` on every committed transaction (`EXT-002`), and excluded from `Document` serialization and `HistoryStack`.

## Consequences

- **Positive:** Clean separation between canonical content and transient editor overlays.
- **Negative:** Host-persisted comments (if added later) must manage their own anchor storage outside `DecorationSet`.

## When to Revisit

When adding persisted annotation/comment anchor models.
