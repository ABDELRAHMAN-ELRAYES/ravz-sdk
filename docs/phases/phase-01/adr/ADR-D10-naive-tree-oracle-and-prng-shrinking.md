# ADR-D10: Independent Naive Nested-Tree Oracle & Pure-`std` PRNG Shrinker

- **Status:** Accepted
- **Date:** 2026-11-01
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 01 — `crates/ravz-conformance/src/{oracles.rs, prng.rs, conformance.rs}`

## Context

Hand-written unit tests alone can miss subtle interactions between fractional key rebalancing, reparenting deletes, deep subtree moves, rich-text normalization, and error rollback. Differential model-based testing against a trivially correct independent oracle catches entire classes of state-machine bugs—yet external property-testing crates (`proptest`, `quickcheck`) are forbidden by `SYS-ADR-001`.

## Decision

Build `crates/ravz-conformance` (dev-only, pure Rust `std`) containing:
1. **Deterministic PRNG & Shrinker (`prng.rs`):** `SplitMix64` / `XorShift64Star` generator paired with a delta-debugging sequence shrinker (`shrink_sequence`) that minimizes failing operation sequences to the smallest reproducible counterexample.
2. **Independent `NaiveTreeOracle` (`oracles.rs`):** A simple recursive `Vec<NaiveNode>` tree with **zero `HashMap`** and **zero `PositionKey`** executed step-by-step alongside `Document` across **1,050 seeded PRNG runs** of mixed valid and invalid operations, asserting identical tree structure, text, error/success parity, and canonical JSON round-trip.
3. **Language-Neutral Vector Runner (`conformance.rs`):** Executes JSON conformance vectors under `contracts/vectors/` so future bindings can run the exact same assertions.

## Alternatives Considered

- **`proptest` or `quickcheck` crates:** Rejected because `SYS-ADR-001` prohibits all external crates even in dev-dependencies.
- **Unit tests + snapshots only:** Rejected because fixed examples cannot explore combinatorial sequences of interleaved inserts, moves, rebalances, splits, merges, and failed operations.

## Consequences

- **Positive:** High-confidence differential verification of ordering, containment, rich-text editing, and rollback atomicity in ~1.2 seconds with zero external dependencies and reproducible seeds.
- **Negative:** Every new structural operation added to `Document` must also be mirrored in `NaiveTreeOracle`.
- **Trade-offs:** Small oracle maintenance effort pays back immediately whenever refactoring `Document` or `PositionKey`.

## When to Revisit

Extended in Phase 2 with `FullCloneTxOracle` and `MarkerPositionOracle`; revisit if nightly `cargo-fuzz` CI jobs are added alongside the pure-`std` PRNG suite.

## Related Decisions & Docs

- [SYS-ADR-001](../../../adr/SYS-ADR-001-pure-rust-std-zero-external-deps.md)
- [SYS-ADR-005](../../../adr/SYS-ADR-005-language-neutral-contracts-and-conformance.md)
- [Phase 01 Operations & Testing](../operations-and-testing.md)
