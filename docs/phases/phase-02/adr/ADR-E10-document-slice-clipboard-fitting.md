# ADR-E10: `DocumentSlice` Clipboard Model, Bounded `ravz.slice.v1` JSON Codec & Fitting Policy

- **Status:** Accepted
- **Date:** 2026-11-05 (updated 2026-11-26 with bounded JSON slice codec & hostile corpus)
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 02 — `crates/ravz-editor/src/clipboard/{slice.rs, codec.rs}`, `contracts/schemas/v1/editor/slice.schema.json`, `tests/security/hostile-inputs/editor-corpus.json`

## Context

Copying and pasting structured rich-text blocks across documents or applications introduces four failure modes: (1) reusing foreign `BlockId`s violates `ID-DUPLICATE-BLOCK`, (2) pasting untrusted clipboard JSON can carry BOM headers, deep nesting bombs, `javascript:` links, or CSS color injections, (3) pasting incompatible child types can break `BlockRegistry` containment rules, and (4) DOM-derived copy loses canonical marks and properties.

## Decision

1. **ID-Less `DocumentSlice` Built from Model:** `extract_selection_slice` builds `DocumentSlice` trees directly from canonical `Document` state with **zero `BlockId`s**; `plan_paste` always mints fresh IDs via `IdGenerator`, merges compatible single-block leaf text inline, and fits multi-block slices into the target parent inside one atomic transaction.
2. **Bounded `ravz.slice.v1` JSON Codec (`CLP-MALFORMED-SLICE`, `CLP-LIMIT-EXCEEDED`):** `encode_slice_json` / `decode_slice_json` (`application/x-ravz-slice+json`, `sliceVersion: 1`) uses Phase 1's iterative `parse_json_bounded` (zero recursion, BOM rejection), enforces `MAX_PASTE_BLOCKS = 5,000` and `MAX_SLICE_DEPTH = 16`, validates `validate_safe_url` (`TXT-UNSAFE-URL`), `validate_safe_color_token` (`TXT-INVALID-MARK`), and `BlockRegistry::validate_block`.
3. **Plain-Text Flavor Included; HTML/Markdown Deferred:** `slice_to_plain_text` and `slice_from_plain_text` handle external plain-text clipboards; HTML DOM sanitization and Markdown interchange remain deferred to platform/Phase 10 layers.

## Alternatives Considered

- **Pasting raw `Document` JSON envelopes with existing `BlockId`s:** Rejected because ID collisions and retired-ID violations would fail or require complex ID remapping passes.
- **Embedding an HTML parser inside `ravz-editor`:** Rejected because HTML sanitization is DOM/platform-specific and violates minimal pure-`std` core scope.

## Consequences

- **Positive:** Hostile clipboard payloads (`editor-corpus.json`) fail deterministically with zero panics and zero partial document mutation; pasted blocks never collide with active or deleted IDs.
- **Negative:** Platform adapters needing HTML/Markdown clipboard support must parse external HTML into `DocumentSlice` at the adapter/interchange boundary.
- **Trade-offs:** Reuses Phase 1's bounded iterative JSON parser for consistency with `ADR-D06` and zero external dependencies.

## When to Revisit

When Phase 10 adds Markdown/HTML interchange converters producing `DocumentSlice`.

## Related Decisions & Docs

- [ADR-D06: Iterative JSON Codec](../../phase-01/adr/ADR-D06-bounds-checked-iterative-json-codec.md)
- [ADR-D07: URL Allowlist](../../phase-01/adr/ADR-D07-url-allowlist-and-host-media-refs.md)
- [Phase 02 Operations & Testing](../operations-and-testing.md)
