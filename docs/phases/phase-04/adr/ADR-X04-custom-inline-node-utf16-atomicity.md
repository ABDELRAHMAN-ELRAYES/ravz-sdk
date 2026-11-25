# ADR-X04: Custom Inline Node `U+FFFC` (`1` UTF-16 Code Unit) Atomicity & Schema Validation

- **Status:** Accepted (Phase 04)
- **Context:** Inline widgets (such as mentions, dates, or status tags) must participate in cursor navigation, selection offsets, mark inheritance, and atomic grapheme/backspace deletion identically across Rust UTF-8 and JS/native UTF-16 views.
- **Decision:** Every `InlineSegment::InlineNode` maps to a single `\u{FFFC}` sentinel (`3` UTF-8 bytes, `1` UTF-16 code unit) with attributes validated through `BlockRegistry::validate_inline_node` via `InlineNodeValidator` implementations registered pre-init.
- **Consequences:** Selection offsets remain 1:1 aligned across Rust and React Native, and invalid inline attributes fail atomically before mutating document state or history.
- **When to Revisit:** Only if inline nodes ever embed editable sub-documents.
