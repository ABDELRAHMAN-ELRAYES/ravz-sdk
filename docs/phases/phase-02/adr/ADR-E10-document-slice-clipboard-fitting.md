# ADR-E10: `DocumentSlice` Clipboard Model & Fitting Policy

- **Status:** Accepted
- **Phase:** Phase 02 (`crates/ravz-editor/src/slice.rs`)

## Context

Pasting structured multi-block content cannot reuse foreign `BlockId`s (`ID-DUPLICATE-BLOCK`), bypass `BlockRegistry` / `TXT-UNSAFE-URL` checks, or allow unbounded paste bombs.

## Decision

Represent structured paste payloads as ID-less `DocumentSlice` trees bounded by `MAX_PASTE_BLOCKS = 5,000` and `MAX_SLICE_DEPTH = 16`. Validate all schemas, properties, and URLs upfront, mint fresh `BlockId`s via `IdGenerator`, merge single-block compatible text inline, and fit multi-block slices into the target parent inside one atomic transaction.

## Consequences

- **Positive:** Hostile or incompatible clipboard slices fail atomically before mutating `Document`.
- **Negative:** Platform clipboard HTML/Markdown adapters (Part 3+) must parse into `DocumentSlice`.

## When to Revisit

When adding HTML/Markdown clipboard converters in Part 3+.
