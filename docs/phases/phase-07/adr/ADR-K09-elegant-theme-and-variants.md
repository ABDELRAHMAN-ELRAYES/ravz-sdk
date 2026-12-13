# ADR K09 — Neutral Elegant Theme Family, Block-First Canvas, Toolbar Variants, and Experimental Panels

- **Status:** Accepted
- **Date:** 2026-12-13
- **Owners:** React Styled Kit & Design Tokens (`@ravz/tokens`, `@ravz/icons`, `@ravz/react-kit`)
- **Related:** `K01`, `K02`, `K03`, `K04`, `K05`, `K07`

## Context

Embedders evaluating `<RavzEditor>` expect a calm, borderless, block-first document editor out of the box — with a neutral monochrome palette, an editable non-block Page Title, inline-editable tables with hover edge `+` controls, a hover-only code block language dropdown, and optional toolbar/panel chrome rather than a mandatory top bar.

## Decision

1. **Neutral `elegant` theme family in `contracts/tokens/tokens.json`:**
   - Adds `elegant` (light), `elegant-dark`, and pure-CSS `elegant-system` (`prefers-color-scheme` + `prefers-contrast: more` media queries).
   - Uses a neutral zinc/gray surface and border ramp (`#FFFFFF` canvas, `#18181B` ink, `#F1F1EF` soft gray active fill, `#E4E4E7` soft table/menu hairlines, `#3F3F46` neutral accent in light; inverted zinc ramp in dark).
   - Every semantic pairing passes automated WCAG 2.2 AA contrast verification via `tools/contrast-check/verify-contrast.mjs` (`126/126` pairing×mode checks: `min normal-text >= 4.5:1`, `min high-contrast >= 7.0:1`, `min UI/focus >= 3.0:1`).
   - `<RavzEditor>` defaults `theme` to `'elegant'` and `toolbar` to `false` (block-first canvas); `'light'`, `'dark'`, `'high-contrast'`, `'high-contrast-light'`, `'system'`, and opt-in top toolbars (`toolbar="default" | "document" | { preset, variant }`) remain first-class.
2. **Modular stylesheet parts (`packages/react-kit/src/styles/parts/*.css`):**
   - Surface rules (`01-canvas.css`, `02-toolbar-variants.css`, `03-controls-elegant.css`, `04-menus-and-surfaces.css`, `05-panels.css`, `06-block-canvas.css`) live in cohesive, token-only CSS part files assembled into the single layered `@ravz/react-kit/styles.css` by `tools/styling-docs/generate.mjs`.
   - Removes full-page outer borders and suppresses browser-default solid focus outlines on text inputs, Page Title, and table cells while preserving `:focus-visible` keyboard focus rings on interactive buttons.
3. **Icons, Block Controls, and Surfaces:**
   - Expanded the internal SVG catalog to 58 audited icons with zero external icon-package dependencies.
   - Added editable non-block `PageTitle` (stored in `DocumentMetadata.title`), searchable `BlockMenu` anchored directly beside the `18px` grip handle, markdown-hinted `SlashMenu` with instant 1-click neutral 3×3 tables, edge-hover `+` row/column table strips, hover-only code block pill with custom searchable language dropdown, `ToolbarVariant` (`'bar' | 'card' | 'floating'`), `'document'` preset, and experimental `OutlinePanel` / `InsertPanel`.
4. **Layer 1 Hooks:**
   - Added `@experimental` `useDocumentStats()`, `useOutline()`, and `useDocumentTitle()` in `@ravz/react` derived deterministically from `CoreSnapshot`.
5. **Deferrals:**
   - Font-family and font-size document marks remain deferred; the Inter/system font stack is provided via theme tokens with no bundled web fonts.

## Consequences

- `<RavzEditor />` delivers an immediate, clean block-first editing experience with zero configuration while remaining 100% token-driven, strict-CSP compatible, and capability-gated.
- Consumers can switch to classic toolbar mode or override any token via `createTheme` in a few lines.
