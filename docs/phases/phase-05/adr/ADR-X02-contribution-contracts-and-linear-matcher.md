# ADR-X02: Bounded Contribution Contracts, Zero-Engine-Edit `StagedPlanSlot` & Pure-`std` Linear Input-Rule Matcher

**Purpose:** Define safe, bounded, cross-platform contracts for all 9 extension contribution points without external crates or upstream engine modifications (`§9`, `§16`).

- **Status:** Accepted (`2026-12-06`)
- **Owners:** `crates/ravz-extension/src/contributions/`, `crates/ravz-extension/src/registry.rs`
- **Related:** `SYS-ADR-001`, `ADR-E04`, `ADR-R06`

## Context
Extensions need custom blocks/inlines/marks, commands, keymaps, input rules, toolbar/menu/slash UI items, and custom block views. Allowing arbitrary backtracking regexes in input rules creates catastrophic ReDoS hangs during typing, while modifying `ravz-doc`, `ravz-editor`, or `ravz-render` internals for each extension feature would violate engine modularity.

## Decision
1. **Bounded Non-Turing-Complete `T1` Command Templates (`templates.rs`):** Declarative commands execute up to `16` typed steps (`insert_text`, `insert_block`, `change_block_type`, `update_properties`, `toggle_mark`, `insert_inline_atom`) with typed `$param` bindings, zero loops, and zero arbitrary expressions.
2. **Zero-Engine-Edit Commit Bridge (`StagedPlanSlot`):** `DeclarativeTemplateBridge` implements `ravz_editor::plugins::Extension`, staging validated `DocOp` sequences from `T1` templates, `T2` handler proposals, and input-rule matches so every mutation commits atomically through `EditorEngine::dispatch_command`—inheriting full undo/redo history, selection remapping, and IME guards with **zero lines changed** in `ravz-editor`, `ravz-render`, or `ravz-doc` core.
3. **Pure-`std` `O(W * N)` Input Rule Matcher (`input_rules.rs`):** Input rules evaluate at most `W = 64` trailing UTF-8 bytes before the caret using `block_prefix`, `inline_delimited`, or `linear`—a pure-`std` Thompson NFA supporting literals, `.`, `[...]`, `*`, `+`, `?`, and `$`, while rejecting stacked quantifiers `(a+)+`, groups, backreferences, and lookarounds at registration (`EXT-008`).
4. **Platform-Neutral Keymaps & Plain-Data UI Items:** Keymaps resolve `Mod` per platform (`apple` vs `standard`) and suppress matches during active IME composition. UI items expose pure accessible data (`label`, `accessibleName`, `group`, `order`, `enabled`, `active`, derived `shortcutHint`) with zero UI framework coupling.

## Alternatives Considered
- **Host-Engine RegExp (`js_sys::RegExp` / `NSRegularExpression`):** Rejected—violates pure-`std` determinism, diverges across engines, and permits catastrophic backtracking.
- **Adding `regex-automata` External Crate:** Prohibited by `SYS-ADR-001` (zero external dependencies).

## Consequences
- Adversarial `10 KB` non-matching text runs in `~505 µs` with guaranteed linear scaling.
- All 3 reference extensions (`acme.alert`, `acme.timestamp`, `acme.badge`) shipped with `0` engine modifications.

## When to Revisit
Extend `T1` template step variants additively only when a concrete extension cannot express a declarative document transformation through existing steps.
