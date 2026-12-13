# W07 — Incremental DOM Patch Renderer, `DomBlockIndex`, Islands, and `ADR-R03` Virtualization Gate

**Purpose:** Define the incremental `PatchOp`/`DecorationPatchOp` DOM renderer, `O(depth + runs_in_block)` `DomBlockIndex`, custom island portal lifecycle (`WEB-005`), and record the measured browser evaluation of the `ADR-R03` virtualization gate.

- **Status:** Accepted
- **Date Verified:** `2026-12-06`
- **Inputs:** `ADR-R02` (anchor-addressed `PatchOp`s), `ADR-R03` (virtualization gate), `ADR-R06` (islands), `tests/conformance/web/run-render-vectors-dom.mjs` (`26` vectors in Chromium & Firefox), `tests/perf/baselines/web-dom-and-react-baseline.json`

---

## 1. Context

`ravz-render` emits anchor-addressed content patches (`block.insert`, `block.remove`, `block.move`, `block.retag`, `block.attrs`, `text.edit`, `text.restyle`, `content.replace`) and decoration patches tagged with `fromEpoch -> toEpoch`. `@ravz/web` must apply these patches atomically (`REN-004`, `REN-014`), produce canonical DOM identical to a full `applyReset` (`REN-005`, `WEB-001`), isolate developer-rendered React/DOM islands (`WEB-005`), and measure on real browser DOM at `1k`, `10k`, and `25k` blocks whether `ADR-R03` viewport windowing should be activated in v1.

---

## 2. Decision

1. **`DomBlockIndex` (`O(1)` Block Lookup + `O(depth)` Reverse Walk):**
   - `byBlockId: Map<string, BlockDomRecord>` provides `O(1)` lookup from decimal `BlockId` to `{ element, contentEl, childrenEl, runs, totalUtf16Len, mirror }`.
   - `elementToBlockId: WeakMap<Node, string>` resolves any DOM node inside the surface to its owning `BlockDomRecord` in at most `MAX_DEPTH` (`<= 32`) parent hops, never scanning siblings or `querySelector`.
2. **Atomic Validation & Fast Single-Run `characterData` Path:**
   - Before touching the DOM, `DomRenderer.validateContentOpsAtomically` simulates structural parent links and per-block UTF-16 lengths on lightweight shadow maps, rejecting cycle moves (`render-apply-001`), missing targets, or out-of-bounds text ranges (`render-apply-002`) with `PATCH_INVALID` while leaving prior DOM intact (`REN-004`).
   - Plain single-run `text.edit` patches mutate `Text.data` in place without recreating inline wrappers, preserving browser spell-check caches and selection stability.
   - Epoch discontinuities (`fromEpoch !== currentEpoch`) raise `RESYNC_REQUIRED` (recovering automatically via `fallbackTree` when outside IME composition, `REN-014`).
3. **Island Isolation & Fault Containment (`WEB-005`, `RCT-006`):**
   - Island blocks mount `<div contenteditable="false" tabindex="-1" data-ravz-island="<kind>" data-ravz-island-supported="true|false">` with null-prototype cloned props.
   - Events and `MutationObserver` records originating inside `[data-ravz-island]` are ignored by the surface input and `ForeignMutationGuard` pipelines (`WEB-005`).
   - `<EditorContent />` mounts React islands via `ReactDOM.createPortal` wrapped in per-island `IslandErrorBoundary`; a throwing island renders `[data-ravz-island-fault="true"]` and emits `RCT-006` without unmounting the editor.
4. **Measured `ADR-R03` Real-DOM Virtualization Gate (`2026-12-06`):**

   | Scale | Chromium `159` Mount+Layout | Chromium `159` Typing p50 / p95 | Chromium `159` Scroll Frame p95 | Firefox `159` Typing p50 / p95 |
   | ---: | ---: | ---: | ---: | ---: |
   | **`1,000` blocks** | `6.1 ms` | `0.2 ms` / `0.5 ms` | `< 1.0 ms` | `< 1.0 ms` / `1.0 ms` |
   | **`10,000` blocks** | `104.9 ms` | `0.7 ms` / `1.3 ms` | `< 1.0 ms` | `2.0 ms` / `5.0 ms` |
   | **`25,000` blocks** | `252.4 ms` | `1.2 ms` / `3.1 ms` | `< 1.0 ms` | `7.0 ms` / `10.0 ms` |

   - **Gate Verdict:** Retain **full DOM projection with incremental patch application** in v1 `@ravz/web` (do **not** destroy off-screen block DOM nodes). Interactive typing (`1.3 ms` p95 at `10k`, `3.1 ms` p95 at `25k`) and steady-state scrolling (`< 1 ms` p95) sit well inside both `16.6 ms` (60 Hz) and `8.33 ms` (120 Hz) budgets, while full DOM retention preserves native browser `Ctrl/Cmd+F` find-in-page, cross-viewport drag selection, `Select All`, and complete assistive-technology document traversal.
   - **Documented Revisit Threshold:** Documents exceeding `50,000` blocks incur initial mount+layout latency `> 500 ms`; Phase 7 stylesheets may optionally apply CSS `content-visibility: auto; contain-intrinsic-size: auto 24px` on non-focused blocks before invoking Rust `window/` DOM node unmounting.

---

## 3. Consequences

- **Positive:** 26/26 Phase 3 render conformance vectors pass in real Chromium and Firefox DOM; sub-4ms p95 typing at `25,000` blocks; native find-in-page and selection preserved.
- **Trade-offs:** Initial mount of `25,000+` blocks allocates `25,000+` DOM elements (`~252 ms`).
