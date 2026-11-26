# ADR-D04: Capability-Based `BlockRegistry` & 12 Built-In Block Definitions

- **Status:** Accepted
- **Date:** 2026-11-26
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 01 — `crates/ravz-doc/src/schema/`, `contracts/schemas/v1/document/builtin-blocks.json`

## Context

Block types differ across three orthogonal axes: text support (`RichText`, `PlainText`, or `None`), child containment (`Disallowed`, `OnlyTypes`, or `AnyRegistered`), and typed block properties (e.g., heading `level: 1..=3`, todo `checked: bool`, image `alt` + `asset_id`/`uri`). Encoding built-in blocks as a closed Rust `enum` would prevent host developers from registering custom block types in Phases 2 and 4 without forking the core engine.

## Decision

1. **Capability-Driven Registry:** Represent block schemas via `BlockDefinition` (`type_id: BlockTypeId`, `text_capability: TextCapability`, `child_constraint: ChildConstraint`, `validator: Box<dyn PropertyValidator>`) stored in `BlockRegistry`.
2. **12 Core Built-Ins (`core.*`):** `BlockRegistry::with_builtins()` registers `core.paragraph`, `core.heading`, `core.bullet_list_item`, `core.numbered_list_item`, `core.todo_item`, `core.quote`, `core.callout`, `core.toggle`, `core.divider`, `core.image`, `core.file`, and `core.code`.
3. **Contract Parity Gate:** `tools/arch-check/tests/spec_parity.rs` (`builtin_blocks_json_matches_block_registry_one_to_one`) asserts 1-to-1 parity between `BlockRegistry::with_builtins()` and `contracts/schemas/v1/document/builtin-blocks.json`.
4. **Error Enforcement (`SCH-*`):** Schema violations fail deterministically with `SCH-UNKNOWN-BLOCK-TYPE`, `SCH-CHILDREN-DISALLOWED`, `SCH-INVALID-CHILD-TYPE`, `SCH-INVALID-PROPERTY`, `SCH-TEXT-CAPABILITY`, or `SCH-CONVERSION-DISALLOWED`.

## Alternatives Considered

- **Closed Rust `enum BlockKind` with per-variant structs:** Rejected because custom host-defined blocks (Phase 4 extensions) would be impossible without wrapper hacks or core forks.
- **Unvalidated free-form JSON property bags:** Rejected because invalid `heading.level = 99` or missing `image.alt` would silently corrupt documents and crash platform renderers.

## Consequences

- **Positive:** Uniform validation pipeline for both built-in and custom developer blocks, single source of truth checked against JSON contracts, and clean extensibility.
- **Negative:** Property maps (`BTreeMap<String, PropertyValue>`) are validated at runtime rather than statically typed per block variant.
- **Trade-offs:** Trades minor runtime property lookup overhead for open-world extensibility and language-neutral contract parity.

## When to Revisit

When adding new core built-in block categories (such as tables or columns) or schema-level property migration hooks.

## Related Decisions & Docs

- [SYS-ADR-005](../../../adr/SYS-ADR-005-language-neutral-contracts-and-conformance.md)
- [ADR-D07: URL Allowlist & Media Refs](ADR-D07-url-allowlist-and-host-media-refs.md)
- [Phase 01 Specification](../specification.md)
