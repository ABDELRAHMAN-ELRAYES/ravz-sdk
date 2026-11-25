# ADR-X03: Reserved `core.*` Namespace Enforcement

- **Status:** Accepted (Phase 04)
- **Context:** Built-in block types (`core.paragraph`..`core.code`) carry canonical semantics across all hosts and future schema migrations. Allowing external extensions to register or shadow `core.*` identifiers would corrupt portability and built-in validation.
- **Decision:** Enforce strict rejection (`EXT-REG-RESERVED-PREFIX`) in both Rust manifest validation (`crates/ravz-editor/src/plugins`) and TypeScript extension builders (`defineBlockExtension`, `defineInlineExtension`, `defineCommand`) for any custom ID beginning with `core.`.
- **Consequences:** Host extensions cleanly namespace their own types (e.g. `tally.metric_card`, `tally.mention`), and built-in `core.*` types remain unambiguously SDK-owned.
- **When to Revisit:** Never.
