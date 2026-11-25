# ADR-D05: Canonical UTF-8 `RichText` Runs + Explicit UTF-8 ↔ UTF-16 ↔ Grapheme Helpers

- **Status:** Accepted
- **Phase:** Phase 01 (`crates/ravz-doc/src/richtext`)

## Context

Rust indexes strings in UTF-8 bytes, whereas JavaScript/React Native, Swift/UIKit, Kotlin/Android, and Dart index strings in UTF-16 code units, and user cursor/deletion operations move by extended grapheme clusters.

## Decision

Store canonically normalized `Vec<InlineSegment>` (`Text`, `HardBreak` = 1 UTF-8 / 1 UTF-16, `InlineNode` = 3 UTF-8 `\u{FFFC}` / 1 UTF-16) with sorted `MarkSet`s, zero-allocation UTF-8 ↔ UTF-16 converters rejecting split surrogate pairs (`TXT-INVALID-UTF16-OFFSET`), and a pure-`std` UAX #29 extended grapheme cluster scanner (`TXT-GRAPHEME-BOUNDARY`).

## Consequences

- **Positive:** Exact cross-platform cursor/selection parity across Arabic tashkeel, BiDi text, Regional Indicator flags, and Emoji ZWJ sequences.
- **Negative:** Single-block text edits copy the block's inline segments (`O(block_len)`), which is sub-microsecond for normal paragraphs/code blocks.

## When to Revisit

Only if single blocks routinely hold multi-megabyte text buffers requiring a rope or piece table.
