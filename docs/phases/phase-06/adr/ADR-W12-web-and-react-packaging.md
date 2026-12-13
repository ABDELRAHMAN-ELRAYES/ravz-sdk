# W12 — Packaging, Module Formats, Build Targets, Peer Ranges & Tree-Shaking (`@ravz/web` & `@ravz/react`)

**Purpose:** Decide the package build pipeline, module format, ECMAScript target, `exports` map, React peer dependency range, `"use client"` directive preservation, development-check stripping, and provisional bundle size budgets for `@ravz/web` and `@ravz/react`.

- **Status:** Accepted
- **Date Verified:** `2026-12-06`
- **Inputs:** `ADR-S05` (zero external npm dependencies in `packages/*`), `ADR-S07` (Chromium 115+, Firefox 115+, Safari 16.4+, Node 20+), Phase 4 `@ravz/core` build pipeline (`tools/build/build-phase4-dist.sh`), User alignments `A4` & `A5` (`2026-12-06`)

---

## 1. Context

`@ravz/web` and `@ravz/react` are consumed by modern bundlers (Vite, Webpack 5, Rollup, esbuild, Next.js App/Pages Router) as well as Node.js 20+ SSR servers and zero-bundler browser ESM `importmap` environments. They must preserve tree-shaking so consumers importing only hooks do not ship toolbar/menu/dialog/floating code, preserve React Server Components `"use client"` boundaries, exclude test utilities from production bundles, and comply with `ADR-S05` (`verify-zero-deps.sh`).

---

## 2. Decision

1. **Pure ESM (`"type": "module"`) Compiled with `tsc` (`ES2022` Target):**
   - Both `@ravz/web` and `@ravz/react` ship standard, unbundled multi-module **ESM** (`.js` + `.d.ts`) targeting **`ES2022`** (natively supported by Chromium `115+`, Firefox `115+`, Safari `16.4+`, and Node `20+`, `ADR-S07`), matching `@ravz/core` and `@ravz/wasm`.
   - Why multi-module `tsc` ESM over a single-file bundler output: unbundled ESM modules with `"sideEffects": false` give Rollup, Vite, Webpack 5, and esbuild exact per-file module graphs for tree-shaking without bundler wrapper runtime overhead or external build dependencies (`ADR-S05`). Post-compile relative-specifier normalization appends `.js` extensions for native Node/browser ESM resolution, and a post-build check verifies `"use client";` remains the first statement of client entry modules.
2. **Strict `exports` Map & Non-Public `./testing` Subpath:**
   - Each package exposes **only** `"."` (tiered `stable` / `experimental` public API) and `"./testing"` (test-only helpers such as consistency checkers and ledger hooks, excluded from `stable`/`experimental` tiers and never imported by `"."`). Deep imports (`@ravz/web/src/*`, `@ravz/react/dist/internal/*`) are blocked both by `package.json#exports` and by `tools/arch-check/verify-phase0-rules.mjs`.
3. **Import-Time Purity & Deferred WASM Loading:**
   - `"sideEffects": false` on both packages. Importing `@ravz/web` or `@ravz/react` executes zero top-level DOM/window access and triggers zero WebAssembly compilation; WASM loads exclusively when `createEditor` or `RavzProvider` runs in an effect/initializer.
4. **React Peer Dependency Range (`Alignment A4`):**
   - `@ravz/react` declares `"peerDependencies": { "react": ">=18.2.0 || ^19.0.0", "react-dom": ">=18.2.0 || ^19.0.0" }`.
   - React `18.2.0` is the minimum release providing stable `useSyncExternalStore` + `useId` + concurrent `hydrateRoot`; both `react@18.3.1` and `react@19.2.0` are executed in automated SSR/hydration and lifecycle tests.
5. **Development-Only Checks & Production Stripping:**
   - Development diagnostics (`RCT-003` selector instability check, `RCT-004` extension prop change check, `RCT-006` missing accessible name check) are gated behind a dead-code-eliminable ` __RAVZ_DEV__` / `process.env.NODE_ENV !== 'production'` helper so production bundler builds strip dev-only assertions, while `./testing` invariant checkers (`WEB-001` DOM consistency oracle, `ResourceLedger`) live exclusively behind the `./testing` subpath and are 0-byte absent from `"."` production builds.
6. **Provisional Bundle Size Ceilings (Ratified as Hard Gates in Phase 11):**
   - `@ravz/web` (`"."` entry, gzip level 9, excluding WASM): provisional budget **`<= 18 KiB` gzip**.
   - `@ravz/react` (`"."` full entry including hooks + toolbar + menu + dialog + tooltip + floating wrappers, gzip level 9): provisional budget **`<= 16 KiB` gzip**; hooks-only tree-shaken import: **`<= 5 KiB` gzip**.

---

## 3. Alternatives Considered

- **Dual CJS + ESM (`require` + `import`):** Rejected; Node 20+ (including `require(esm)` in Node 22+) and all supported bundlers natively consume ESM, while dual CJS/ESM creates the dual-package hazard (duplicate React contexts if CJS and ESM load side-by-side).
- **Third-Party Library Bundler (`tsup` / `rollup` / `unbuild`):** Rejected under `ADR-S05` zero-npm-devDependency rule for `packages/*`; `tsc` + deterministic ESM specifier & `"use client"` verification script requires zero external build packages and produces readable 1:1 ESM modules.

---

## 4. Consequences & When to Revisit

- **Positive:** Zero dual-package React context bugs, deterministic reproducible builds, exact per-primitive tree-shaking, and preserved `"use client"` boundaries for RSC frameworks.
- **When to Revisit:** In Phase 11 when converting provisional size budgets into hard CI release gates, or when React 20 introduces a new major peer range.
