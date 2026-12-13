# Ravz Design Tokens Contract (`contracts/tokens/`)

**Purpose:** Document the single source of truth (`contracts/tokens/tokens.json`) for Ravz SDK visual tokens across web (`@ravz/tokens`, `@ravz/react-kit`), Rust rendering (`crates/ravz-render`), and future native targets (`Swift`, `Kotlin`, `Dart`).

## Structure

`contracts/tokens/tokens.json` uses a three-layer architecture (`ADR-K01`):

1. **`primitives`**: Raw scales (neutral slate ramp, royal-purple accent ramp, feedback colors, system font stacks, spacing, sizing, radii, shadows, z-index layers, motion durations/easing, opacity, border widths).
2. **`semantics`**: Role-based tokens (`surface`, `textPrimary`, `accentDefault`, `focusRing`, etc.) resolved across four modes:
   - `light`
   - `dark`
   - `high-contrast` (dark high-contrast surface, >= 7.0:1 text, >= 4.5:1 UI/focus)
   - `high-contrast-light` (light high-contrast surface, >= 7.0:1 text, >= 4.5:1 UI/focus)
3. **`components`**: Targeted per-component override hooks (`toolbarMinHeight`, `toolbarButtonSize`, `menuMinWidth`, etc.) defaulting to semantic or primitive tokens.

Additional top-level sections:
- **`forcedColors`**: CSS System Color keyword mappings emitted under `@media (forced-colors: active)`.
- **`pairings`**: Foreground/background pairings verified by `node tools/contrast-check/verify-contrast.mjs` against WCAG 2.2 AA (`>= 4.5:1` normal text, `>= 3.0:1` UI boundaries and focus indicators) and high-contrast targets (`>= 7.0:1` text, `>= 4.5:1` UI/focus).

## Generation & Verification

Never edit generated outputs by hand. Run:

```bash
node tools/tokens-gen/generate.mjs
node tools/tokens-gen/generate.mjs --check
node tools/tokens-gen/test-tokens-gen.mjs
node tools/contrast-check/verify-contrast.mjs
```
