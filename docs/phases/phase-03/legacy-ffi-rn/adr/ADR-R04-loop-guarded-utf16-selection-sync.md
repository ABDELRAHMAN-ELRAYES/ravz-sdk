# ADR-R04: Loop-Guarded UTF-16 Selection Sync & Cross-Block Selection Model

- **Status:** Accepted (Phase 03)
- **Context:** Rust operates natively in canonical UTF-8 byte offsets, whereas JS strings and iOS/Android `<TextInput>` operate in UTF-16 code units. Meanwhile, applying a programmatic selection prop can re-fire `onSelectionChange` and cause an infinite ping-pong loop.
- **Decision:** `bindings/ffi` precomputes UTF-16 run spans (`startUtf16`, `endUtf16`) and UTF-16 selection coordinates (`offsetUtf16`); `computeMinimalUtf16Diff` explicitly avoids splitting UTF-16 surrogate pairs (`0xD800–0xDFFF`); and `EditorInputAdapter` suppresses matching engine-applied selection echoes via `applySelectionFromEngine` + `pendingAppliedSelection` (`INP-003`).
- **Consequences:** Astral/ZWJ Emoji and Arabic/RTL offsets stay exact without ping-pong selection echoes or JS surrogate bugs.
- **When to Revisit:** If a native multi-block selection container supersedes block-level `<TextInput>` focus transitions.
