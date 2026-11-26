# Phase 0 — Normative Specification

Specifies the Phase 0 contract meta-schemas, error/invariant code registry rules, conformance runner protocol, shared toy model, and measurement methodology.

## 1. Contract Meta-Schemas (`contracts/schemas/v1/`)
All four meta-schemas pin JSON Schema Draft 2020-12 (`$schema`), declare `$id` under `https://ravz-sdk.dev/schemas/v1/`, and set `additionalProperties: false`:
- `vector.schema.json` — Conformance vector format (`id`, `contract_version`, `area`, `description`, `covers`, `input`, mutually exclusive `expected` / `expected_error`, `requires`, `tags`).
- `error-codes.schema.json` — Error/invariant registry (`contractVersion`, `errors[]` with unique `code`, `domain`, `phase`, optional `class`, `summary`, `since`, `status`, `replaced_by`).
- `tokens.schema.json` — Design token source (`prefix: "ravz"`, `modes: ["light", "dark", "high-contrast"]`, `primitives`, `semantics`).
- `contract-manifest.schema.json` — Tracks active contracts and generators for CI drift checks.

## 2. Error & Invariant Code Registry Rules
- Codes are public API; messages are not. Codes are never reused or renamed.
- Phase 0 boundary seed codes (`UPPER_SNAKE_CASE`): `INTERNAL_PANIC`, `INVALID_ARGUMENT`, `DISPOSED`, `LIMIT_EXCEEDED`, `UNSUPPORTED_VERSION`.
- Domain area reservations: `ID`/`STR`/`ORD`/`TXT`/`SER` (Phase 1), `TX`/`SEL`/`CMP`/`HIS`/`EXT` (Phase 2), `FFI`/`JSI`/`RND`/`INP`/`LAY`/`A11Y` (Phase 3), `EXT-REG`/`THM`/`API` (Phase 4), `PERF`/`STRESS`/`REL` (Phase 5).

## 3. Conformance Runner Protocol & Canonical Comparison
- Discover JSON vectors under `contracts/vectors/`, validate against `vector.schema.json`, check `covers` and `expected_error` against `contracts/errors/codes.json`.
- Compare JSON canonically: object key order ignored, array order exact, Unicode strings compared as exact scalar sequences, integers > `2^53 - 1` encoded as strings.
- Never silently skip vectors: emit explicit `skipped` count and `reason`. Exit non-zero on any failure.

## 4. Shared Toy Model (`spikes/toy-engine/`)
- Pure-`std`, `#![forbid(unsafe_code)]`, excluded from workspace (`exclude = ["spikes"]`).
- Ordered paragraph blocks (`id`, `text`, `bold` ranges), explicit `PositionUnit::{Utf8, Utf16}`, batched ops (`InsertText`, `DeleteRange`, `SplitBlock`, `SetBold`, `RepeatInsert`), explicit `dispose` (`DISPOSED`), and `catch_unwind` panic trap (`INTERNAL_PANIC`).

## 5. Measurement Method
- Release builds only (`opt-level = 3`, `lto = true`, `codegen-units = 1`).
- Discard explicit warm-up iterations; report `samples`, `min_ms`, `p50_ms`, `p95_ms`, `p99_ms`, `max_ms` alongside auto-captured OS, CPU, Node, rustc, and git commit metadata (`tests/perf/baselines/phase0-wasm-baseline.json`).
