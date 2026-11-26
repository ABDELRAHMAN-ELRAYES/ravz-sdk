# ADR-E09: Transient Mapped `DecorationSet`, `InputRuleSet`, Data-Only `Keymap`, & Reference `SearchPlugin`

- **Status:** Accepted
- **Date:** 2026-11-05 (updated 2026-11-26)
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 02 — `crates/ravz-editor/src/plugins/{decorations.rs, keymap.rs, search.rs}`, `crates/ravz-editor/src/input/rules.rs`

## Context

Editors need presentation-only overlays (search highlights, active match markers, spellcheck underlines, drop targets), Markdown-style live typing autoformat rules (`# `, `- `, `**bold**`), and cross-platform shortcut resolution (`Cmd` on macOS/iOS vs `Ctrl` on Windows/Linux/Android). None of these transient mechanisms may leak into canonical `Document` JSON or pollute `HistoryStack` with presentation noise.

## Decision

1. **Pure-Data Mapped `DecorationSet` (`EXT-002`):** Decorations (`InlineRange` with `start_bias`/`end_bias` or `Block`) carry semantic `kind`, `priority`, and `PropertyMap` attributes (never CSS), map automatically through `PositionMap` on every commit, and are excluded from `Document` serialization and `HistoryStack`.
2. **Live `InputRuleSet` with Separate Undo Group:** When `EditorConfig::enable_input_rules` is enabled, `InputRuleSet::match_after_text_insert` converts block prefixes (`# `..`### `, `- `, `* `, `1. `, `[] `, `[x] `, `> `, ```` ``` ````) and inline delimiters (`**bold**`, `*italic*`, `` `code` ``, `~~strike~~`) in a separate history group (skipped in `core.code` and active IME composition) so immediate `Undo` restores the literal trigger text.
3. **Platform-Neutral `Keymap` (`PLG-DUPLICATE-KEYBINDING`):** Resolves `Mod` via injected `KeyPlatform::{Apple, Standard}` and rejects duplicate chord registrations deterministically.
4. **Reference `SearchPlugin`:** Generates `"search.match"` and `"search.active"` decorations across text-bearing blocks and shifts them through `PositionMap` without mutating `Document` or `HistoryStack`.

## Alternatives Considered

- **Storing search highlights as rich-text marks (`Mark::Highlight`) in `Document`:** Rejected because closing search or saving the document would persist transient highlights and corrupt undo history.
- **Hardcoding platform modifier checks (`navigator.platform`) in Rust:** Rejected because `ravz-editor` has zero OS/platform detection; `KeyPlatform` must be injected explicitly.

## Consequences

- **Positive:** Clean separation between canonical content and transient overlays; duplicate shortcut conflicts caught at setup time; end-to-end proof of decoration mapping via `SearchPlugin`.
- **Negative:** Persisted host features (e.g., cloud comments) must store their own metadata outside `DecorationSet` and map positions via `AnchorTable`.
- **Trade-offs:** Keeps `EditorConfig::enable_input_rules` opt-in (`false` by default) to preserve exact backward compatibility with existing raw-text conformance vectors.

## When to Revisit

When formalizing the public Phase 5 plugin/extension lifecycle API and user-configurable input-rule tables.

## Related Decisions & Docs

- [ADR-E08: Bounded Extension Normalizers](ADR-E08-bounded-extension-normalizers.md)
- [Phase 02 Specification](../specification.md)
