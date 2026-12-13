# K02 — Stylesheet Architecture, Cascade Layers, Scoping, and Styling Contract

**Purpose:** Finalize the `@ravz/react-kit` stylesheet delivery, cascade layer order, root/portal scoping, public styling contract, CSS build pipeline, custom theme routes, container-query responsiveness, and embedding-context limits.

- **Status:** Accepted
- **Date Verified:** `2026-12-13`
- **Inputs:** `ADR-S03` (CSS custom properties, no Tailwind/CSS-in-JS), `ADR-S07` (Desktop Chromium 115+, Firefox 115+, Safari 16.4+), `tools/styling-docs/generate.mjs`, `packages/react-kit/src/styles/ravz.css`

---

## 1. Context

Consumers embed `<RavzEditor>` into apps styled with plain CSS, CSS Modules, Tailwind, or existing design systems, often under strict Content Security Policies (no `unsafe-inline` styles) and with multiple editors per page. The kit must be easy to override without specificity battles, leak zero global rules, and work with zero runtime CSS-in-JS.

---

## 2. Decision

1. **Single Prebuilt Layered Stylesheet (`@ravz/react-kit/styles.css`):**
   - Layer order: `@layer ravz.tokens, ravz.base, ravz.content, ravz.chrome;`.
   - Unlayered consumer CSS overrides Ravz rules automatically without `!important`.
   - Because the confirmed browser floor (`ADR-S07`: Chromium 115+, Firefox 115+, Safari 16.4+) natively supports CSS `@layer` and container queries across all supported engines, only the layered stylesheet is shipped (no redundant unlayered duplicate).
   - Skipping the stylesheet import is supported; all components remain semantically accessible without it.
2. **Strict Root & Portal Scoping:**
   - Every rule is scoped under `[data-ravz-root]` or `[data-ravz-portal]`. Zero `:root` rules, zero global resets, zero ID selectors, zero `!important`, zero physical left/right layout properties (CSS logical properties only), and zero hardcoded color/pixel literals outside `@layer ravz.tokens`.
3. **Public Styling Contract (`contracts/api/styling-contract.snapshot.json`):**
   - Promised: `--ravz-*` custom properties, closed `data-ravz-part="<name>"` vocabulary (22 parts), documented `data-*` state attributes, and `<RavzEditor classNames={...} />`.
   - Not promised: Internal class names or private DOM structure.
   - Guarded by `node tools/styling-docs/generate.mjs --check` in CI.
4. **Build Tooling:**
   - Deterministic zero-external-dependency CSS assembly and policy linter in `tools/styling-docs/generate.mjs`, avoiding external CSS bundler dependencies while guaranteeing byte-identical output and strict policy enforcement.
5. **Custom Theme Routes:**
   - **Route 1 (Recommended — SSR & strict-CSP zero-flash):** Consumer overrides `--ravz-*` custom properties in their own CSS under `[data-ravz-root][data-ravz-theme="brand"]`.
   - **Route 2 (`createTheme` + CSSOM):** `createTheme({ name, extends, tokens })` validates overrides via `@ravz/tokens::validateCustomThemeTokens` and applies custom properties via `element.style.setProperty(...)` (CSSOM, compatible with strict CSP without `<style>` injection). Documented trade-off: custom values apply on client hydration.
   - **Route 3 (Nonce `<style>` injection):** Not added in v1 because Route 1 already provides zero-flash SSR custom theming under strict CSP without runtime markup injection.
6. **Container Responsiveness:**
   - Uses `@container ravz-editor` paired with a `ResizeObserver`-driven `data-size="compact" | "regular" | "wide"` fallback attribute on `[data-ravz-root]`.
7. **Embedding Contexts (Iframes & Shadow DOM):**
   - All DOM/window lookups derive from `ownerDocument` / `defaultView` (safe in iframes and popups).
   - Shadow DOM requires consumers to load `@ravz/react-kit/styles.css` inside the shadow root (e.g. via `adoptedStyleSheets` or `<link rel="stylesheet">`) and pass `layout.portal = 'root'`; Shadow DOM Selection APIs remain constrained per `ADR-W02`.

---

## 3. Evidence

- `node tools/styling-docs/generate.mjs --check` — passes all CSS lint rules (0 `:root`, 0 `!important`, 0 literals, 0 physical left/right properties, 0 undefined tokens) and matches `contracts/api/styling-contract.snapshot.json`.

---

## 4. When to Revisit

- If the browser support floor expands to engines lacking CSS `@layer`, or if Shadow DOM `adoptedStyleSheets` helper packaging is requested by enterprise hosts.
