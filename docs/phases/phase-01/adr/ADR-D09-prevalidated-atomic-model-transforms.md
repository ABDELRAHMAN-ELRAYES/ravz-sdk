# ADR-D09: Pre-Validated All-or-Nothing Document Transformations

- **Status:** Accepted
- **Phase:** Phase 01 (`crates/ravz-doc/src/transforms.rs`)

## Context

Partial mutation before discovering a cycle, depth violation, invalid UTF-8 split offset, or schema mismatch corrupts canonical document state and derived indexes.

## Decision

Every transformation on `Document` (`insert_block`, `remove_block`, `move_block`, `split_block`, `merge_blocks`, `change_block_type`, `update_properties`, `update_block_content`) validates all identity, parent, cycle, depth, UTF-8 boundary, and schema preconditions **before** mutating `blocks`, `children_index`, or `deleted_block_ids`.

## Consequences

- **Positive:** Any failed single-step transformation leaves `Document` bit-for-bit identical, verified across 1,050+ PRNG sequences.
- **Negative:** Multi-operation batches require a rollback journal, which Pillar 2 (`crates/ravz-doc/src/kernel`) builds directly atop these primitives.

## When to Revisit

Composed inside `RollbackJournal` in Part 2.
