# Pre-Registered Browser Spike Protocol — Web Editing Surface, Event Order & Hosting Boundaries

- **Date Pre-Registered:** `2026-12-06` (prior to spike execution)
- **Time Box:** 2 hours automated execution + analysis
- **Decides:** `ADR-W01` (Editing Surface), `ADR-W08` (Input Translation Policy P1/P2 & Event-Order Tables), `ADR-W02` (Iframe / Popup / Shadow DOM Hosting Support)

---

## 1. Questions

1. **Surface (`H-W1`):** Which web editing surface preserves Rust engine authority while supporting native cross-block selection, IME composition, spell-check, clipboard, drag-and-drop, inline atoms, block islands, and screen-reader semantics across Chromium, Firefox, and WebKit?
2. **Input Policy (`H-W2`):** Which `InputEvent.inputType` classes are reliably cancelable via `beforeinput` (`P1` cancel-and-render) across engines, which are non-cancelable (`insertCompositionText`, requiring `P2` composition lock + commit-on-end), and what is the exact per-engine event order around composition end and `selectionchange`?
3. **Synchronous Boundary Cost (`WEB-008`):** Does `@ravz/core` (`ravz_wasm.wasm`) execute `dispatchIntent` and `resolveKeymap` synchronously well within a single browser input frame (`< 1 ms` target) inside real browsers?
4. **Hosting & CSP Boundaries (`H-W7`, `ADR-W10`):** How do `iframe` (`ownerDocument`), popup windows, Shadow DOM (`Selection.prototype.getComposedRanges` / `shadowRoot.getSelection`), and CSSOM functional style assignments under `style-src 'none'; require-trusted-types-for 'script'; script-src 'self' 'wasm-unsafe-eval'` behave in each browser engine?

---

## 2. Hypotheses Pre-Registered

- **H-W1:** Candidate 1A (single `contenteditable="true"` root with `beforeinput` `P1` interception, `<br>` filler in empty text blocks, and `contenteditable="false"` islands/atoms) passes cross-block selection, `beforeinput` interception, and accessibility semantics in all three engines; Candidate 1B (per-block `contenteditable`) fails native cross-block selection; Candidate 2 (`EditContext`) lacks cross-engine parity; Candidate 3 (hidden `<textarea>` proxy) loses native cross-block pointer selection, native spell-check underlines, and document structural semantics.
- **H-W2:** All standard non-composition `beforeinput` types (`insertText`, `insertParagraph`, `insertLineBreak`, `deleteContentBackward`, `deleteContentForward`, `deleteWord*`, `historyUndo`, `historyRedo`, `format*`, `insertFromPaste`, `insertFromDrop`, `insertReplacementText`) report `cancelable === true` across engines (`P1`), whereas `insertCompositionText` reports `cancelable === false` (`P2` transient browser ownership during composition, single engine commit on `compositionend`).
- **H-W7:** `ownerDocument` + `defaultView` routing works identically in main document and `iframe` contexts across all engines; Shadow DOM selection requires `Selection.prototype.getComposedRanges({ shadowRoots: [root] })` (verify availability and write-selection support across Chromium, Firefox, and WebKit before claiming v1 Shadow DOM support).

---

## 3. Method

1. Serve a local HTTP test page loading compiled `@ravz/wasm` + `@ravz/core` (`ravz_wasm.wasm`).
2. Drive real headless browser builds via Playwright across **Chromium**, **Firefox**, and **WebKit** (where executable on Linux `x86_64`).
3. Execute deterministic probes for:
   - API feature matrix (`EditContext`, `contentEditable = 'plaintext-only'`, `CSS.highlights`, `Selection.prototype.getComposedRanges`, `ShadowRoot.prototype.getSelection`, `InputEvent.prototype.getTargetRanges`).
   - Candidate 1A vs Candidate 1B cross-block selection (`Range` spanning two sibling blocks).
   - Per-engine event sequences for key press, `beforeinput` (`cancelable`, `getTargetRanges()`), `compositionstart` / `compositionupdate` / `compositionend`, `historyUndo`, `paste`, `insertReplacementText`, and `selectionchange`.
   - Real `@ravz/core` + WASM synchronous `dispatchIntent` + `resolveKeymap` latency over 200 iterations (`p50`, `p95`, `p99` in microseconds).
   - Caret / selection positioning adjacent to `contenteditable="false"` inline atoms and block islands, empty-block `<br>` filler height/focusability, RTL `dir="rtl"` / `dir="auto"` rendering, and queued remote patch during active composition.
   - `iframe` editing & selection vs open `ShadowRoot` selection read/write (`setBaseAndExtent` inside shadow tree + `getComposedRanges`).
   - Enforced HTTP response header `Content-Security-Policy: default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'none'; require-trusted-types-for 'script'` verifying zero `securitypolicyviolation` events when WASM instantiates and CSSOM `element.style.*` properties are assigned.
4. Archive machine-readable JSON results in `spikes/web-editing-surface/results.json` and remove temporary spike scripts after recording `ADR-W01` and `ADR-W08`.

---

## 4. Pass / Fail Criteria

- **Pass (`G6-A` Green):** At least one surface candidate works across all runnable desktop engines with synchronous `@ravz/core` call p95 `< 1.0 ms`, zero CSP / Trusted Types violations under CSSOM functional styling, verified event-order tables per engine, and empirical Shadow DOM / iframe verdicts.
- **Block (`G6-A` Stop & Escalate):** Synchronous WASM calls fail or exceed frame budgets in browsers, `beforeinput` cannot intercept required non-composition edits, or enforced CSP / Trusted Types blocks WASM or CSSOM functional styles.
