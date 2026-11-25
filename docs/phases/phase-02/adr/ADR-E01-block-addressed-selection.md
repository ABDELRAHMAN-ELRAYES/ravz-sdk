# ADR-E01: Block-Addressed `TextPosition(BlockId, usize)` Selection

- **Status:** Accepted
- **Phase:** Phase 02 (`crates/ravz-doc/src/kernel`, `crates/ravz-editor`)

## Context

Global tree-flattened integer offsets shift on every preceding edit, break under virtualized/partially mounted mobile block views, and couple selection coordinates to tree traversal.

## Decision

Represent every text coordinate as `TextPosition { block_id: BlockId, offset: usize }` (canonical UTF-8 byte offset inside that block), translated to/from UTF-16 code units at platform boundaries via Pillar 1's converters.

## Consequences

- **Positive:** Moving or reordering blocks never invalidates selection offsets inside unaffected blocks; React Native / native views bind directly per `BlockId`.
- **Negative:** Cross-block ranges must order endpoints via document pre-order traversal (`ordered_range_endpoints`).

## When to Revisit

Never without redesigning partial mounting and FFI.
