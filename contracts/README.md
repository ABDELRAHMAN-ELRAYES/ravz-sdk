# Ravz SDK Contracts

Single source of truth for language-neutral schemas, error/invariant codes, design tokens, and cross-platform conformance vectors.

## Authority Rule
- **Rust core (`crates/ravz-doc`, `crates/ravz-editor`, `bindings/ffi`) is authoritative** for all runtime engine structures, invariants, and wire payloads.
- **Phase 0 meta-schemas (`contracts/schemas/v1/*.schema.json`)** specify contract file formats and are validated in CI (`tools/contracts-check/verify-contracts.mjs`).
- **Generated files (`@generated` header with SHA-256 input hash)** are never edited by hand. CI regenerates all targets and fails on any diff.

## Version Vocabulary (ADR S06)
Never write an unqualified "version". Use these exact terms:

| Term | Meaning | Owner |
| --- | --- | --- |
| **Contract version** | Version of a contract set (schemas, vectors, tokens, error codes) | `contracts/` |
| **Document schema version** | Version of persisted canonical document format | `crates/ravz-doc` |
| **Protocol version** | Version of FFI/WASM host-core wire protocol (`ffiAbiVersion`) | `bindings/ffi` |
| **SDK version** | Semver of released SDK packages (`@ravz-sdk/*`) | Release process |
| **Local revision** | Monotonic change counter within one editor instance | `crates/ravz-editor` |
| **Storage version** | Host storage concurrency token (out of SDK scope) | Host application |

## Compatibility Rules
- **Additive (non-breaking):** adding new optional fields, new error codes, new tokens, or new conformance vectors.
- **Breaking:** renaming/removing error codes, changing existing error semantics, removing required schema fields, or changing canonical wire encoding. Requires major contract version bump + ADR.

## Conformance Runner Protocol
1. Discover vector JSON files under `contracts/vectors/`.
2. Validate every vector against `contracts/schemas/v1/vector.schema.json` and check every `covers`/`expected_error` code exists in `contracts/errors/codes.json`.
3. Filter by declared target `requires` capabilities; any skipped vector must emit an explicit `reason`. Unexpected skips fail the suite.
4. Execute `(area, input)` against the real target (never a mock) and compare `actual` canonically (key-order-independent objects, ordered arrays, exact Unicode scalar strings; large integers > `2^53 - 1` encoded as strings).
5. Emit JSON report (`runner`, `target`, `environment`, `summary`, `results[]`) and exit non-zero on any failure.
