# ADR-X07: Validated `createTheme()` Token Derivation

- **Status:** Accepted (Phase 04)
- **Context:** Customizing typography, spacing, colors, or corner radii with empty strings, negative sizes, or `NaN` values causes brittle layout crashes on React Native views.
- **Decision:** Provide `createTheme(base, overrides)` which deep-merges partial overrides onto `lightTheme` / `darkTheme` and validates every color string, finite positive typography/toolbar size, non-negative spacing/radius, and theme mode—throwing `RavzSdkError('THM-INVALID-TOKEN', ...)` on invalid input.
- **Consequences:** Host apps customize visuals safely without duplicating the full 30+ token object or introducing runtime style NaNs.
- **When to Revisit:** When adding additional optional visual token categories in future SDK versions.
