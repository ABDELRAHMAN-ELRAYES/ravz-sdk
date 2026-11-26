# ADR-D11: Pure-`std` SHA-256 Fingerprints, `DocumentSnapshot`, `LoadMode::Recovering`, and `DocumentStorage` Port

- **Status:** Accepted
- **Date:** 2026-11-26
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 01 — `crates/ravz-doc/src/serialize/fingerprint.rs`, `crates/ravz-doc/src/model/snapshot.rs`, `crates/ravz-doc/src/invariants/recover.rs`, `crates/ravz-doc/src/storage_port.rs`

## Context

Production hosts embedding `ravz-doc` need four capabilities beyond basic CRUD and strict JSON codecs:
1. **Tamper-Evident Fingerprints:** Verify stored snapshots without depending on external crypto crates (`sha2` is forbidden by `SYS-ADR-001`).
2. **Thread-Safe Read Snapshots:** Allow background indexing, export, or hashing on worker threads without blocking or mutating the live `Document`.
3. **Conservative Recovery Without Silent Text Loss:** Load partially damaged host payloads (orphaned blocks, parent cycles, bad keys, zero/duplicate IDs) without discarding user text.
4. **Storage-Agnostic Persistence Contract:** Provide a clean, deterministic snapshot + operation-log replay port without embedding SQLite, IndexedDB, or async runtimes inside `ravz-doc` (`SYS-ADR-002`).

## Decision

1. **Content Fingerprinting (`serialize/fingerprint.rs`):** Implement pure-`std` FIPS 180-4 SHA-256 (`Fingerprint`, `sha256_bytes`, `sha256_hex`, `compute_document_fingerprint`, `verify_document_fingerprint`) computed over canonical `encode_document` UTF-8 bytes. Mismatches return `SER-MALFORMED-JSON`.
2. **Immutable Snapshots (`model/snapshot.rs`):** `DocumentSnapshot` wraps `Arc<Document>` with compile-time `Send + Sync` assertions and read-only accessors (`capture`, `id`, `schema_version`, `metadata`, `block`, `children_of`, `traverse_preorder`, `block_count`, `fingerprint`, `as_document`).
3. **Conservative Recovery (`invariants/recover.rs`):** `decode_document_with_mode(json, registry, limits, LoadMode::{Strict, Recovering})` repairs orphans, disallowed parent-child links, cycles, and depth `> 32` by re-attaching to `ParentId::Root`, regenerates invalid/duplicate `PositionKey`s via `PositionKey::rebalance_keys`, quarantines unrecoverable IDs in `RecoveryReport::quarantined` with extracted plain text (content conservation), rebuilds `ChildrenIndex`, and validates via `validate_document`.
4. **Synchronous Persistence Port (`storage_port.rs`):** Define `DocumentStorage` (`load`, `append_ops`, `write_snapshot`) with optimistic concurrency (`StorageVersion` -> `StorageError::Conflict`) and deterministic `rebuild_document(stored, registry, id_gen)` replaying `SnapshotRecord` + `OpRecord`s via `TransactionExecutor::execute`.

## Alternatives Considered

- **Non-cryptographic hash (FNV-1a / SipHash) for fingerprints:** Rejected because SipHash is randomly seeded in `std` (non-deterministic across processes) and 64-bit hashes are weak for tamper detection and cross-language verification.
- **Silent drop of invalid blocks during recovery:** Rejected because silent text loss violates Ravz's core guarantee ("never lose what you cannot model").
- **Async `Future`-based `DocumentStorage` trait:** Rejected because async traits complicate WASM/C-ABI FFI and force executor coupling into a pure-`std` synchronous core.

## Consequences

- **Positive:** Zero external dependencies, NIST-verified deterministic SHA-256 fingerprints, safe cross-thread `DocumentSnapshot` reads, idempotent recovery with preserved text, and byte-identical snapshot + op-log replay.
- **Negative:** Whole-document SHA-256 hashes the full canonical JSON (`~40 ms` at 50k blocks) rather than incremental block subtrees, and `DocumentSnapshot::capture` clones the `Document` once per capture.
- **Trade-offs:** Keeps `crates/ravz-doc` simple, synchronous, and 100% pure-`std` at the cost of snapshot-boundary rather than per-keystroke fingerprinting.

## When to Revisit

If incremental Merkle per-block hashing or async persistence adapters are needed for large-document sync engines in future host layers.

## Related Decisions & Docs

- [SYS-ADR-001](../../../adr/SYS-ADR-001-pure-rust-std-zero-external-deps.md)
- [SYS-ADR-002](../../../adr/SYS-ADR-002-sdk-scope-excludes-persistence-auth-sync.md)
- [ADR-D06: Iterative JSON Codec](ADR-D06-bounds-checked-iterative-json-codec.md)
- [Phase 01 Operations & Testing](../operations-and-testing.md) | [Verification Report](../verification-report.md)
