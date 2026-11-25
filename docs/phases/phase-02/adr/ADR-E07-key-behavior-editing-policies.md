# ADR-E07: Key Behavior Editing Policies (Enter / Backspace / Tab / Type Conversion)

- **Status:** Accepted
- **Phase:** Phase 02 (`crates/ravz-editor/src/policies.rs`)

## Context

Inconsistent handling of Enter on headings/empty list items, Backspace at offset 0 or on ZWJ Emoji, and Tab indentation leads to jarring platform differences.

## Decision

Encode deterministic Notion-aligned structural policies centrally in `policies.rs`:
- Heading split creates `Paragraph`; empty nested list item Enter outdents; empty top-level list item Enter converts to `Paragraph`.
- Backspace inside text deletes 1 complete UAX #29 extended grapheme cluster; Backspace at offset 0 unindents/converts structured blocks to `Paragraph` before merging; Backspace before non-text leaf blocks (`Divider`/`Image`/`File`) selects first and deletes on the second press.
- `ChangeBlockType` requires explicit `ChildConversionPolicy`.

## Consequences

- **Positive:** Identical mobile/desktop structural feel verified by conformance vectors.
- **Negative:** Future UX tweaks require updating centralized Rust policies and conformance vectors together.

## When to Revisit

When refining product editing UX in Parts 3–4.
