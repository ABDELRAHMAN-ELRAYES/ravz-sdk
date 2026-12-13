# K05 — Container-Based Responsiveness, Overflow Policy, and Mobile Targets

**Purpose:** Decide container size-class boundaries, toolbar overflow measurement strategy, touch target sizing, and mobile virtual-keyboard toolbar behavior.

- **Status:** Accepted
- **Date Verified:** `2026-12-13`
- **Inputs:** `packages/react-kit/src/toolbar/{config,resolve}.ts`, `packages/react-kit/src/styles/kit-layers.css`, `packages/react-kit/tests/toolbar-resolver.test.mjs`

---

## 1. Decision

1. **Container Size Classes (Not Viewport Breakpoints):**
   - `compact`: `< 520px`
   - `regular`: `520px .. 839px`
   - `wide`: `>= 840px`
   - Styled via `@container ravz-editor` paired with a `ResizeObserver`-driven `data-size` attribute on `[data-ravz-root]` (throttled via `requestAnimationFrame` with no feedback loops).
2. **Hybrid Overflow Measurement Strategy:**
   - On SSR and initial paint, `resolveToolbar` uses deterministic size-class width budgets (`compact: 340px`, `regular: 640px`, `wide: 1600px`) and per-item width estimates so SSR markup is predictable with zero layout thrash.
   - On the client, `ResizeObserver` measures the toolbar container inline-size and updates the pixel budget in a `requestAnimationFrame` callback without measuring on keystrokes.
   - Greedy priority selection stops at the first item exceeding remaining width so any wider container strictly displays a **superset** of any narrower container.
3. **Touch Targets & Mobile Virtual Keyboard:**
   - `@media (pointer: coarse)` expands interactive toolbar buttons and menu items to `--ravz-target-min-coarse` (`44px`).
   - Bottom-anchored toolbars subscribe to `window.visualViewport` resize/scroll events to remain above the software keyboard and respect safe-area insets.

---

## 2. Evidence

- `packages/react-kit/tests/toolbar-resolver.test.mjs` — width sweep from `80px` to `1200px` proves overflow completeness and strict wider-shows-superset monotonicity.

---

## 3. When to Revisit

- If real-device mobile testing reveals locale-specific label widths requiring per-item ResizeObserver caching beyond estimated widths.
