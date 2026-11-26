# Phase 1 — Document Engine Verification Report

Recorded on `2026-11-26` (Linux x86_64 host, `rustc 1.100.0`, pure-`std`, zero external dependencies).

## 1. Architecture Alignment Note (Sub-phase 1.0 Audit)
Per `AGENTS.md` and `SYS-ADR-001`, `crates/ravz-doc` remains a single zero-external-dependency pure-`std` crate (with `ravz-base` primitives—IDs, errors, limits, Unicode units—co-located inside `crates/ravz-doc` so `tools/arch-check/verify-architecture.sh` inward DAG stays unbroken).

## 2. Production-Grade Hardening Added & Verified
| Capability | Module / Artifact | Verification |
| --- | --- | --- |
| Pure-`std` SHA-256 `Fingerprint` | `crates/ravz-doc/src/serialize/fingerprint.rs` | NIST vectors + canonical determinism + tamper rejection |
| Immutable `Send + Sync` `DocumentSnapshot` | `crates/ravz-doc/src/model/snapshot.rs` | Compile-time `Send + Sync` assert + cross-thread read under live mutation |
| Conservative Recovery (`LoadMode::Recovering`) | `crates/ravz-doc/src/invariants/recover.rs` | Orphans, cycles, bad keys repaired; zero-ID quarantined with text conservation + idempotence |
| Pure Persistence Port (`DocumentStorage` + `rebuild_document`) | `crates/ravz-doc/src/storage_port.rs` | `InMemoryDocumentStorage` test proving conflict detection, `tx_id` idempotency & byte-identical replay |
| BOM Rejection + Iterative `Drop` for `JsonValue` | `crates/ravz-doc/src/serialize/json_parser.rs` | Hostile corpus BOM rejection + 1,000-deep drop on 256 KiB stack |
| Hostile-Input Security Corpus | `tests/security/hostile-inputs/corpus.json` | 6 hostile cases verified with exact error codes, 0 panics |
| Generated Invariants Catalog | `docs/invariants.md` | Deterministic generation from `contracts/errors/codes.json` |

## 3. Not Executed / Blocked on Host
- **Coverage-guided fuzzing (`cargo-fuzz`):** Not executed (requires Rust nightly + `cargo-fuzz` crate; hostile corpus + 1,050-seed PRNG property tests executed instead).
- **32-bit target test execution:** Native 32-bit Rust target not installed on host; `wasm32-unknown-unknown` rebuild currently blocked by stale `.cache/rust-wasm-sysroot` (`1.99.0`) vs upgraded Arch `rustc 1.100.0` (`E0514`).
