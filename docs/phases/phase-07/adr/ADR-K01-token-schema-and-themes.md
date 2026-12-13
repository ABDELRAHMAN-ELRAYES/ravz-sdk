# K01 — Three-Layer Design Token Schema, Theme Modes, and Contrast Verification

**Purpose:** Finalize the platform-neutral design token architecture, naming vocabulary, theme modes, forced-colors mapping, WCAG 2.2 contrast pairings, and runtime `createTheme` validation contract.

- **Status:** Accepted
- **Date Verified:** `2026-12-13`
- **Inputs:** `ADR-S03` (CSS custom properties, no Tailwind/CSS-in-JS), `ADR-R08` (`ravz-render` Q26.6 fixed-point token table), `contracts/tokens/tokens.json`, `tools/contrast-check/verify-contrast.mjs`, `tools/tokens-gen/test-tokens-gen.mjs`

---

## 1. Context

`@ravz/react-kit` requires a complete, accessible, zero-runtime-CSS-in-JS theming system that:
1. Serves as the single source of truth for web (`@ravz/tokens`, `@ravz/react-kit`), Rust rendering (`crates/ravz-render`), and future native targets (`Swift`, `Kotlin`, `Dart` in Phases 8–9).
2. Supports `light`, `dark`, `high-contrast` (dark and light variants), `system` (pure-CSS media query, zero SSR flash), and `@media (forced-colors: active)`.
3. Scopes all CSS custom properties strictly to `[data-ravz-root]` and `[data-ravz-portal]` (never `:root`), allowing multiple differently themed editors on the same page.
4. Enforces WCAG 2.2 AA contrast mathematically in CI and validates custom themes at runtime.

---

## 2. Decision

1. **Three-Layer Token Source (`contracts/tokens/tokens.json`):**
   - **Primitives:** Neutral slate scale (`slate50`–`slate950`), **royal-purple** accent scale (`purple50`–`purple950`), semantic feedback ramps, system font stacks (zero bundled web fonts), spacing, sizing, radii, shadows, z-index layers, motion durations/easing, opacity, and border widths.
   - **Semantics:** Role-based tokens with explicit descriptions and complete definitions across all four modes (`light`, `dark`, `high-contrast`, `high-contrast-light`), preserving all 28 existing `crates/ravz-render` semantic keys.
   - **Components:** 9 targeted component hooks (`toolbarMinHeight`, `toolbarButtonSize`, `toolbarPaddingInline`, `toolbarPaddingBlock`, `menuMinWidth`, `popoverMaxWidth`, `dialogMaxWidth`, `slashMenuMaxHeight`, `blockHandleSize`) aliasing semantic/primitive tokens so consumers can customize one surface without redefining a full theme.
2. **Naming Vocabulary:** `--ravz-<kebab-token-name>` generated deterministically from camelCase keys in `contracts/tokens/tokens.json`.
3. **High-Contrast & Forced-Colors Policy:**
   - Standard modes (`light`, `dark`) enforce WCAG 2.2 AA (`>= 4.5:1` normal text, `>= 3.0:1` UI boundaries and focus indicators).
   - High-contrast modes (`high-contrast`, `high-contrast-light`) enforce `>= 7.0:1` text contrast, `>= 4.5:1` UI/focus contrast, `2px` control borders (`borderWidthStrong`), and `none` shadows.
   - `@media (forced-colors: active)` maps semantic color tokens to CSS System Color keywords (`Canvas`, `CanvasText`, `Highlight`, `HighlightText`, `LinkText`, `GrayText`, `ButtonFace`, `ButtonText`, `ButtonBorder`, `Mark`).
   - Disabled control text (`textDisabled` on `stateDisabledBg`) is explicitly marked `exempt: true` per WCAG 1.4.3 and asserted visually distinct (`>= 1.25:1` from enabled `textPrimary`).
4. **Runtime Custom Theme Validation (`@ravz/tokens::validateCustomThemeTokens`):**
   - Rejects unknown token names, invalid category values, missing alias targets, and circular aliases.
   - Computes WCAG contrast ratios for any overridden pairing and emits development warnings on low contrast.

---

## 3. Alternatives Considered

- **Shipping `:root` custom properties:** Rejected — violates editor-root scoping (`§7.3`) and prevents multiple editors with independent themes on one page.
- **Runtime CSS-in-JS theme objects:** Rejected — breaks strict CSP without `unsafe-inline` and adds runtime overhead (`ADR-S03`).
- **Two-layer tokens without component hooks:** Rejected — forces consumers who only want a taller toolbar or narrower dialog to override internal layout rules instead of a stable component token.

---

## 4. Evidence

- `node tools/tokens-gen/generate.mjs --check` — deterministic generation with 0 drift across `tools/tokens-gen/generated/`, `packages/tokens/src/`, and `crates/ravz-render/src/style/tokens_generated.rs`.
- `node tools/tokens-gen/test-tokens-gen.mjs` — verifies determinism, zero `:root` selectors, mode completeness, and rejection of invalid/missing/circular aliases.
- `node tools/contrast-check/verify-contrast.mjs` — verifies all 20 pairings × 4 modes (80 checks) pass WCAG 2.2 AA and high-contrast targets.

---

## 5. Consequences & When to Revisit

- **Positive:** Single source of truth across web, Rust, and future native platforms; zero SSR theme flash for `system`; strict CSP safe.
- **Trade-off:** Adding a new semantic token requires providing values for all four modes and regenerating via `tools/tokens-gen/generate.mjs`.
- **When to Revisit:** When adding additional official theme presets or when Phase 8 native generators require platform-specific elevation curves.
