# ADR-E08: Bounded `Extension` Normalizers (`MAX_NORMALIZE_PASSES = 4`)

- **Status:** Accepted
- **Phase:** Phase 02 (`crates/ravz-editor/src/plugins`, `crates/ravz-doc/src/kernel`)

## Context

Allowing extensions to react to transactions via normalization hooks risks infinite mutation loops if two rules trigger each other endlessly.

## Decision

Execute extension `normalize_transaction` hooks inside the active `RollbackJournal` loop, strictly bounded by `MAX_NORMALIZE_PASSES = 4`. If pass 5 still emits operations, abort, replay `RollbackJournal`, and return `EXT-NORMALIZE-LOOP`.

## Consequences

- **Positive:** Extension invariants converge atomically or roll back cleanly with zero corrupted state.
- **Negative:** Multi-step normalizers must stabilize within 4 passes.

## When to Revisit

Only if complex extension compositions require raising the pass ceiling.
