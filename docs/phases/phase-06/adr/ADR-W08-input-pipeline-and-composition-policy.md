# W08 — Web Input Pipeline, Translation Policies (`P1` / `P2`), Composition & Clipboard Seams

**Purpose:** Define the synchronous event-to-intent translation policies (`P1` cancel-and-render vs `P2` observe-then-translate), per-engine event-order facts, IME composition lifecycle, keyboard shortcut delegation, clipboard codec registry, and foreign-mutation guard policy for `@ravz/web`.

- **Status:** Accepted with unproven assumptions (Policy & event-order tables verified in Chromium `159.0.8154.6` and Firefox `159.0`; real OS IMEs, WebKit/Safari runtime, and mobile predictive keyboards pending manual execution; guard & composition implementation details finalized in Sub-phases 6.5–6.6)
- **Date Verified:** `2026-12-06`
- **Inputs:** Sub-phase 6.1 browser spike (`spikes/web-editing-surface/results.json`), `ADR-W01`, Phase 2 `ADR-E05` (IME composition state machine) & `ADR-E10` (`DocumentSlice`), Phase 5 `ADR-X02` (chord keymaps), User alignment `A2` (`2026-12-06`)

---

## 1. Context

Browser `contenteditable` surfaces fire overlapping `keydown`, `beforeinput`, `composition*`, `input`, `clipboard`, `drag`, and `selectionchange` events whose order and cancelability vary by input class and browser engine. Browsers require `event.preventDefault()` to be called **synchronously** before the event listener returns (`WEB-008`), and active IME composition sessions break if JavaScript mutates text nodes or resets selection inside the composing region (`WEB-004`).

---

## 2. Decision

### 2.1 Synchronous Boundary Law (`WEB-008`)

Every default-action decision (`keydown.preventDefault()`, `beforeinput.preventDefault()`, `paste.preventDefault()`, `drop.preventDefault()`) executes **synchronously** inside the DOM event listener. Verified in Sub-phase 6.1 (`results.json`): `RavzCoreEditor` over `@ravz/wasm` executes `dispatchIntent` in `142–145 µs` mean and `resolve_keymap` in `15–23.5 µs` mean synchronously on the main thread. Zero `async`/`await` is permitted on any default-action decision path.

### 2.2 Two Input Policies (`P1` vs `P2`)

| Policy | Mechanism | Permitted Scope |
| --- | --- | --- |
| **`P1` Cancel-and-Render (Default)** | Call `event.preventDefault()` synchronously in `beforeinput` / `keydown` / `paste` / `drop`, translate the event + `getTargetRanges()` into a Phase 2 `IntentPayload` or `CommandPayload`, invoke `RavzCoreEditor` synchronously, and apply the returned engine patches + selection to the DOM. | **All non-composition inputs** where `event.cancelable === true` (`insertText`, `insertParagraph`, `insertLineBreak`, `deleteContent*`, `deleteWord*`, `deleteSoftLine*`, `deleteHardLine*`, `insertReplacementText`, `historyUndo`, `historyRedo`, `format*`, clipboard, drag/drop). |
| **`P2` Observe-then-Translate (Strictly Scoped)** | Allow the browser to mutate the composing text node transiently while recording the pre-composition block & UTF-16 anchor/range; suppress engine DOM patches and selection writes on the composing block (`WEB-004`); queue external updates; on `compositionend`, translate the final composed string into one engine `commit_composition` / `replace_range` intent and reconcile the DOM to the engine's committed render tree (`WEB-001`). | **Exclusively IME composition** (`compositionstart` .. `compositionend` / `insertCompositionText` where `beforeinput.cancelable === false`). Any future mobile virtual-keyboard addition requires measured device evidence and an explicit amendment to this table. |

Unknown or unsupported `beforeinput.inputType` values: if `cancelable === true`, cancel immediately and emit diagnostic `WEB-013`; if `cancelable === false` outside an active composition session, capture and repair via the foreign-mutation guard (`WEB-003`) while emitting `WEB-013`. Never import unvalidated DOM mutations into the document.

### 2.3 Verified Per-Engine Event Order (`2026-12-06`)

Measured in Chromium `159.0.8154.6` and Firefox `159.0` (`spikes/web-editing-surface/results.json`):

1. **Printable Key / Enter / Shift+Enter / Backspace / Delete under `P1`:**
   - Both Chromium `159` and Firefox `159`: `keydown(isComposing: false)` -> `beforeinput(cancelable: true, getTargetRanges().length === 1)` -> `preventDefault()` -> **(zero `input` event fired; DOM untouched by browser)** -> `keyup`.
2. **IME Composition (`simulated` via CDP `Input.imeSetComposition` + `Input.insertText` in Chromium `159`; `InputEvent` cancelability verified in Firefox `159`):**
   - Chromium `159`: `compositionstart("")` -> `compositionupdate("にほ")` -> `beforeinput("insertCompositionText", cancelable: false, targetRanges: 1)` -> `input("insertCompositionText")` -> `compositionupdate("日本")` -> `beforeinput("insertCompositionText", cancelable: false, targetRanges: 1)` -> `input("insertCompositionText")` -> `compositionend("日本")`.
   - Engine Cross-Browser Tolerance Rule: Because WebKit/Safari and older Gecko versions can fire a trailing `input` or `keyup(229)` around `compositionend`, `@ravz/web` commits on `compositionend` using `event.data` (falling back to observed block text delta against recorded composition bounds) and guards against duplicate trailing `insertCompositionText` in the same microtask turn.
3. **Word/Line Deletions (`deleteWordBackward/Forward`, `deleteSoftLine*`, `deleteHardLine*`):**
   - When `beforeinput.getTargetRanges()` returns a non-empty `StaticRange` inside a single editable text block (`inputEventGetTargetRanges: true` in both Chromium `159` and Firefox `159`), `@ravz/web` translates that exact visual UTF-16 range into `intents.replaceRange(blockId, start, end, "")` so visual BiDi and soft-wrap line boundaries match what the user sees on screen; when `getTargetRanges()` is empty or spans blocks, it delegates to `intents.deleteBackward('word' | 'line')` / `intents.deleteForward('word' | 'line')`.

### 2.4 Keyboard & History Delegation

- `keydown` ignores events where `event.isComposing === true` or `event.keyCode === 229`.
- Non-composing `keydown` normalizes `{ key, ctrl, meta, alt, shift }` + platform (`apple` vs `standard`) and calls `RavzCoreEditor` `resolve_keymap` synchronously (fixing upstream `@ravz/core` Finding `M8`). Matched commands execute via `dispatch` / `executeExtensionCommand` with synchronous `event.preventDefault()`.
- Browser-native undo/redo (`beforeinput` `historyUndo` / `historyRedo` from OS edit menus or shortcuts) is **always** `preventDefault()`ed and routed to `commands.undo()` / `commands.redo()`.

### 2.5 Clipboard Codec Registry, Drag/Drop & File Intake Seams

- `@ravz/web` provides an ordered `ClipboardCodec` registry with strict payload byte limits (`WEB-015` / `LIM-WEB-CLIPBOARD-BYTES`):
  1. **Native Ravz Slice Codec (`application/x-ravz-slice+json`):** Uses additive `RavzCoreEditor.exportSelection()` (`Finding M3` over `EditorEngine::extract_selection_slice`) on `copy`/`cut` and `intents.pasteSlice(sliceJson)` on `paste`/`drop`.
  2. **Plain Text Codec (`text/plain`):** Uses exported selection `plainText` on `copy`/`cut` and `intents.pastePlainText(text)` on `paste`/`drop`.
  3. **Custom Host/Interchange Codecs (`ClipboardCodec[]`):** Extensible seam for Phase 10 (`ravz-interchange` Rust HTML export & HTML-to-slice import).
- **Confirmed HTML-Import Gap Resolution (`Alignment A2`, `2026-12-06`):** No temporary JS HTML parser is shipped in Phase 6. Hostile-input-safe HTML-to-slice import is formally recommended for **Phase 10 (`ravz-interchange` in Rust)** so Web, iOS, Android, React Native, and Flutter share one deterministic parser and URL/schema validator.
- **File Intake Seam:** Pasted or dropped `File` items bypass document mutation and invoke `onFiles({ files, position, source: 'paste' | 'drop' })` so host applications control upload/storage and insert asset references via ordinary commands.

### 2.6 Foreign-Mutation Guard (`WEB-003`, `WEB-014`)

- A `MutationObserver` scoped to the surface (paused only during adapter-owned patch writes and isolated from `[data-ravz-island]` subtrees, `WEB-005`) detects unexpected third-party mutations (browser extensions, spell-check/grammar DOM injectors, translation wrappers), repairs affected blocks from the engine's `RenderTree` while preserving selection, emits content-free diagnostic `WEB-003`, and trips a bounded circuit breaker (`WEB-014`) on mutation storms.

---

## 3. Alternatives Considered

- **Global Observe-then-Translate (`P2` for all inputs):** Rejected; allowing the browser to mutate DOM structure on `Enter`, `Backspace`, or formatting causes layout flicker, corrupts native undo stacks, and introduces browser-specific HTML quirks that `P1` prevents completely.
- **Client-side JS HTML Paste Converter in `@ravz/web`:** Rejected per user alignment `A2` (`2026-12-06`); duplicating HTML sanitization in JS violates cross-platform parity and increases mXSS attack surface ahead of Phase 10's Rust `ravz-interchange` crate.

---

## 4. Consequences & When to Revisit

- **Positive:** Deterministic single-crossing typing path, zero browser markup pollution, preserved native IME composition, and extensible clipboard/file seams.
- **When to Revisit:**
  1. In Phase 10 when plugging `ravz-interchange` HTML export/import codecs into `ClipboardCodec`.
  2. Upon manual mobile browser testing (iOS Safari, Android Chrome/Gboard) if a specific soft-keyboard gesture emits non-cancelable `beforeinput` outside `compositionstart..compositionend`.
