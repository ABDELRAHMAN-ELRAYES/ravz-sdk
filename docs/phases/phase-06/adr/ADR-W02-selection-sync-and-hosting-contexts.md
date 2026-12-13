# W02 — DOM ↔ Engine Selection Synchronization and Hosting Contexts

**Purpose:** Define bidirectional UTF-16 position mapping, `selectionchange` loop prevention, directional selection preservation, and support for `iframe` and `ShadowRoot` hosting contexts in `@ravz/web`.

- **Status:** Accepted
- **Date Verified:** `2026-12-06`
- **Inputs:** `ADR-D03` / `ADR-B03` (UTF-16 wire unit negotiation), `ADR-E01` (block-addressed selection), Sub-phase 6.1 browser spike (`spikes/web-editing-surface/results.json`)

---

## 1. Context

Browser DOM selections (`Selection` and `Range`) are expressed as `(Node, offset)` pairs where `offset` is UTF-16 code units inside `Text` nodes and child-node indices inside `Element` nodes. Equivalent caret positions have multiple DOM representations (end of previous run vs start of next run, element child index vs text offset `0`, empty block `(p, 0)` vs before `<br data-ravz-filler="true">`). Furthermore, programmatic `Selection.setBaseAndExtent` calls fire asynchronous `selectionchange` events on `ownerDocument`, creating feedback loops if guarded only by a boolean flag, and consumers embed editors inside `iframe` documents and open Web Component `ShadowRoot`s.

---

## 2. Decision

1. **Zero Hand-Rolled UTF-8 Math in JS (`offsetUnit: 'utf16'`):**
   - `@ravz/web` requires `RavzCoreEditor` configured with `offsetUnit: 'utf16'` (`ADR-B03`), mapping DOM `Text` node UTF-16 offsets `1:1` to engine `WireOffset { unit: 'utf16', value }` in `O(depth + runs_in_block)` via `DomBlockIndex`. Grapheme-cluster and surrogate-pair snapping remain authoritative in Rust (`ravz-doc` / `ravz-editor`).
2. **Independent Naive Full-DOM-Walk Oracle (`mapDomPointNaiveOracle`):**
   - `@ravz/web/testing` ships a deliberately naive full-DOM traversal oracle that ignores `DomBlockIndex` completely; `fast-check` browser property suites verify `mapDomPointToEnginePosition` against the naive oracle across astral emoji, combining marks, RTL runs, inline atoms, and nested marks (`WEB-002`).
3. **Monotonic Write-Token Loop Guard (`SelectionSynchronizer`):**
   - `selectionchange` on `surfaceEl.ownerDocument` is coalesced onto one microtask per turn.
   - Programmatic DOM selection writes increment a monotonic `activeWriteToken` and set `ignoredTokenFloor = activeWriteToken` rather than toggling a boolean flag, cleanly suppressing echo `selectionchange` microtasks without dropping subsequent genuine user pointer/caret changes.
   - `Selection.setBaseAndExtent(anchorNode, anchorOffset, focusNode, focusOffset)` preserves backward (`focus < anchor`) vs forward (`anchor <= focus`) selection directionality.
   - Programmatic selection never writes to the browser `Selection` when the surface is blurred (preventing focus theft and unintended mobile keyboard popups) or inside an active IME composing block (`WEB-004`).
4. **Hosting Contexts (`ownerDocument`, `iframe`, Open `ShadowRoot`):**
   - Every DOM API lookup (`getOwnerDocument`, `getDefaultView`) resolves from the mounted container rather than global `window`/`document`, supporting same-origin `iframe` and secondary windows (`verified (automated)` in Chromium `159` and Firefox `159`).
   - Open `ShadowRoot` hosting uses `Selection.prototype.getComposedRanges({ shadowRoots: [shadow] })`, verified present and functional in both Chromium `159.0.8154.6` and Firefox `159.0` (`spikes/web-editing-surface/results.json`). If a legacy host lacks `getComposedRanges`, `@ravz/web` emits diagnostic `WEB-010`. Closed `ShadowRoot`s (`mode: 'closed'`) are unsupported by design because browser APIs hide inner selection endpoints without a host-supplied reference.

---

## 3. Alternatives Considered

- **Boolean `isUpdatingSelection` flag:** Rejected because `selectionchange` fires asynchronously after synchronous `setBaseAndExtent` returns, causing boolean guards reset in `finally` to miss the queued event and trigger redundant engine round-trips.
- **ShadowRoot.prototype.getSelection():** Rejected as primary Shadow DOM mechanism because Sub-phase 6.1 spike proved `shadowGetSelection: false` in Firefox `159.0`, whereas W3C standard `Selection.prototype.getComposedRanges` returned `true` in both Chromium `159` and Firefox `159`.

---

## 4. Consequences

- **Positive:** Deterministic `O(depth + runs_in_block)` selection mapping, zero echo loops, preserved backward Shift+Arrow selection, verified `iframe` and open `ShadowRoot` compatibility.
- **Trade-offs:** Closed Shadow DOM remains unsupported unless W3C exposes composed endpoints without root references.
