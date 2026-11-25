# ADR-D10: Independent Naive Nested-Tree Oracle & Pure-`std` PRNG Shrinker

- **Status:** Accepted
- **Phase:** Phase 01 (`crates/ravz-conformance`)

## Context

Testing a normalized `HashMap` + fractional-indexing store solely with hand-written example tests can miss subtle edge cases in sibling rebalancing, reparenting deletes, or subtree moves—and external property-testing crates (`proptest`, `quickcheck`) are forbidden by `SYS-ADR-001`.

## Decision

Build `ravz-conformance` in pure Rust `std` containing:
1. `Prng` (SplitMix64 + XorShift64*) and a delta-debugging counterexample shrinker (`shrink_sequence`).
2. `NaiveTreeOracle` (`Vec<NaiveNode>` recursive tree with zero `HashMap` and zero `PositionKey`) checked step-by-step against `Document` across 1,050+ random valid and invalid operation sequences.

## Consequences

- **Positive:** Differential verification catches any divergence in ordering, containment, content splitting/merging, or error rollback without external crates.
- **Negative:** Oracle must mirror any new structural operation added to `Document`.

## When to Revisit

Extend `ravz-conformance` with `MockClock`, a full-clone transaction oracle, and a linear `PositionMap` oracle in Part 2.
