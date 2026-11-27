# ADR-R03: Composition-Active Lock & Commit-on-End Minimal Diff Strategy

- **Status:** Accepted (Phase 03)
- **Context:** Passing controlled React `value` props into a native `TextInput` mid-IME composition (Chinese Pinyin, Japanese Romaji, Korean Hangul, Arabic predictive keyboards) tears down OS candidate underlines and corrupts partial syllables.
- **Decision:** On `StartComposition`, `EditorInputAdapter` sets an active lock (`getLockedValueOrNull(blockId) === null`) omitting the controlled `value` overwrite prop on `<TextInput>` while sending transient `UpdateComposition` states to Rust (zero document/history writes). On `CommitComposition`, Rust computes a minimal common prefix/suffix diff into a single undoable transaction and releases the lock (`INP-002`, `CMP-001`, `CMP-002`).
- **Consequences:** Guarantees uninterrupted OS candidate windows and clean 1-step Undo after multi-syllable input.
- **When to Revisit:** If OS-specific keyboard hardware regression testing discovers a platform bug needing pre-commit composition workarounds.
