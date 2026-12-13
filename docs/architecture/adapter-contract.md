# Platform-Neutral Editing Surface Adapter Contract

**Purpose:** Define the platform-neutral responsibilities, state invariants, port interfaces, and behavioral scenario IDs that every Ravz platform adapter (`@ravz/web` on Web, iOS UIKit/TextKit in Phase 8, Android View/Compose in Phase 8, React Native in Phase 8, Flutter in Phase 9) must satisfy.

---

## 1. Core Law: Projection Out, Intents In

Every platform adapter sits strictly between a native text/UI view system and a `RavzCoreEditor` (`crates/ravz-api` facade):

```text
  Native Platform Events (Keyboard, Text Input, IME, Pointer, Clipboard, Accessibility)
          │
          │  1. Synchronous translation to IntentPayload / CommandPayload / WireSelection (zero editing logic)
          ▼
  RavzCoreEditor / RavzRuntime (Single Authority: Document, Selection, History, Capabilities, RenderTree)
          │
          │  2. Sequenced Snapshot / Anchor-Addressed PatchOps + DecorationPatchOps + SelectionView
          ▼
  Platform Adapter View Projection (DOM on Web, UITextView/Layout on iOS, EditText on Android, RenderBox on Flutter)
```

1. **Single Authority:** The platform view is never the source of truth for document structure, text, marks, selection, capabilities, or undo history.
2. **Zero Editing Logic in Adapter:** Adapters never implement Enter splitting rules, Backspace block merging, list indentation, markdown input rules, or shortcut tables; every action delegates to engine intents, commands, or `resolveKeymap`.
3. **Synchronous Default-Action Decisions (`WEB-008`):** Wherever the host platform requires default-action suppression synchronously inside an event callback, the adapter decides synchronously without awaiting asynchronous promises.

---

## 2. Normative Adapter Responsibilities Matrix

| Responsibility | Normative Requirement | Invariant / Diagnostic Codes | Scenario IDs | Web Realization Note (`@ravz/web`) |
| --- | --- | --- | --- | --- |
| **Lifecycle & Single Surface** | Attach to one host container per editor (`WEB-012` on duplicate attach); idempotent `dispose()` releasing 100% of listeners, observers, timers, animation frames, portals, and handles (`WEB-007`). | `WEB-007`, `WEB-012` | `SCN-LIFE-001`..`004` | Scoped to `container.ownerDocument`; tracked by `ResourceLedger`. |
| **Patch Application & Rebuild** | Apply `snapshot`/`reset` full builds and incremental `PatchOp`s (`block.insert/remove/move/retag/attrs`, `text.edit/restyle`, `content.replace`) + `DecorationPatchOp`s atomically under strict epoch continuity (`REN-014`); preserve node identity across updates/moves; incremental output equals fresh build (`REN-005`, `WEB-001`). | `REN-004`, `REN-005`, `REN-014`, `WEB-001` | `SCN-RENDER-001`..`005` | Keyed by `BlockId` via `BlockDomIndex`; `<br data-ravz-filler="true">` in empty editable blocks. |
| **Input Translation** | Map native text insertion, paragraph/soft-break, grapheme/word/line deletion, replacement text, and history undo/redo to engine intents/commands; never allow native platform undo/redo to mutate view state; cancel and report unknown input types (`WEB-013`). | `WEB-008`, `WEB-013` | `SCN-INPUT-001`..`010` | `beforeinput` `P1` (`preventDefault()` + sync `dispatchIntent`); `getTargetRanges()` UTF-16 range mapping. |
| **IME Composition** | Follow engine composition state machine (`ADR-E05`): record composition start anchor, let platform own composing text transiently, suppress adapter patches/selection writes on composing block (`WEB-004`), queue external patches boundedly (`LIM-WEB-COMPOSITION-QUEUE`), commit once on composition end, then flush queued updates. | `WEB-004`, `LIM-WEB-COMPOSITION-QUEUE` | `SCN-IME-001`..`005` | `compositionstart` / `compositionupdate` / `compositionend` under `Policy P2`. |
| **Keyboard & Escape Hatch** | Normalize key chords (`Mod` alias + platform) and resolve via engine keymap tables; ignore keystrokes during composition; guarantee a keyboard-only focus escape hatch (`Escape` / configurable `Tab` policy, no keyboard trap). | `WEB-008` | `SCN-KEY-001`..`006` | `keydown` -> `editor.resolveKeymap()`; `Escape` exits surface or dismisses floating UI. |
| **Selection Synchronization** | Bidirectional mapping between platform coordinates and engine `WireSelection` in declared `OffsetUnit` with `O(depth + runs_in_block)` lookup; canonical normalization; revision-token re-entrancy guard; engine wins after commit (`WEB-002`); preserve engine selection while blurred; recover cleanly on unmappable offsets (`WEB-011`). | `WEB-002`, `WEB-011` | `SCN-SEL-001`..`007` | Coalesced `ownerDocument` `selectionchange`; open Shadow DOM via `getComposedRanges`. |
| **Clipboard, Drag & File Seams** | Ordered codec registry (`NativeSlice`, `PlainText`, extensible host codecs) with strict byte ceilings (`WEB-015`, `LIM-WEB-CLIPBOARD-BYTES`); atomic in-editor drag-move; file drops/pastes routed to host `onFiles` callback without SDK upload or storage. | `WEB-015`, `LIM-WEB-CLIPBOARD-BYTES` | `SCN-CLIP-001`..`005` | Synchronous `ClipboardEvent` (`application/x-ravz-slice+json` + `text/plain`) & `DragEvent`. |
| **Geometry & Measurement Ports** | Implement `hitTest`, `caretRect`, `selectionRects`, and `scrollIntoView` in `Q26.6` `FixedPx` (`1/64` logical px) tagged with active `RenderEpoch`; batch reads after DOM/view writes to avoid forced synchronous layout thrash on typing path. | `STALE_GEOMETRY`, `GEOMETRY_UNAVAILABLE` | `SCN-GEOM-001`..`004` | `Range.getClientRects()`, `caretPositionFromPoint` / `caretRangeFromPoint`, nested scroll & `visualViewport` support. |
| **Accessibility Semantics** | Project all 23 roles in `contracts/a11y/semantics.json` table-driven onto platform accessibility primitives (`REN-006`); require accessible surface name (`RCT-006`); emit coalesced polite live announcements from localized `MessageCatalog`. | `REN-006`, `RCT-006` | `SCN-A11Y-001`..`006` | Native semantic HTML + ARIA attributes + single polite `aria-live` announcer per surface. |
| **Islands & Custom Views** | Render custom `IslandDescriptor` blocks into non-editable isolated containers; prevent inner events and mutations from leaking into surface input/guard pipelines (`WEB-005`); support keyboard node selection, entry, exit, and deletion; render untrusted/unsupported islands via declared inert fallback (`REN-015`). | `REN-015`, `WEB-005` | `SCN-ISL-001`..`004` | `contenteditable="false"` `[data-ravz-island]` container + portal mount/unmount lifecycle. |
| **Read-Only & Modes** | Synchronize with `EditorMode` (`editable` vs `readOnly`); block editing intents in `readOnly` while keeping focus, selection, copy, and link activation available. | `CMD-READ-ONLY` | `SCN-MODE-001`..`002` | `contenteditable="false"` + `aria-readonly="true"` + `tabindex="0"`. |
| **Foreign-Change Guard & Security** | Enforce URL scheme allowlist (`REN-009`, `TXT-UNSAFE-URL`); forbid HTML/script sinks (`WEB-006`); detect unexpected third-party view mutations, repair from engine `RenderTree`, report `WEB-003`, and trip circuit breaker on repair storms (`WEB-014`). | `WEB-003`, `WEB-006`, `WEB-014` | `SCN-SEC-001`..`005` | Scoped `MutationObserver` + `translate="no"` + CSP & Trusted Types compliance. |
| **Honest Capability Reporting** | Probe runtime platform capabilities at attach time and expose a structured `SurfaceCapabilities` report (emitting `WEB-010` when a required feature is absent). | `WEB-010` | `SCN-CAP-001` | `detectWebCapabilities(ownerDocument)` without touching global `window`/`document` (`WEB-009`). |

---

## 3. Platform-Neutral Scenario Catalog (`SCN-*`)

Mirrored in executable form under `tests/e2e/web/` for Web and reused verbatim as the behavioral acceptance checklist for Phases 8 and 9:

- **`SCN-LIFE-001`:** Mount surface, type, detach/dispose, verify `ResourceLedger` reads `0` (`WEB-007`).
- **`SCN-LIFE-002`:** Second surface attach to same editor fails with `WEB-012`.
- **`SCN-LIFE-003`:** Dispose during active IME composition cancels/cleans up cleanly with `0` leaked resources.
- **`SCN-LIFE-004`:** Replace document resets render epoch, updates view, and preserves focus stability.
- **`SCN-RENDER-001`:** All 14 built-in block kinds render with expected semantics and attributes.
- **`SCN-RENDER-002`:** Incremental patches over multi-step editing session equal a fresh full rebuild (`WEB-001`).
- **`SCN-RENDER-003`:** Decorations apply and clear without entering undo history or perturbing caret offset.
- **`SCN-RENDER-004`:** Mixed LTR/RTL (`BiDi`) paragraphs resolve per-block direction (`ltr` / `rtl`).
- **`SCN-RENDER-005`:** Empty text blocks remain focusable, measurable (`height > 0`), and accept caret placement.
- **`SCN-INPUT-001`:** Typing Latin, astral emoji (`👨‍👩‍👧‍👦`, `🚀`), combining marks (`e\u0301`), and RTL (`مرحبا`) preserves exact code points without lone-surrogate corruption.
- **`SCN-INPUT-002`:** `Enter` splits blocks and `Shift+Enter` inserts soft hard-break (`<br>`).
- **`SCN-INPUT-003`:** `Backspace` and `Delete` merge at block boundaries and delete grapheme clusters cleanly.
- **`SCN-INPUT-004`:** Word and line deletions remove the expected range.
- **`SCN-INPUT-005`:** `Undo` and `Redo` work identically via keyboard shortcut, toolbar command, and native `historyUndo`/`historyRedo` interception.
- **`SCN-INPUT-006`:** Formatting mark toggles (`bold`, `italic`, `underline`, `strikethrough`, `code`) apply to range selection and toggle stored marks at collapsed caret.
- **`SCN-INPUT-007`:** `insertReplacementText` (spell-check / autocorrect replacement) replaces target UTF-16 range atomically.
- **`SCN-INPUT-008`:** Unknown `inputType` is canceled (`preventDefault`) and emits diagnostic `WEB-013` with zero document/view drift.
- **`SCN-IME-001`:** Composition session (`start -> update -> end`) commits final composed text in one undoable transaction without mutating composing DOM mid-session (`WEB-004`).
- **`SCN-IME-002`:** External/programmatic update arriving during active composition is queued and applied deterministically after `compositionend`.
- **`SCN-IME-003`:** Composition replacing an existing non-collapsed range deletes replaced range and commits composed text accurately.
- **`SCN-KEY-001`:** Extension and built-in keymap chords (`Mod+B`, `Mod+Shift+A`, two-stroke chords) resolve through engine keymap tables.
- **`SCN-KEY-002`:** `Tab` / `Shift+Tab` indents/outdents where list/indent policy applies, while `Escape` provides a guaranteed keyboard focus escape hatch (no keyboard trap).
- **`SCN-SEL-001`:** Pointer and keyboard selection changes synchronize to engine `WireSelection` without incrementing document revision.
- **`SCN-SEL-002`:** Cross-block forward and backward range selections preserve anchor/focus directionality.
- **`SCN-SEL-003`:** Blur preserves engine selection while toolbar/dialog commands execute, restoring native selection on refocus.
- **`SCN-SEL-004`:** Caret crosses inline atoms (`@mention`, `badge`) and block islands cleanly in single arrow steps.
- **`SCN-CLIP-001`:** Copy and paste within/across Ravz editors round-trips rich structure via `application/x-ravz-slice+json`.
- **`SCN-CLIP-002`:** External `text/plain` multi-line paste splits into blocks per engine plain-text slice rules; `cut` executes as one atomic transaction.
- **`SCN-CLIP-003`:** Custom `ClipboardCodec` registration intercepts custom MIME payloads; oversized payloads fail with `WEB-015`.
- **`SCN-CLIP-004`:** Intra-editor text drag-and-drop moves text atomically; file drop/paste invokes host `onFiles` callback.
- **`SCN-GEOM-001`:** `caretRect`, `selectionRects`, `hitTest`, and `scrollIntoView` return epoch-tagged coordinates accurate under scrolling, zoom, and RTL.
- **`SCN-A11Y-001`:** Missing surface or toolbar accessible name emits `RCT-006`; valid surface projects `contracts/a11y/semantics.json` roles and polite live announcements.
- **`SCN-ISL-001`:** Interactive controls inside an island handle their own keyboard/input/DOM mutations without triggering adapter intents or `WEB-003` repairs (`WEB-005`).
- **`SCN-ISL-002`:** Island block supports keyboard node selection, focus entry, `Escape` exit, and `Backspace`/`Delete` removal.
- **`SCN-MODE-001`:** Switching `editable <-> readOnly` mid-session disables text mutation while preserving selection and copy.
- **`SCN-SEC-001`:** Hostile XSS payloads across document JSON, links, extension labels, island props, and clipboard remain 100% inert under strict CSP and enforced Trusted Types.
- **`SCN-SEC-002`:** Foreign DOM injection is repaired immediately to engine state with `WEB-003`, and a mutation storm trips circuit breaker `WEB-014`.
