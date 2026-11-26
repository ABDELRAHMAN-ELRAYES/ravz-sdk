# Phase 1 — Document Engine Verification Report

Recorded on `2026-11-26` (Linux x86_64 host, `rustc 1.100.0`, pure-`std`, zero external dependencies).

## 1. Architecture Alignment Note (Sub-phase 1.0 Audit)
Per `AGENTS.md` and `SYS-ADR-001`, `crates/ravz-doc` remains a single zero-external-dependency pure-`std` crate (`ravz-base` primitives—`TxId`, `ContractVersion`, `DocumentSchemaVersion`, generated `Code`/`ALL_CODES`, `Diagnostic`, `Limits`, `Meter`, `CancellationHook`, and `Utf8Offset`/`ScalarOffset`/`Utf16Offset`—live in `crates/ravz-doc/src/base/` so `tools/arch-check/verify-architecture.sh` preserves the strict 0-crate-dependency DAG).

## 2. Production-Grade Capabilities Verified
| Capability | Module / Artifact | Verification |
| --- | --- | --- |
| `ravz-base` Primitives & Generated Codes | `crates/ravz-doc/src/base/`, `tools/contracts-check/gen-error-codes-rs.mjs` | `TxId`, `ContractVersion`, `DocumentSchemaVersion`, `Code`/`ALL_CODES` drift check, `Diagnostic` |
| Explicit Unicode Units & NUL Policy | `crates/ravz-doc/src/base/unicode_units.rs`, `richtext/` | `UNICODE_DATA_VERSION = "15.1.0"`, differential scalar/UTF-8/UTF-16 oracle, `TXT-NUL-BYTE` rejection |
| `Limits` Hard Ceilings, `Meter` & Cooperative Cancellation | `crates/ravz-doc/src/base/limits.rs`, `serialize/decoder.rs`, `invariants/check.rs`, `migrate/mod.rs` | Ceiling validation, byte/block/op/extension metering, pre- and mid-run `SER-CANCELLED` with zero partial state |
| Forward-Compatible `extras`, `requiredExtensions` & Opaque Blocks | `model/document/`, `serialize/{encoder,decoder}.rs`, `ops/transforms/` | Lossless unknown-field round-trip, `SER-UNSUPPORTED-EXTENSION`, `PreserveInert` move/delete/restore vs `SCH-OPAQUE-BLOCK-EDIT` |
| Schema Self-Validation & Ordering Convenience API | `schema/mod.rs`, `ordering/key.rs` | `register_custom` namespace checks, `validate_schema` (`SCH-INVALID-SCHEMA`), `first`/`before`/`after`, 250-op list oracle |
| `ChangeSet` `TextEditDescriptor` & Fault-Injection Unwind Rollback | `kernel/changeset.rs`, `kernel/executor/` | Per-block UTF-8 edit replay parity + mid-transaction panic `catch_unwind` rollback (`TX-ATOMIC-ROLLBACK`) |
| Multi-Violation `check_integrity` & Incremental Parity | `invariants/check.rs` | Iterative multi-diagnostic report, `max_diagnostics` truncation, PRNG parity with `validate_targeted` |
| Chained `MigrationPipeline` (`v0 -> v1`) | `migrate/mod.rs` | `v0 -> v1` upgrade + idempotence, `MIG-PRECONDITION-FAILED` on missing precondition or stuck version, `v99` refusal |
| Pure-`std` SHA-256 `Fingerprint` & `Send + Sync` `DocumentSnapshot` | `serialize/fingerprint.rs`, `model/snapshot.rs` | NIST vectors, tamper rejection, cross-thread snapshot isolation |
| Conservative Recovery & Pure Persistence Port | `invariants/recover.rs`, `storage_port.rs` | `LoadMode::Recovering` quarantine conservation + idempotence; `DocumentStorage` optimistic concurrency + replay parity |
| Vector Provenance & Benchmark Comparison Tools | `tools/vectors/verify-vectors.mjs`, `tools/bench-compare/compare.mjs` | Non-circular provenance check (`implementation-output` forbidden), guarded `--regenerate`, baseline delta check |

## 3. Not Executed / Blocked on Host
- **Coverage-guided fuzzing (`cargo-fuzz`):** Not executed locally (requires Rust nightly + `cargo-fuzz`; deterministic hostile corpus `tests/security/hostile-inputs/corpus.json` + 1,050-seed PRNG property tests executed instead).
- **32-bit target test execution:** Local Arch Linux `rustc 1.100.0` mismatches pre-cached `.cache/rust-wasm-sysroot` (`1.99.0`, `E0514`); `.github/workflows/ci-conformance.yml` provisions `targets: wasm32-unknown-unknown` for clean CI WASM verification.
