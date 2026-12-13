# W06 — Server-Side Rendering, Hydration Parity, and RSC Client Directives

**Purpose:** Define import-time purity, server snapshot behavior, hydration mismatch prevention, and React Server Components (`"use client"`) boundary rules for `@ravz/web` and `@ravz/react`.

- **Status:** Accepted
- **Date Verified:** `2026-12-06`
- **Inputs:** Next.js / Edge / Node.js SSR consumer suites (`tests/consumers/nextjs-ssr`, `tests/conformance/wasm/react_web_wasm_sdk.test.mjs`, `tests/e2e/web/suite-react-and-a11y.mjs`)

---

## 1. Context

Applications embedding `@ravz/react` in Next.js App Router, Remix, Astro, or custom Node/Edge SSR pipelines evaluate modules in environments without `window`, `document`, `navigator`, `HTMLElement`, or `MutationObserver`, and hydrate server-rendered HTML on the client via `hydrateRoot`. Any module-scope DOM access crashes SSR import; any divergence between server markup and initial client render triggers React hydration mismatch errors; and missing `"use client"` directives break RSC bundlers importing hooks or components from `@ravz/react`.

---

## 2. Decision

1. **Strict Import-Time Purity Across `@ravz/wasm`, `@ravz/core`, `@ravz/web`, and `@ravz/react`:**
   - Zero browser globals (`window`, `document`, `navigator`, `Element`, `Selection`) or WASM instantiation execute at module import time.
   - `useIsomorphicLayoutEffect` resolves to `useEffect` when `isServerRenderEnvironment()` is `true` (`typeof window === 'undefined' || typeof document === 'undefined'`), eliminating React SSR `useLayoutEffect` warnings.
2. **Deterministic Server Snapshot & Hydration-Identical `<EditorContent />`:**
   - Every `useSyncExternalStore` hook supplies `getServerSnapshot` returning frozen `SERVER_IDLE_CORE_SNAPSHOT` (or initial host-passed `editor.store.getSnapshot()` when pre-created on the server).
   - `<EditorContent />` renders **one empty `<div data-ravz-host="true">`** on both server and initial client render. `@ravz/web` `createSurface` attaches strictly inside commit-phase `useEffect` after hydration completes, producing **zero** recoverable or console hydration warnings (`verified (automated)` via real server-rendered HTML + `hydrateRoot(..., { onRecoverableError })` in Chromium `159` and Firefox `159`).
   - Deterministic React `useId()` values wire `DialogTitle`/`DialogDescription` and `MenuTrigger`/`MenuContent` ARIA IDs identically across server and client renders.
3. **Top-Level `"use client"` Directive Preservation:**
   - `packages/react/src/index.ts` and client entry modules declare `"use client";` as their first statement.
   - `tools/build/build-web-packages.sh` and `tools/release/verify-release-package.sh` mechanically fail the build if `packages/react/dist/index.js` ever loses its leading `"use client";` directive.

---

## 3. Alternatives Considered

- **Rendering static document HTML inside `<EditorContent />` during SSR and hydrating over it:** Rejected for Layer 1 editing surfaces because hydrating React VDOM over `contenteditable` blocks violates the central law that React never reconciles editable block/text DOM nodes (`§1`), and causes React unmount/update crashes once `@ravz/web` mutates text nodes directly. Static read-only HTML export belongs to Phase 10 (`ravz-interchange`).

---

## 4. Consequences

- **Positive:** Zero SSR import crashes, zero hydration mismatches, seamless Next.js App Router `"use client"` boundary consumption.
- **Trade-offs:** Editable document body populates on client commit effect once WASM initializes (`status === 'ready'`); consumers wanting pre-interactive skeleton placeholders render them via `useEditorStatus()` outside `<EditorContent />`.
