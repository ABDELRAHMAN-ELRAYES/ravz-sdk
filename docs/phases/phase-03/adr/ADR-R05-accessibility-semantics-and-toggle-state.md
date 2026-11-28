# ADR-R05: Platform-Neutral Accessibility `Semantics` Contract & Transient `ToggleExpansionMap`

- **Status:** Accepted
- **Date:** 2026-11-28
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 03 — `crates/ravz-render/src/ports/a11y.rs`, `contracts/a11y/semantics.json`

## Context

Web WAI-ARIA 1.2, iOS `UIAccessibility`, Android `AccessibilityNodeInfo`, and Flutter `SemanticsProperties` require consistent roles, heading levels, list set positions, table coordinates, checkbox/disclosure states, reading order, and action affordances. Additionally, `core.toggle` blocks must be expandable by readers in `EditorMode::ReadOnly` without mutating persisted document history.

## Decision

1. **Closed 23-Role `A11yRole` Vocabulary (`REN-006`):** Every `BlockNode` carries a non-optional `Semantics` record (`role`, `name`, `description`, `state`, `level`, `pos_in_set`, `set_size`, `table`, `direction`, `language`, `actions`). Dated platform mappings (verified `2026-11-27`) live in `contracts/a11y/semantics.json`.
2. **Normative Reading Order & State Parity:** Reading order is strictly **document pre-order**; every state-bearing role carries an explicit non-visual state field (`checked`, `expanded`, `level`, `pos_in_set`/`set_size`, `read_only`).
3. **Transient `ToggleExpansionMap` (`BTreeMap<BlockId, bool>`):** `core.toggle.collapsed_default` seeds initial `expanded = !collapsed_default`, while `RenderInput.toggle_states` overrides `expanded` transiently—allowing `ReadOnly` consumers to expand/collapse disclosures (`A11yAction::ExpandCollapse`) while suppressing mutating `A11yAction::ToggleCheckbox` on todo items.
4. **Scoped Inline & Decoration Accessibility:** Inline semantics cover links (`LinkClassification`) and inline code; decorations carry `DecorationA11yPolicy::{Hidden, Described { hint }}`.

## Alternatives Considered

- **Persisting live toggle open/closed state via `DocumentOp`:** Rejected because `ReadOnly` mode forbids document mutations (`CMD-READ-ONLY`) and UI disclosure clicks should not pollute undo history.
- **Emitting Web-specific `aria-*` strings in `BlockNode`:** Rejected because it leaks HTML/DOM naming into native iOS, Android, and Flutter adapters.

## Consequences

- **Positive:** Single assistive-technology truth across all 5 target platforms; clean `ReadOnly` disclosure UX.
- **Negative:** Live VoiceOver, TalkBack, and NVDA screen-reader behavior still requires human/device verification in Phases 06–08 (`R-14`).
- **Trade-offs:** Deliberately omits verbose screen-reader announcements for purely typographic emphasis (`bold`/`italic`) to avoid assistive-technology speech clutter.

## When to Revisit

When WAI-ARIA 1.3 or mobile accessibility SDKs standardize collaborative comment/suggestion annotation roles.

## Related Decisions & Docs

- [ADR-E11: EditorMode ReadOnly Enforcement](../../phase-02/adr/ADR-E11-editor-mode-readonly-enforcement.md)
- [ADR-R08: Style Roles & Non-Style State Carriers](ADR-R08-style-roles-and-token-seed.md)
- [contracts/a11y/semantics.json](../../../../contracts/a11y/semantics.json)
