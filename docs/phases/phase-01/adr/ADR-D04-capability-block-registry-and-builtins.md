# ADR-D04: Capability-Based `BlockRegistry` & 12 Built-In Block Definitions

- **Status:** Accepted
- **Phase:** Phase 01 (`crates/ravz-doc/src/registry.rs`)

## Context

Blocks vary widely in inline text support (`RichText`, `PlainText`, `None`), child containment (`Disallowed`, `OnlyTypes`, `AnyRegistered`), and typed properties. Hardcoding an enum prevents host-defined custom blocks in Parts 2 and 4.

## Decision

Model block schemas declaratively and behaviorally via `BlockDefinition` + `PropertyValidator` inside `BlockRegistry`, pre-registering all 12 built-in block types (`paragraph`, `heading`, `bullet_list_item`, `numbered_list_item`, `todo_item`, `quote`, `callout`, `toggle`, `divider`, `image`, `file`, `code`) and verifying 1-to-1 parity with `contracts/schemas/v1/document/builtin-blocks.json`.

## Consequences

- **Positive:** Uniform runtime validation across built-in and custom developer blocks (`SCH-*`).
- **Negative:** Property maps require runtime validation rather than static per-variant Rust structs.

## When to Revisit

When adding new core built-in block categories (e.g., tables).
