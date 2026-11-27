# ADR-R01: React Native `TextInput` / Native Active Block Surface Architecture

- **Status:** Accepted (Phase 03)
- **Context:** Unfocused blocks only need light rich-text span rendering (`<Text>`), while only the actively edited block needs full native IME, clipboard, selection handles, and software keyboard wiring.
- **Decision:** Unfocused and read-only blocks render as lightweight native `<Text>` run trees (`RichTextView`), while the actively focused block mounts a React Native `<TextInput>` routed through `EditorInputAdapter` (`ReplaceRange` UTF-16 diffs, key intercepts for `Enter`/`Backspace@0`/`Tab`, `INP-002` composition lock, and `writingDirection: 'auto'`/`'rtl'`).
- **Consequences:** Avoids mounting 1,000 heavyweight native `TextInput` instances in memory while preserving native OS keyboard behavior on focused text blocks.
- **When to Revisit:** If a custom native platform rich-text editor ViewManager replaces React Native `<TextInput>` in a future phase.
