# SYS-ADR-001: Pure-Rust `std` Shared Core with Zero External Dependencies

- **Status:** Accepted
- **Scope:** System-Wide (`crates/*`, `bindings/ffi`)

## Context

`ravz-sdk` is embedded into commercial mobile and cross-platform applications across React Native, Android, iOS, and Flutter. Pulling third-party Rust crates (`serde`, `uuid`, `rand`, `thiserror`, rich-text/CRDT libraries) introduces transitive supply-chain risk, license auditing burden, larger mobile binaries (`.apk` / `.ipa`), slower clean builds, and mismatched text/ordering semantics.

## Decision

Build every crate in `crates/*` exclusively on the **Rust standard library (`std`)** with **zero external crates**. Enforce this rule in CI via `tools/arch-check/verify-zero-deps.sh` inspecting both `Cargo.toml` and `Cargo.lock`.

## Consequences

- **Positive:** Zero supply-chain advisories, minimal binary footprint, deterministic builds, and 100% ownership over fractional ordering, UTF-8 ↔ UTF-16 offset rules, error codes, and bounded JSON parsing.
- **Negative / Mitigated:** Core primitives (fractional keys, UAX #29 grapheme scanner, JSON codec, PRNG property runner) must be engineered in-house and verified against independent naive oracles and conformance vectors.

## When to Revisit

Only if a future platform security or cryptographic requirement proves strictly infeasible in Rust `std` plus host-injected traits.
