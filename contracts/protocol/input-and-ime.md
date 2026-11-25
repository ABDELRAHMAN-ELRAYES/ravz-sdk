# Platform Contract: Input, IME Composition, RTL, Emoji & Accessibility

**Applies To:** `packages/react-native/src/adapter/` (`ADR-R01`, `ADR-R03`, `ADR-R04`)

---

## 1. Native Input & IME Rules (`INP-001` – `INP-003`)

- **`INP-001` (TextInput / Native Surface):** Focused text blocks host a platform text surface (`TextInput` or native view) driving canonical updates via bounded minimal-diff `ReplaceRange` (UTF-16 offsets) and structured `InputIntent`s. Structural actions (`Enter`, `Backspace` at UTF-16 offset `0`, `Tab`, `Shift+Tab`, `Cmd/Ctrl+Z`) bypass naive string mutation and dispatch `Command` / `InputIntent` directly to Rust.
- **`INP-002` (Active IME Composition Lock):**
  1. Native composition start dispatches `StartComposition { blockId, offsetUtf16 }`.
  2. While composing, the adapter **locks** that block's native view (`isComposingBlock(blockId) === true`) so React/store updates do NOT overwrite the OS marked-text string or candidate window.
  3. Intermediate syllable updates dispatch `UpdateComposition { text, selectionUtf16 }`, modifying **zero** document bytes and **zero** undo entries (`CMP-001`).
  4. Native composition end dispatches `CommitComposition { finalText }`, unlocking the view and committing **one** minimal-diff atomic undoable transaction (`CMP-002`), or `CancelComposition` on abort.
- **`INP-003` (Loop-Guarded UTF-16 Selection Sync):**
  - Programmatic selection updates emitted by Rust (`SelectionSnapshot.offsetUtf16`) are applied inside an `isApplyingSelectionFromEngine` guard matching `(blockId, startUtf16, endUtf16)` so OS `onSelectionChange` echoes are swallowed and cannot re-dispatch back to Rust infinitely.
  - Genuine user selection taps outside the pending applied coordinate clear the guard and dispatch `setSelection` in UTF-16 code units.

## 2. Unicode, RTL & Emoji Boundaries

- Every JS text offset crossing JSI/FFI uses **UTF-16 code units**, precomputed alongside canonical UTF-8 byte lengths (`utf16Len`, `runs[].startUtf16`, `runs[].endUtf16`) by Rust's `bindings/ffi` wire encoder.
- Astral Emoji and ZWJ sequences (e.g. `👋`, `👨‍👩‍👧‍👦`, `🇺🇸`) rely exclusively on Rust's UAX #29 grapheme scanner (`DeleteBackward { unit: "grapheme" }`) so one Backspace removes the entire grapheme cluster atomically without leaving broken surrogates (`TXT-INVALID-UTF16-OFFSET`).
- Bidirectional / RTL text (`Arabic`, `Hebrew`) uses automatic first-strong directional detection (`computeWritingDirection` -> `'rtl' | 'ltr' | 'auto'`) matching native `writingDirection: 'auto'` on `TextInput`.

## 3. Accessibility & VoiceOver / TalkBack (`A11Y-001`)

| Block Type | Native Role | Required State / Label |
| --- | --- | --- |
| `core.heading` | `header` | Include level (`"Heading 1"`–`"Heading 3"`) in label / trait |
| `core.todo_item` | `checkbox` | `accessibilityState: { checked }`, toggle action hint |
| `core.toggle` | `button` / container | `accessibilityState: { expanded: !collapsed_default }` |
| `core.image` | `image` | `accessibilityLabel` sourced from `alt` property |
| `core.file` | `button` | File `title`, `mime`, and human-readable byte size |
| `core.divider` | `none` / `summary` | Announced as `"Section divider"`, selectable/deletable |
| Structural Edits | Live Region | Polite `AccessibilityInfo.announceForAccessibility` on block move/delete/undo |
