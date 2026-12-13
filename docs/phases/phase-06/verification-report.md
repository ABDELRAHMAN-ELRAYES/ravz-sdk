# Phase 06 — Verification Report & Handoff Findings

- **Date:** `2026-12-06`
- **Environment:** Linux `x86_64` (Manjaro, 12th Gen Intel Core i7-12700H, Node `v26.13.1`, TypeScript `4.9.5`, Chromium `159.0.8154.6`, Firefox `159.0`, React `18.3.1` & `19.2.0`)

---

## 1. Real Bugs Caught & Fixed During Verification

1. **Upstream `@ravz/core` `resolveKeymap` & `queryUiItems` Wire Mismatch (`M8`):** Caught in Sub-phase `6.1` browser spike (`unknown field 'chord'`); fixed `resolveKeymap` to emit `strokes` and `queryUiItems` to pass `{}`.
2. **`DomRenderer` Multi-Op Batch Atomicity (`REN-004` / `render-apply-002`):** Caught by `run-render-vectors-dom.mjs`; extended `validateContentOpsAtomically` to simulate per-block UTF-16 lengths before mutating DOM so trailing out-of-bounds `text.edit` rejects the entire batch atomically.
3. **WAI-ARIA 1.2 Disallowed Attribute (`aria-selected="false"` on `<p>`) & Label Mismatch (WCAG 2.5.3):** Caught by `axe-core` in Chromium; gated ARIA state attributes by `ARIA_SELECTED_ROLES` / `ARIA_CHECKED_ROLES` / `ARIA_EXPANDED_ROLES` / `ARIA_READONLY_ROLES` in `semantics.ts` and aligned visible button text with `aria-label` in `apps/example-react-composable`.
4. **Firefox Composition-End `MutationObserver` Race Causing False `WEB-003` / `WEB-014` Storm:** Caught by cross-browser Firefox `159.0` E2E run on astral emoji + Arabic typing; added `DomRenderer.finishCompositionAndReset` so pending composition `MutationRecord`s are drained while `composingBlockId` is still locked before clearing composing state.
5. **Strict CSP `style-src-attr` Violation in Test Oracle (`packages/web/src/testing/index.ts`):** Caught by `strictCsp=true` (`style-src 'none'`); skipped copying `style` via `setAttribute('style', ...)` onto oracle root.
6. **`O(N)` Per-Keystroke `RecoveryCache` Serialization (`11.02 ms` -> `0.12 ms` at `10k` blocks):** Caught by `bench_wasm_and_store.mjs`; switched `RecoveryCache` in `crates/ravz-api` to `O(1)` `mark_committed` with lazy fault-time materialization and added `WeakMap` root indexing in `@ravz/core`.

---

## 2. Measured Bundle Sizes & Latencies (`2026-12-06`)

| Artifact / Metric | Raw Size / p50 | Gzipped Size / p95 | Notes |
| --- | ---: | ---: | --- |
| **`@ravz/web` ESM JS (excl. `./testing`)** | `199,903 B` (`195.2 KiB`) | **`42,395 B` (`41.4 KiB`)** | `0` React imports, `0` external deps |
| **`@ravz/react` ESM JS (excl. `./testing`)** | `105,017 B` (`102.6 KiB`) | **`22,607 B` (`22.1 KiB`)** | Includes provider, hooks, `EditorContent`, and all headless primitives; `0` CSS |
| **`@ravz/core` ESM JS** | `64,457 B` (`62.9 KiB`) | **`15,239 B` (`14.9 KiB`)** | Typed protocol client + external store |
| **`ravz_wasm.wasm` binary** | `1,320,015 B` (`1.26 MiB`) | **`441,347 B` (`431.0 KiB`)** | Pure-`std` Rust core + render + extension + api |
| **WASM Store `InsertText` (`10,000` blocks)** | **`0.12 ms` p50** | **`0.18 ms` p95** | Exact `1` WASM crossing/keystroke |
| **Chromium `159` DOM Typing (`10,000` blocks)** | **`0.70 ms` p50** | **`1.30 ms` p95** | `12x` faster than `16.6 ms` 60 Hz budget |
| **Chromium `159` DOM Typing (`25,000` blocks)** | **`1.20 ms` p50** | **`3.10 ms` p95** | Full DOM retained per `ADR-W07` |

---

## 3. Honest Unverified Gaps

- **Playwright WPE WebKit `27.2` on Manjaro Linux Host:** Blocked (`libicudata.so.74` missing on host OS); `.github/workflows/web-e2e.yml` configures Ubuntu & macOS WebKit execution in CI.
- **Physical OS IMEs & Mobile Soft Keyboards:** Automated suites run `simulated` composition sequences; manual protocols delivered in `tests/input-matrix/manual-ime-protocol.md`.
- **Live Assistive Technology Speech (NVDA / JAWS / VoiceOver):** Automated `axe-core` & WAI-ARIA role vectors pass (`0` violations); manual AT scripts delivered in `tests/a11y/screen-reader-protocols.md`.

---

## 4. Handoff Findings for Downstream Phases

- **For Phase 7 (`@ravz/react-kit` Complete Styled Editor):**
  - Target `[data-ravz-*]` (`DOM_CONTRACT_ATTRIBUTES`) and `[data-state]` / `[data-disabled]` / `[data-active]` exclusively; never write inline `style="..."` HTML attributes so `style-src` CSP compatibility is preserved.
  - Promote `Menu*`, `Dialog*`, `Tooltip*`, `FloatingLayer`, `SelectionToolbar`, and `ToolbarCustomItem` from `experimental` to `stable` once styled themes validate their ergonomics.
  - Optionally apply CSS `content-visibility: auto; contain-intrinsic-size: auto 24px` in Phase 7 stylesheets for `> 50,000`-block initial mount optimization (`ADR-W07`).
- **For Phases 8 & 9 (React Native, iOS, Android, Flutter Native Adapters):**
  - Implement [docs/architecture/adapter-contract.md](../../architecture/adapter-contract.md) and [docs/architecture/headless-components.md](../../architecture/headless-components.md) directly over `RavzCore` / `dev.ravz.core` with `offsetUnit: 'utf16'`, replicating the composition lock + post-composition flush order (`finishCompositionAndReset` lesson from Firefox `159`).
- **For Phase 10 (`ravz-interchange`):**
  - Plug hostile-safe Rust HTML import/export into `@ravz/web`'s `ClipboardCodec` seam (`SurfaceOptions.clipboardCodecs`, `ADR-W08`, user decision `A2`).
