# Phase 03 — Normative Platform Contracts & Error Taxonomy

**Specs Directory:** [`contracts/protocol/`](../../../contracts/protocol/)  
**Versions Manifest:** `ffiAbiVersion: 1`, `publicApiVersion: 1` (`contracts/versions.json`)

---

## 1. C-ABI FFI Rules & Surface (`FFI-001` – `FFI-004`)

1. **`FFI-001` (Pointer & Panic Safety):** All `extern "C"` symbols in `bindings/ffi/src/lib.rs` validate null pointers, check alignment/lengths, document `// SAFETY:` preconditions, and run inside `std::panic::catch_unwind` (never unwind into C/C++).
2. **`FFI-002` (Explicit Buffer Ownership):** Every heap buffer returned across C-ABI (`RavzOwnedBuffer`) must be released exclusively via `ravz_buffer_free(buf)`. C++ wraps every output buffer in `ravz::UniqueRavzBuffer` RAII.
3. **`FFI-003` (Compact Delta Crossing):** Dispatch calls (`ravz_editor_dispatch_command`, `ravz_editor_dispatch_intent`, `ravz_editor_set_selection`, `ravz_editor_set_mode`, `ravz_editor_undo`, `ravz_editor_redo`) encode **only** `changeSet`, `upsertedBlocks` (`inserted ∪ updated ∪ moved`), changed `parentChildren`, `selection`, `toolbar`, and `composition`.
4. **`FFI-004` (Explicit Full Serialization):** Full document payloads cross C-ABI exclusively in `ravz_editor_load_serialized` and `ravz_editor_export_serialized`.

---

## 2. React Native Input, Rendering, Layout & Accessibility Contracts

| Rule ID | Normative Guarantee | Module |
| --- | --- | --- |
| `INP-001` | Platform input surface (`TextInput` / native input) routes structural keys (`Enter`, `Backspace@0`, `Tab`) and bounded minimal-diff `ReplaceRange` to Rust `InputIntent`s. | `src/adapter/InputController.ts`, `src/render/RichTextView.tsx` |
| `INP-002` | Active IME composition locks that block's native `value` prop (`getLockedValueOrNull === null`) until `CommitComposition` or `CancelComposition`. | `src/adapter/InputController.ts` |
| `INP-003` | Engine-emitted selection updates latch `isApplyingSelectionFromEngine` + `pendingAppliedSelection` so echoed OS `onSelectionChange` events do not trigger infinite loops. | `src/adapter/InputController.ts` |
| `RND-001` | Editing 1 block in a 1,000-block document preserves `===` snapshot identity and triggers **0** subscriber notifications/re-renders on the 999 untouched blocks. | `src/store/EditorStore.ts`, `src/public/EditorSurface.tsx` |
| `RND-002` | Built-in renderers cover all 12 canonical blocks (`Paragraph`, `Heading 1-3`, `Bulleted/Numbered/ToDo`, `Quote`, `Callout`, `Toggle`, `Divider`, `Image`, `File`, `Code`); unknown blocks render an inert, selectable, deletable card; per-block `BlockErrorBoundary` isolates faults. | `src/render/` |
| `LAY-001` | *(Tier 2 opt-in)* Focused, IME-composing, selection `anchor`/`focus`, and dragged blocks stay mounted regardless of viewport scroll window. | `src/layout-index/LayoutIndex.ts` |
| `LAY-002` | *(Tier 2 opt-in)* Height deltas above the top visible anchor block return exact `scrollOffsetDelta` compensation so reading position never jumps. | `src/layout-index/LayoutIndex.ts` |
| `A11Y-001` | Semantic roles (`header`, `checkbox`, `button` + `expanded`, `image` + `alt`), Dynamic Type scaling (`scaleThemeForDynamicType`), and polite live announcements on structural edits. | `src/adapter/AccessibilityProps.ts`, `src/theme/tokens.ts` |

---

## 3. Phase 03 Error Code Catalog

| Code | Layer | Meaning |
| --- | --- | --- |
| `FFI-NULL-POINTER` | C-ABI | Required C pointer was null (`RAVZ_INVALID_ARG`) |
| `FFI-INVALID-UTF8` | C-ABI | Input byte slice was invalid UTF-8 (`RAVZ_INVALID_ARG`) |
| `FFI-INVALID-WIRE` | C-ABI | Command/Intent/Selection JSON payload malformed (`RAVZ_INVALID_ARG`) |
| `FFI-PAYLOAD-TOO-LARGE` | C-ABI / Bridge | Wire payload exceeded `4 MiB` (`32 MiB` on load) (`RAVZ_INVALID_ARG`) |
| `FFI-INVALID-MODE` | C-ABI | Mode integer was not `0` or `1` (`RAVZ_INVALID_ARG`) |
| `FFI-PANIC-CAUGHT` | C-ABI | Internal panic caught safely by `catch_unwind` (`RAVZ_INTERNAL_PANIC`) |
| `FFI-ABI-MISMATCH` | TS Bridge | Native `ravz_abi_version()` mismatch |
| `JSI-HANDLE-DESTROYED` | C++ JSI / TS | Method invoked on an already destroyed `RavzEditor` handle |
| `JSI-NOT-INSTALLED` | TS Bridge | `__ravzNative` JSI HostObject not installed prior to `createEditor()` |
