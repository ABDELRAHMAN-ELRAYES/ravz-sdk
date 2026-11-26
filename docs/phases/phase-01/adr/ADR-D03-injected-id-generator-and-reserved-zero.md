# ADR-D03: Injected `IdGenerator` Port with Reserved `BlockId(0)` & Non-Reuse Guard

- **Status:** Accepted
- **Date:** 2026-11-26
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 01 — `crates/ravz-doc/src/model/ids.rs`, `crates/ravz-doc/src/model/document/`

## Context

`SYS-ADR-001` forbids external crates (`uuid`, `rand`) and ambient OS entropy inside `crates/ravz-doc`. Meanwhile, conformance vectors and differential oracle tests require 100% deterministic, reproducible IDs, while production host applications need collision-resistant 128-bit identifiers. Additionally, UI renderers, selections, and undo/redo stacks break if a newly inserted block ever reuses the `BlockId` of a previously deleted block.

## Decision

1. **Injected `IdGenerator` Trait Port:** All ID-minting APIs accept `&mut dyn IdGenerator`. `crates/ravz-doc` ships `SeededIdGenerator::new(seed_hi, seed_lo)` (pure-`std` deterministic 128-bit generator), and `crates/ravz-conformance` provides `DeterministicIdGenerator`.
2. **Reserved Zero Sentinel (`ID-ZERO-RESERVED`):** `DocumentId(0)` and `BlockId(0)` are rejected at construction (`BlockId::new(0)`) and JSON decode. Wire format is 32 lowercase hex characters (`ID-INVALID-FORMAT` on malformed strings).
3. **Typed `ParentId`:** `ParentId::Root` (`null` in JSON) is distinct at compile time from `ParentId::Block(BlockId)`, eliminating sentinel `"root"` string ambiguity.
4. **Non-Reuse Tombstone Set (`ID-DUPLICATE-BLOCK`):** Deleted `BlockId`s are recorded in `Document::deleted_block_ids` (serialized as `deletedBlockIds`) and rejected on any subsequent insert (except atomic kernel rollback / history undo unretire).

## Alternatives Considered

- **Global thread-local RNG / `SystemTime` UUID generator:** Rejected because it violates pure deterministic core isolation (`AGENTS.md` Law 3) and makes test runs non-reproducible.
- **String-typed IDs with `"root"` sentinel:** Rejected because string comparison/hashing is slower, invites case/whitespace bugs, and conflates root with block IDs.
- **Allowing deleted ID reuse:** Rejected because React/React Native list keys, selection anchors, and inverse operations rely on identity monotonicity.

## Consequences

- **Positive:** 100% deterministic tests and conformance replays, compile-time distinction between root and block parents, and guaranteed identity stability across a document's lifecycle.
- **Negative:** Callers must thread `&mut dyn IdGenerator` into mutating APIs, and `deleted_block_ids` grows linearly with total deletions in a document.
- **Trade-offs:** Explicit dependency injection adds one parameter to creation/transform calls in exchange for strict determinism and zero OS coupling.

## When to Revisit

When introducing multi-device distributed ID minting conventions or tombstone compaction policies for very long-lived documents.

## Related Decisions & Docs

- [SYS-ADR-001](../../../adr/SYS-ADR-001-pure-rust-std-zero-external-deps.md)
- [ADR-D01: Normalized Block Store](ADR-D01-normalized-block-store-and-derived-index.md)
- [Phase 01 Specification](../specification.md)
