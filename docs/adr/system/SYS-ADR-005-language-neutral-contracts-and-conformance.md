# SYS-ADR-005: Language-Neutral Contracts and Cross-Platform Conformance Vectors

- **Status:** Accepted
- **Scope:** System-Wide (`contracts/schemas/`, `tests/conformance/`)

## Context

Supporting React Native (TypeScript/C++), Android (Kotlin), iOS (Swift), and Flutter (Dart) over a shared Rust core requires a single language-neutral contract for wire envelopes, error codes, and Unicode offset parity.

## Decision

Maintain normative JSON Schemas in `contracts/schemas/` and executable JSON conformance vectors in `contracts/vectors/`, verified continuously in CI (`make conformance`) and checked for 1-to-1 registry parity (`tools/arch-check/`).

## Consequences

- **Positive:** Eliminates silent drift between Rust code, documentation, and downstream platform bindings.
- **Negative:** Schema changes must update `contracts/schemas/` and conformance vectors in lockstep.

## When to Revisit

When adding binary FFI or snapshot wire formats in Parts 3–5.
