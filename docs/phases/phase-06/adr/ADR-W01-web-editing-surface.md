# W01 — Web Editing Surface Architecture

**Purpose:** Decide the browser DOM editing surface, root topology, non-editable atom/island hosting model, and platform-assistance attribute defaults for `@ravz/web`.

- **Status:** Accepted with unproven assumptions (WebKit/Safari consumer builds, physical mobile soft keyboards, real OS IMEs, and real screen readers not executed on headless Linux host)
- **Date Verified:** `2026-12-06`
- **Inputs:** Phase 0 Spike `S-8` (`spikes/web-editing-surface/`), Sub-phase 6.1 browser spike (`spikes/web-editing-surface/results.json`), `ADR-S02` (Design B), `ADR-S07` (browser matrix), `ADR-B02` / `ADR-B09` (synchronous WASM execution)

---

## 1. Context

`@ravz/web` must project the Rust engine's `RenderTree` and incremental `PatchOp`s onto browser DOM nodes while translating native text, keyboard, IME composition, clipboard, selection, and pointer signals into Phase 2 engine intents and commands. Under Design B (`ADR-S02`), the browser's native text stack shapes glyphs, wraps lines, draws carets and spell-check underlines, and hosts OS input methods, while Rust remains the sole authority for document structure, text, selection, capabilities, and history.

---

## 2. Decision

1. **Primary Surface — Single `contenteditable="true"` Root (`Candidate 1A`):**
   - `@ravz/web` mounts **one** `contenteditable="true"` root element inside the consumer-supplied container (switched to `contenteditable="false"` with `aria-readonly="true"` and `tabindex="0"` in `readOnly` mode so keyboard focus, selection, and copy remain functional without allowing native edits).
   - Non-composition edits are intercepted synchronously in `beforeinput` via `event.preventDefault()` (Policy `P1`, `ADR-W08`), dispatched synchronously to `RavzCoreEditor`, and rendered exclusively from the resulting engine patches.
   - During active IME composition (`compositionstart` through `compositionend`), the browser transiently owns the composing block's text node (`Policy P2`), patches to that block are held back (`WEB-004`), and a single commit intent reconciles the DOM to the engine on `compositionend`.
2. **Single Root Over Per-Block Editable Elements:**
   - All editable blocks live under the single editable root rather than separate `contenteditable="true"` hosts per block, preserving native cross-block pointer drag selection, `Shift+Arrow` range extension, `Select All`, and continuous screen-reader reading order.
3. **Empty Blocks, Inline Atoms, and Block Islands:**
   - Empty editable text blocks contain a single sentinel `<br data-ravz-filler="true">` so every target engine gives the empty line non-zero height (`18 px` in Chromium `159`, `22 px` in Firefox `159`) and accepts collapsed caret placement at `(blockEl, 0)`.
   - Inline atoms (such as mentions or badges) render as `<span contenteditable="false" data-ravz-atom="<kind>">` inside block content; caret crossing at atom edges is normalized and stepped via engine selection commands where browser native arrow stepping stalls.
   - Block islands render as `<div contenteditable="false" data-ravz-island="<kind>">` with `role` and `aria-label` derived from `contracts/a11y/semantics.json`, isolating inner events and DOM mutations (`WEB-005`).
4. **Platform-Assistance Attribute Defaults:**
   - `translate="no"` by default (configurable via `platformAssist.translate`) to prevent browser page-translation extensions from mutating live text nodes (`WEB-003`).
   - `spellcheck="true"` by default in `editable` mode (`"false"` in `readOnly`), configurable via `platformAssist.spellcheck`; spell-check replacements arrive as cancelable `beforeinput` (`insertReplacementText`) and translate to `replace_range`.
   - `autocorrect` and `autocapitalize` default to `"on"` / `"sentences"` unless overridden via `platformAssist`, with `dir` derived per block (`dir="rtl"` / `dir="ltr"` / `dir="auto"`) and `lang` propagated from document/tree context.
   - Plain `contenteditable="true"` is used rather than `contenteditable="plaintext-only"` because `plaintext-only` suppresses rich format `beforeinput` signals (`formatBold`, `formatItalic`) in several engines while offering no security advantage when `beforeinput` already cancels untrusted mutations (`P1`).

---

## 3. Alternatives Considered

| Candidate | Verdict | Reason & Evidence (`2026-12-06`) |
| --- | --- | --- |
| **1A. Single `contenteditable="true"` root + `beforeinput` `P1`/`P2`** | **Selected** | Supported in Chromium `159.0.8154.6`, Firefox `159.0`, and WebKit/Safari `16.4+` spec; native cross-block selection (`rangeCount: 1` across `<p>` siblings), `0` DOM drift under `P1`, native spell-check & accessibility tree. |
| **1B. Per-block `contenteditable="true"` elements** | **Rejected** | Restricts active editing host to a single block (`activeHostRestrictedToFirstBlock: true`), breaking native Shift-arrow cross-block selection, multi-block IME/cut, and unified textbox/document screen-reader navigation. |
| **2. W3C `EditContext` API** | **Rejected for v1 primary surface** | Verified `window.EditContext === undefined` (`editContext: false`) in Firefox `159.0` on `2026-12-06`, and unavailable in Safari `16.4+`. Cannot satisfy cross-browser v1 matrix (`ADR-S07`). Kept only as a future revisit option if Gecko and WebKit ship interoperable implementations. |
| **3. Hidden `<textarea>` proxy + custom-drawn / non-editable DOM** | **Rejected** | Destroys native pointer selection across wrapped variable-height blocks, loses browser spell-check underlines, breaks touch selection handles, and hides document structure from assistive technologies unless a full shadow accessibility tree is duplicated. |
| **4. Uncontrolled `contenteditable` DOM as source of truth + MutationObserver diffing** | **Rejected a priori** | Violates `SYS-ADR-003` single authority; browser-generated markup (`<div>`, `<font>`, `<span>` soup) diverges across engines and corrupts undo history (`Spike S-8`). |

---

## 4. Empirical Evidence (`2026-12-06`)

Measured in `spikes/web-editing-surface/results.json` on Linux `x86_64` (`Node v26.13.1`):

- **Chromium `159.0.8154.6` (Playwright headless):**
  - `@ravz/core` + `ravz_wasm.wasm` synchronous `dispatchIntent(insertText)`: **`142 µs` mean** (`100 µs` p50, `200 µs` p95, `800 µs` p99).
  - Synchronous `resolve_keymap`: **`23.5 µs` mean** (`< 100 µs` p50, `100 µs` p95).
  - `P1` `beforeinput` cancellation: `domUnmutatedByBrowserUnderP1: true`, `inputFiredWhenPrevented: false`.
  - Strict CSP (`default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'none'; require-trusted-types-for 'script'`): `carrierOk: true`, CSSOM `whiteSpace: "pre-wrap"` applied with **`0` CSP violations**, `innerHTML` blocked by Trusted Types (`true`).
- **Firefox `159.0` (Playwright headless; system Firefox `161.0` also present):**
  - `@ravz/core` + `ravz_wasm.wasm` synchronous `dispatchIntent(insertText)`: **`145 µs` unquantized mean** over 200 calls (Firefox coarsens individual `performance.now()` deltas to `1,000 µs` steps).
  - Synchronous `resolve_keymap`: **`15.0 µs` unquantized mean**.
  - `EditContext`: `false`; `Selection.prototype.getComposedRanges`: `true`; `ShadowRoot.prototype.getSelection`: `false`.
  - `P1` `beforeinput` cancellation & strict CSP + Trusted Types: identical pass (`0` violations, `innerHTML` blocked).
- **Unproven Assumptions / Host Gaps:**
  - Playwright WPE WebKit `27.2` could not launch on Manjaro Linux due to missing Ubuntu `libicudata.so.74`; consumer macOS Safari `16.4+`, best-effort iOS Safari / Android Chrome virtual keyboards, real OS CJK/RTL IMEs, and real screen readers were not executed on this Linux machine.

---

## 5. Consequences

- **Positive:** One coherent surface works across Blink, Gecko, and WebKit standards without engine-specific rendering forks; synchronous WASM latency (`~0.14 ms`) leaves `> 98%` of an `8.33 ms` `120 Hz` frame free for browser layout and paint.
- **Negative / Mitigations:** Requires a `MutationObserver` foreign-mutation guard (`WEB-003`), explicit composition lock (`WEB-004`), and normalized caret/selection mapping around `<br data-ravz-filler>` and `contenteditable="false"` atoms/islands (`ADR-W02`, `ADR-W07`, `ADR-W08`).

---

## 6. When to Revisit

- If Firefox (Gecko) and Safari (WebKit) both ship stable `EditContext` support across the `ADR-S07` minimum browser floor and real-IME / screen-reader testing proves `EditContext` reduces composition edge cases without sacrificing accessibility.
- If manual iOS Safari / Android Chrome testing in Phase 8/11 reveals specific virtual-keyboard mutations where `beforeinput` `cancelable` is `false` outside composition (handled via narrowly scoped `ADR-W08` Policy `P2` entries).
