# ADR-D03: Injected `IdGenerator` Port with Reserved `BlockId(0)` & Non-Reuse Guard

- **Status:** Accepted
- **Phase:** Phase 01 (`crates/ravz-doc/src/ids.rs`)

## Context

Without `uuid` or `rand` crates, tests need 100% reproducible sequential IDs while production runtimes need collision-resistant 128-bit IDs, and UI/history layers must never confuse deleted blocks with newly created ones.

## Decision

Define the `IdGenerator` trait port (with `SeededIdGenerator` in `document-model` and `DeterministicIdGenerator` in `test-kit`), reserve `0` (`ID-ZERO-RESERVED`), represent the root container via `ParentId::Root`, and track retired IDs in `Document::deleted_block_ids` (`ID-DUPLICATE-BLOCK`).

## Consequences

- **Positive:** Compile-time separation between `ParentId::Root` and `BlockId`, reproducible test fixtures, and guaranteed non-reuse of deleted IDs.
- **Negative:** `deleted_block_ids` grows proportionally to deleted blocks within a document lifecycle.

## When to Revisit

When introducing cross-device distributed ID minting conventions.
