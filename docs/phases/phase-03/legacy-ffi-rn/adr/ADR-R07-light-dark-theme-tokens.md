# ADR-R07: Light/Dark `EditorTheme` Token Structure

- **Status:** Accepted (Phase 03)
- **Context:** Consuming applications need built-in light and dark themes plus OS Dynamic Type font scaling without pulling external styling libraries (`styled-components`, `nativewind`, etc.).
- **Decision:** Define a JSON-Schema-validated `EditorTheme` contract (`contracts/tokens/theme-tokens.schema.json`), provide `lightTheme` and `darkTheme` presets + `scaleThemeForDynamicType`, and propagate via a single `ThemeContext`.
- **Consequences:** Zero external dependencies and deterministic token parity enforced by integration tests.
- **When to Revisit:** When Part 4 exposes custom extension theme tokens.
