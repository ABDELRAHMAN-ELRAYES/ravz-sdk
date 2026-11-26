# ADR-E07: Centralized Key Behavior Editing Policies (Enter, Backspace, Tab & Type Conversion)

- **Status:** Accepted
- **Date:** 2026-11-05 (verified 2026-11-26)
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 02 — `crates/ravz-editor/src/commands/policies/`

## Context

In block editors, `Enter`, `Backspace`, `Delete`, and `Tab` carry context-sensitive structural UX expectations (splitting headings into paragraphs, continuing vs. exiting lists, unindenting before merging, protecting non-text media/divider blocks from accidental one-tap deletion, and deleting full UAX #29 grapheme clusters). Scattering these rules across platform key handlers guarantees subtle cross-platform divergences.

## Decision

Centralize all structural editing policies as pure deterministic functions in `crates/ravz-editor/src/commands/policies/` (labeled as configurable UX defaults):
1. **`Enter` (`SplitBlockAtSelection`):** Splits `Paragraph` into `Paragraph`; splits mid/end `Heading` into trailing `Paragraph`; continues non-empty list items (`checked: false` on new `todo_item`); outdents empty nested list items; converts empty top-level list items to `Paragraph` preserving `BlockId`.
2. **`Backspace` (`DeleteBackward`):** Inside text, deletes one complete UAX #29 extended grapheme cluster (or word/line per `DeleteUnit`); at offset `0`, outdents nested list items, converts structured blocks (`Heading`, `Quote`, `Callout`, top-level list) to `Paragraph`, merges compatible text siblings (`prev_id` survives), and performs two-step selection-then-deletion before `TextCapability::None` blocks (`Divider`, `Image`, `File`).
3. **`ChangeBlockType` Child Safety:** Enforces explicit `ChildConversionPolicy` (`RejectIfDisallowed` -> `SCH-CONVERSION-DISALLOWED`, `LiftToParent`, or `CascadeDelete`) so container children are never silently lost.

## Alternatives Considered

- **Per-platform keyboard event handlers in TypeScript/Swift/Kotlin:** Rejected because editing semantics would diverge across Web, React Native, and native mobile.
- **Hardcoding block type checks inside individual UI components:** Rejected because headless automation, intents, and conformance vectors must exercise the exact same rules.

## Consequences

- **Positive:** Identical Notion-grade structural editing behavior across every platform, verified by conformance vectors and 1,050 PRNG sequences.
- **Negative:** Changing default UX behavior updates both `policies/` and golden conformance vectors.
- **Trade-offs:** Centralizes policy complexity once in Rust rather than N times across platform adapters.

## When to Revisit

When exposing per-custom-block Enter/Backspace policy overrides in future extension manifest versions.

## Related Decisions & Docs

- [ADR-E06: Two-Phase Commands](ADR-E06-two-phase-commands.md)
- [Phase 02 Specification](../specification.md)
