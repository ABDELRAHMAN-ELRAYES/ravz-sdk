# W05 — Headless UI Primitives and Floating Positioning Architecture

**Purpose:** Evaluate external React headless primitive and floating-positioning libraries against Ravz's zero-external-dependency rule (`ADR-S05`), bundle budgets, React 18/19 + SSR requirements, and swappable internal adapter seam.

- **Status:** Accepted
- **Date Verified:** `2026-12-06`
- **Inputs:** User decision `A5`, `ADR-S05` (`tools/arch-check/verify-zero-deps.sh`), `packages/react/src/primitives/conformance.ts` (`verifyOverlayAdapterSwapContract`)

---

## 1. Context

`@ravz/react` ships accessible headless composable controls (`Toolbar`, `ToolbarGroup`, `ToolbarButton`, `ToolbarToggle`, `ToolbarDropdown`, `ToolbarSeparator`, `ToolbarCustomItem`, `Menu*`, `Dialog*`, `Tooltip*`, `FloatingLayer`, `SelectionToolbar`) with zero shipped CSS. Section 2.2 requires evaluating at least three candidate primitive libraries plus Floating UI while respecting repository architectural constraints (`ADR-S05` / `AGENTS.md §1.1`).

---

## 2. Candidate Evaluation (`2026-12-06`)

| Candidate | License | Maintenance & React 18/19 + SSR | Est. Gzipped Footprint (Toolbar+Menu+Dialog+Tooltip+Positioning) | Fit Against `ADR-S05` Zero-Dep Policy |
| --- | --- | --- | --- | --- |
| **1. Radix UI Primitives (`@radix-ui/react-*`)** | MIT | Active; React 18 & 19 peer support; SSR-safe | ~28–35 KiB gzipped across `@radix-ui/react-toolbar`, `dropdown-menu`, `dialog`, `tooltip`, `FocusScope`, `DismissableLayer`, `@floating-ui/react-dom` | Blocked by `verify-zero-deps.sh` (adds ~18 transitive npm packages) |
| **2. Adobe React Aria (`react-aria` / `react-aria-components`)** | Apache-2.0 | Active; strong WCAG/i18n/RTL; SSR-safe via `<SSRProvider>` (no-op in React 18+) | ~35–48 KiB gzipped across hooks + `@react-stately/*` + `@react-aria/interactions` | Blocked by `verify-zero-deps.sh`; larger hook surface than Ravz's narrow Layer 1 needs |
| **3. Ariakit (`@ariakit/react`)** | MIT | Active; composable store model; React 18/19 + SSR support | ~24–30 KiB gzipped (`@ariakit/react-core` + `@floating-ui/dom`) | Blocked by `verify-zero-deps.sh` |
| **4. MUI Base UI (`@base-ui-components/react`)** | MIT | Active successor to `@mui/base`; React 18/19 + SSR | ~26–34 KiB gzipped (pre-1.0 API churn across minor releases) | Blocked by `verify-zero-deps.sh` + pre-1.0 churn risk |
| **5. Floating UI (`@floating-ui/dom` / `@floating-ui/react-dom`)** | MIT | Active industry standard for anchor collision math | ~4.5 KiB gzipped | Blocked by `verify-zero-deps.sh` unless vendored or implemented behind narrow adapter |
| **6. In-House Narrow Adapters Behind `primitives/internal/` (`Selected`)** | Apache-2.0 OR MIT (repo-owned) | First-party, zero transitive supply-chain surface, tested on React `18.3.1` & `19.2.0` + SSR `hydrateRoot` | **Entire `@ravz/react` package (provider + hooks + EditorContent + ALL primitives + positioning) is `22.6 KiB` gzipped (`22,607 B`)** | **100% compliant** with `verify-zero-deps.sh` and `strictCsp` (`style-src 'none'`) |

---

## 3. Decision

1. **Zero External npm Runtime Dependencies Preserved (`ADR-S05`):**
   - Implement the narrow WAI-ARIA APG 1.2 controllers (`Toolbar` roving tabindex with RTL flip and disabled-item focus healing, `MenuKeyboardControllerContract` with first-character typeahead and disabled skip, `DialogFocusTrapContract` with background `inert` and trigger/surface focus restore, `Tooltip` hover/focus/Escape controller, and `FloatingPositionAdapter` viewport flip/shift clamping over `visualViewport`) in-house under `packages/react/src/primitives/internal/overlay-adapters.ts`.
   - Implement polymorphic `asChild` prop/ref/handler merging (`mergeSlotProps`) in `packages/react/src/primitives/internal/slot.ts` without `React.Children.only` pitfalls on fragments or text.
2. **Mechanical Swappability Proof & Public Type Isolation:**
   - Zero internal adapter types (`FloatingPositionAdapter`, `MenuKeyboardControllerContract`, `DialogFocusTrapContract`) leak into `@ravz/react` public `.d.ts` (`verified` by `tools/api-snapshot/verify-snapshots.mjs`).
   - `verifyOverlayAdapterSwapContract()` (`packages/react/src/primitives/conformance.ts`) runs the identical collision/flip/clamp conformance suite against two distinct `FloatingPositionAdapter` implementations (`defaultFloatingPositionAdapter` and `minimalFixedSwapFloatingAdapter`).
3. **Stability Tiering (`§14.1.2`):**
   - `Toolbar`, `ToolbarGroup`, `ToolbarButton`, `ToolbarToggle`, `ToolbarDropdown`, and `ToolbarSeparator` are promoted to `stable` freeze-candidate tier; `ToolbarCustomItem`, `Menu*`, `Dialog*`, `Tooltip*`, `FloatingLayer`, and `SelectionToolbar` remain `experimental` until Phase 7 (`@ravz/react-kit`) exercises them across complete styled themes.

---

## 4. Consequences

- **Positive:** Zero supply-chain dependencies, `22.6 KiB` total gzipped `@ravz/react` bundle, zero inline HTML `style` attributes (CSSOM `element.style.transform` passes `style-src 'none'` CSP), and full ownership of editor-specific focus return (`returnFocusToEditor` + IME composition suppression on `SelectionToolbar`).
- **Trade-offs:** Complex nested sub-menus or virtualized comboboxes are intentionally out of Layer 1 scope until Phase 7 evaluates whether styled kit components need richer overlay widgets.
