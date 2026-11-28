# ADR-R08: Closed 38-Role Style Vocabulary (`roles.json`) & Phase 03 Seed Token Resolution

- **Status:** Accepted (Seed Token Values Provisional Pending Phase 07 Visual Design)
- **Date:** 2026-11-28
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 03 — `crates/ravz-render/src/style/`, `contracts/style/roles.json`, `contracts/tokens/tokens.json`, `tools/tokens-gen/generate.mjs`

## Context

`ravz-render` must express block, inline, and decoration styling semantically without embedding CSS classes, platform UI modifiers, or raw hex colors in `BlockNode`, while providing a deterministic resolver across `light`, `dark`, and `high-contrast` modes.

## Decision

1. **Closed 38-Role Vocabulary (`contracts/style/roles.json`, `REN-012`):** `21` block roles, `9` inline roles, and `8` decoration roles, each declaring semantic token slots (`textColor`, `surface`, `border`, `fontFamily`, `fontSize`, `lineHeight`, `spacing`, `radius`), a deterministic `fallbackRole`, and a mandatory `nonStyleStateCarrier` (`REN-006`).
2. **Codegen Rust Token Table (`tokens_generated.rs`):** `tools/tokens-gen/generate.mjs` compiles `contracts/tokens/tokens.json` into `crates/ravz-render/src/style/tokens_generated.rs` using `Q26.6` `FixedPx64(i32)` lengths and `&'static str` colors/fonts (zero floats), checked for zero drift in `make phase0-check` (`S10`).
3. **Total Fallback Resolution (`resolve_role`):** Unknown role strings never error or panic; they resolve deterministically to `block.generic`, `inline.unknown`, or `decoration.ext` and emit a `REN-012` warning diagnostic.

## Alternatives Considered

- **Baking resolved colors/lengths directly into `BlockNode`:** Rejected because switching `Light <-> Dark` would require rebuilding all `100,000` `BlockNode`s instead of emitting an `O(1)` `0.35 µs` `ContextSignals.theme_changed` signal.
- **Free-form CSS/style strings on `BlockNode`:** Rejected because untrusted documents/extensions could inject arbitrary styling across host boundaries (`REN-012`).

## Consequences

- **Positive:** `0` content ops on theme toggle (`0.35 µs` p50 at `10k` blocks); compile-time & CI parity between `roles.json`, `tokens.json`, and Rust.
- **Negative:** Custom extensions in v1 compose from the closed 38-role vocabulary (`block.generic`, `block.island_frame`, `decoration.ext`) rather than registering arbitrary new token slots.
- **Trade-offs:** Defers final visual typography/palette polish to Phase 07 without blocking engine and conformance verification.

## When to Revisit

In Phase 07 when ratifying production visual tokens and WCAG AA/AAA contrast ratios across all modes.

## Related Decisions & Docs

- [S03: Tokens & Styling Strategy](../../../adr/S03-tokens-and-styling-strategy.md)
- [S10: Generated Files Policy](../../../adr/S10-generated-files-policy.md)
- [contracts/style/roles.json](../../../../contracts/style/roles.json)
