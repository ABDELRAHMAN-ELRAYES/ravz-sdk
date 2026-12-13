# W04 — Uncontrolled Engine-Authoritative Mode vs React Controlled Value Anti-Pattern

**Purpose:** Decide whether `@ravz/react` exposes a `<Editor value={docJson} onChange={setDocJson} />` React controlled prop API or enforces engine-authoritative state with explicit imperative `replaceDocument` / commit-event persistence seams.

- **Status:** Accepted
- **Date Verified:** `2026-12-06`
- **Inputs:** Measured browser & WASM serialization benchmarks (`tests/perf/baselines/web-dom-and-react-baseline.json`, `tests/perf/harness/react-web/bench_wasm_and_store.mjs`), `ADR-W08` (IME composition invariants)

---

## 1. Context

Many naive React text-input wrappers expose `value` and `onChange` props that serialize the entire document on every keystroke and feed the new JSON back through React props on the next render. For a rich block document engine with WASM state, undo history, selection anchors, and active IME compositions, per-keystroke full round-trip serialization has severe correctness and latency costs that must be quantified rather than assumed.

---

## 2. Measured Evidence (`2026-12-06`)

On a `10,000`-block document in headless Chromium `159.0.8154.6` and Firefox `159.0` (`tests/perf/baselines/web-dom-and-react-baseline.json`):

| Architecture | Per-Keystroke Cost (`10k` blocks) | Undo/Selection/IME Preservation |
| --- | --- | --- |
| **Engine-authoritative incremental patch (`RavzProvider` + `EditorContent`)** | **`0.7 ms` p50 / `1.3 ms` p95** (Chromium), `0.12 ms` WASM store | **100% preserved** (`WEB-004` IME safe) |
| **Naive controlled `exportDocument()` + React re-render per keystroke** | **`35.4 ms`** export alone in Chromium (`38.0 ms` Firefox) + `~191 ms` reload = **`> 225 ms` / keystroke** | **Destroys** active IME preedit, undo grouping, and transient selection affinity |

Full controlled round-tripping is **> 170x slower** than incremental engine patches at `10,000` blocks and violates the `16.6 ms` 60 Hz typing budget by over `13x`.

---

## 3. Decision

1. **No Controlled `value` Prop on `<RavzProvider>` or `<EditorContent>`:**
   - The Rust engine inside `RavzCoreEditor` is the sole authority during an editing session.
   - Initial content is supplied once via `createOptions.documentJson` (or loaded into a host-owned `editor` before mount).
2. **External Persistence & Whole-Document Replacement Seams:**
   - Outbound observation uses `useEditorEvent` / `editor.store.subscribe` and explicit `editor.exportDocument()` on debounced save, blur, or explicit user save action (matching `DocumentStoragePort` in `apps/example-react-composable`).
   - Inbound external replacement (such as switching open files or resetting to a template) uses explicit `editor.replaceDocument(nextJson)` (which bumps `RenderEpoch`, resets the DOM cleanly outside composition, and preserves handle identity).

---

## 4. Consequences

- **Positive:** Sub-2ms p95 typing at `10,000`–`25,000` blocks, zero IME composition clobbering, zero React reconciliation of document content.
- **Trade-offs:** Developers accustomed to `<textarea value={text} />` must use `createOptions.documentJson` + `useEditorEvent` / `editor.replaceDocument()` as documented in `docs/guides/composable-editor.md`.
