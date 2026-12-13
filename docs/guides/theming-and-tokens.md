# Theming and Design Tokens Guide

**Purpose:** Configure built-in themes (`light`, `dark`, `high-contrast`, `high-contrast-light`, `system`), custom themes, forced colors, and root-scoped multi-editor theming (`ADR-K01`, `ADR-K02`).

## Built-in Modes

Built-in themes require zero JavaScript and zero inline `<style>` tags:
- `light` (neutral slate + royal-purple `#6D28D9` accent, >= 5.21:1 text contrast)
- `dark` (slate-950 + royal-purple `#A78BFA` accent)
- `high-contrast` & `high-contrast-light` (>= 7.66:1 text contrast, 2px borders, zero shadows)
- `system` (pure CSS `@media (prefers-color-scheme: dark)` and `@media (prefers-contrast: more)`, zero SSR flash)
- `@media (forced-colors: active)` automatic system-color mapping

## Custom Themes

1. **Recommended (SSR & strict-CSP zero-flash):** Override `--ravz-*` custom properties in your CSS under `[data-ravz-root][data-ravz-theme="brand"]`.
2. **Programmatic (`createTheme`):** Validated at runtime via `@ravz/tokens::validateCustomThemeTokens` and applied via CSSOM (`element.style.setProperty`, compatible with strict CSP; applies on client hydration).
