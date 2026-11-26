# ADR-D05: Canonical UTF-8 `RichText` Runs + Explicit UTF-8 ↔ UTF-16 ↔ Grapheme Helpers

- **Status:** Accepted
- **Date:** 2026-11-26
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 01 — `crates/ravz-doc/src/richtext/`

## Context

Rust strings are indexed in UTF-8 bytes, whereas every target host UI platform (JavaScript/React, React Native, Swift/UIKit, Kotlin/Android, Dart/Flutter) indexes text inputs and selections in UTF-16 code units, and human cursor movement / backspace operates on extended grapheme clusters (UAX #29). Mixing coordinate units silently corrupts offsets on multi-byte scripts (Arabic with tashkeel, CJK) and astral-plane emoji (ZWJ families, Regional Indicator flags).

## Decision

1. **Canonical Run Representation (`TXT-001`):** `RichText` stores a normalized `Vec<InlineSegment>` (`Text { text, marks }`, `HardBreak` = 1 UTF-8 byte / 1 UTF-16 unit, `InlineNode` = 3 UTF-8 bytes `\u{FFFC}` / 1 UTF-16 unit). Normalization strips empty text runs, sorts/deduplicates `MarkSet`s (at most one mark per `MarkKind`), and merges adjacent `Text` runs with identical `MarkSet`s.
2. **Zero-Allocation UTF-8 ↔ UTF-16 Mapping (`TXT-002`, `TXT-003`):** `RichText::utf8_to_utf16` and `RichText::utf16_to_utf8` translate offsets without heap allocations, rejecting mid-scalar/mid-`InlineNode` UTF-8 offsets (`TXT-INVALID-UTF8-BOUNDARY`) and split UTF-16 surrogate pairs (`TXT-INVALID-UTF16-OFFSET`).
3. **Pure-`std` UAX #29 Grapheme Scanner (`TXT-004`):** Handles CRLF, Hangul Jamo, Emoji ZWJ sequences, Fitzpatrick modifiers, variation selectors, paired Regional Indicator flags, and Arabic combining marks (`TXT-GRAPHEME-BOUNDARY`).

## Alternatives Considered

- **Store text internally as UTF-16 (`Vec<u16>`):** Rejected because Rust's `std` string/UTF-8 ecosystem, JSON serialization, and memory footprint for ASCII/Latin text are optimal in UTF-8.
- **Depend on `unicode-segmentation` crate:** Rejected because `SYS-ADR-001` mandates zero external dependencies.
- **Rope or piece table per block:** Rejected as premature complexity; individual Notion-style blocks are typically `< 4 KiB` where flat run vectors are cache-friendly and sub-microsecond.

## Consequences

- **Positive:** Exact cross-platform cursor/selection parity across Arabic, CJK, and complex Emoji, zero external Unicode crates, and canonical deterministic serialization.
- **Negative:** Single-block text edits rebuild that block's inline run vector (`O(block_len)`), and UAX #29 tables must be maintained in-tree when Unicode versions advance.
- **Trade-offs:** Slight maintenance cost for pure-`std` grapheme rules in exchange for zero dependencies and airtight surrogate/boundary safety.

## When to Revisit

Only if single blocks routinely exceed multi-megabyte text buffers where `O(block_len)` run copying becomes a measured bottleneck.

## Related Decisions & Docs

- [SYS-ADR-001](../../../adr/SYS-ADR-001-pure-rust-std-zero-external-deps.md)
- [ADR-D07: URL Allowlist](ADR-D07-url-allowlist-and-host-media-refs.md)
- [Phase 01 Specification](../specification.md)
