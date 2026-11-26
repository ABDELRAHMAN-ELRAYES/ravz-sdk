# Phase 01 — Operations, Resource Limits & Testing

## 1. Recovery, Integrity & Failure Classification Runbook

### 1.1 Strict vs. Recovering Load Modes

- **Default (`LoadMode::Strict` via `decode_document`):** Fails fast on any syntactic, limit, version, ID, structural, schema, or rich-text violation. Use this for trusted internal tests, CI gates, and contract validation.
- **Conservative Recovery (`LoadMode::Recovering` via `decode_document_with_mode`):** Use when loading potentially damaged host payloads where preserving user text is paramount:
  - **Content Conservation:** Blocks with zero, malformed, or duplicate `BlockId`s are placed in `RecoveryReport::quarantined` with their extracted plain-text scalars so host UIs can surface or salvage the text without silent loss.
  - **Deterministic Structural Repair:** Orphaned blocks, disallowed parent-child pairs, ancestor cycles, and blocks deeper than `MAX_NESTING_DEPTH` (`32`) are re-attached to `ParentId::Root`. Invalid or duplicate sibling `PositionKey`s are regenerated via `PositionKey::rebalance_keys`.
  - **Post-Recovery Guarantee:** The returned `RecoveryReport::document` has its `ChildrenIndex` rebuilt and passes `validate_document(registry)` before returning. Re-encoding and re-loading a recovered document is idempotent.

### 1.2 Integrity Verification & Persistence Replay

- **Tamper-Evident Fingerprints:** Call `compute_document_fingerprint(&doc)` on save and `verify_document_fingerprint(&doc, expected_hex)` on load. Mismatches fail with `SER-MALFORMED-JSON`.
- **Optimistic Concurrency on `DocumentStorage`:** Host storage implementations compare `expected: Option<&StorageVersion>` on `append_ops` and `write_snapshot`, returning `StorageError::Conflict { expected, actual }` on concurrent writers.
- **Deterministic Replay:** `rebuild_document(stored, registry, id_gen)` decodes `SnapshotRecord` and replays `pending_ops` in order via `TransactionExecutor::execute`. Failed replay aborts with `DocumentError::MalformedJson` rather than returning a partially applied state.

### Diagram 1 — Error Handling & Recovery Classification

```mermaid
flowchart TD
    In["Incoming Document Input or Operation"] --> Kind{"Failure Source?"}

    Kind -->|"UTF-8 BOM, Malformed JSON, Dup Key, Surrogate"| RejectSer["Fail Fast: SER-MALFORMED-JSON (Iterative Drop safe)"]
    Kind -->|"Payload, Depth, Block, or Text Limit Exceeded"| RejectLim["Fail Fast: SER-LIMIT-EXCEEDED (Bounded heap-stack parser)"]
    Kind -->|"Unsafe URL or Invalid UTF-8 / UTF-16 / Grapheme"| RejectTxt["Fail Fast: TXT-* (Zero mutation applied)"]
    Kind -->|"Zero, Duplicate, or Malformed BlockId"| ModeId{"LoadMode?"}
    ModeId -->|"Strict"| RejectId["Fail Fast: ID-ZERO-RESERVED, ID-DUPLICATE-BLOCK, ID-INVALID-FORMAT"]
    ModeId -->|"Recovering"| Quar["Quarantine Block in RecoveryReport (Preserve plain text)"]
    Kind -->|"Orphan, Cycle, Depth > 32, or Bad PositionKey"| ModeStr{"LoadMode?"}
    ModeStr -->|"Strict"| RejectStr["Fail Fast: STR-* or ORD-INVALID-KEY"]
    ModeStr -->|"Recovering"| Repair["Re-attach to Root, Rebalance Keys, Rebuild Index, Validate"]
    Kind -->|"Multi-Op Transaction Failure"| Rollback["Reverse Rollback Journal (Document and SHA-256 unchanged)"]
    Kind -->|"Fingerprint Mismatch"| Tamper["Reject: SER-MALFORMED-JSON (Host triggers backup or recovery)"]
    Kind -->|"Stale StorageVersion"| Conflict["Return StorageError Conflict (Host reloads and retries)"]
```

---

## 2. Security Boundaries & Resource Limits

| Limit / Constant | Default Value | Enforced In | Error Code on Violation |
| --- | --- | --- | --- |
| `MAX_NESTING_DEPTH` | `32` levels | `crates/ravz-doc/src/model/document/`, `invariants/` | `STR-MAX-DEPTH` |
| `MAX_POSITION_KEY_LEN` | `64` ASCII bytes | `crates/ravz-doc/src/ordering/key.rs` | `ORD-INVALID-KEY` (or triggers parent rebalance) |
| `MAX_URL_BYTES` | `4,096` bytes | `crates/ravz-doc/src/richtext/url.rs` | `TXT-UNSAFE-URL` |
| `CodecLimits::max_payload_bytes` | `33,554,432` (`32 MiB`) | `crates/ravz-doc/src/serialize/` | `SER-LIMIT-EXCEEDED` |
| `CodecLimits::max_blocks` | `100,000` blocks | `crates/ravz-doc/src/serialize/` | `SER-LIMIT-EXCEEDED` |
| `CodecLimits::max_json_depth` | `64` nested containers | `crates/ravz-doc/src/serialize/json_parser.rs` | `SER-LIMIT-EXCEEDED` |
| `CodecLimits::max_block_text_bytes` | `1,048,576` (`1 MiB`) | `crates/ravz-doc/src/serialize/` | `SER-LIMIT-EXCEEDED` |
| UTF-8 BOM Rejection | Leading `0xEF 0xBB 0xBF` rejected | `crates/ravz-doc/src/serialize/json_parser.rs` | `SER-MALFORMED-JSON` |
| Iterative `JsonValue::drop` | Heap-backed `Vec` stack | `crates/ravz-doc/src/serialize/json_parser.rs` | Prevents stack overflow (verified at depth 1,000 on 256 KiB stack) |
| Safety & Isolation Lint | `#![forbid(unsafe_code)]`, deny `unwrap_used`/`expect_used`/`panic` | `crates/ravz-doc/src/lib.rs`, `tools/arch-check/` | Compile / CI failure |

---

## 3. Verification & Test Suite Inventory

| Gate / Suite | Command | What It Verifies |
| --- | --- | --- |
| **Zero-Dep Audit** | `./tools/arch-check/verify-zero-deps.sh` | 0 external crates in `Cargo.lock`/`Cargo.toml`, 0 runtime npm deps, license parity. |
| **Architecture & Isolation** | `./tools/arch-check/verify-architecture.sh` | `#![forbid(unsafe_code)]`, inward `cargo tree` DAG (`ravz-doc` has 0 crate deps), ban on `std::{fs,net,env,process}` and `SystemTime`/`Instant`, FFI panic fence + header parity. |
| **Invariants & Rust Code Drift** | `node tools/contracts-check/gen-invariants-doc.mjs --check && node tools/contracts-check/gen-error-codes-rs.mjs --check` | Verifies [`docs/invariants.md`](../../invariants.md) and [`crates/ravz-doc/src/base/codes_generated.rs`](../../../crates/ravz-doc/src/base/codes_generated.rs) match [`contracts/errors/codes.json`](../../../contracts/errors/codes.json). |
| **Vector Provenance Gate** | `node tools/vectors/verify-vectors.mjs` | Verifies all conformance vectors declare `oracle`, `hand-derived`, or `spec` provenance (rejecting `implementation-output`) and guards `--regenerate` behind `--accept` + `--reason`. |
| **Benchmark Regression Gate** | `node tools/bench-compare/compare.mjs` | Compares workload `p50`/`p95` latencies against `tests/perf/baselines/` and flags regressions beyond threshold. |
| **Format & Clippy Lint** | `cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings` | Zero formatting drift, zero warnings, non-test `unwrap`/`expect`/`panic` ban. |
| **Unit & Invariant Suite** | `cargo test -p ravz-doc --lib` | All `ID-*`, `STR-*`, `ORD-*`, `SCH-*`, `TXT-*`, and `SER-*` codes, 250-prepend localized rebalance, max-depth chains, and index parity. |
| **Hardening & Complete Phase 1 Suites** | `cargo test -p ravz-doc --test hardening_tests --test phase1_complete_tests` | NIST SHA-256 vectors, `Send + Sync` `DocumentSnapshot`, `LoadMode::Recovering`, hostile corpus + NUL rejection + 256 KiB stack 1,000-deep `Drop`, `Limits`/`Meter`/`CancellationHook`, `extras`/`requiredExtensions`/`PreserveInert`, `TextEditDescriptor` replay + mid-tx panic fault injection, `check_integrity` multi-violation + PRNG parity, `v0 -> v1` migrations, and `DocumentStorage` replay. |
| **PRNG & Naive Tree Oracle** | `cargo test -p ravz-conformance --test property_tests` | **1,050 seeded PRNG runs** comparing `Document` step-by-step against `NaiveTreeOracle` + delta-debugging sequence shrinking (`shrink_sequence`), plus 1,050 transaction oracle runs. |
| **Conformance Vectors** | `cargo test -p ravz-conformance --test conformance` | Executes JSON conformance suites in `contracts/vectors/{rich-text-unicode,ordering,document-operations,serialization}/` and validates schema/version contracts. |
| **Contract Parity** | `cargo test -p ravz-architecture-tests` | 1-to-1 parity between `BlockRegistry::with_builtins()` and `contracts/schemas/v1/document/builtin-blocks.json`. |

---

## 4. Verified Release Benchmark Evidence (`make bench-core`)

Measured live on this Linux host (`rustc 1.100.0`, `--release`, `cargo test --release -p ravz-core-bench -- --nocapture`):

| Scale (Blocks) | Lookup (`ns`) | Children (`ns`) | Sibling Insert (`µs`) | 200 Prepends + Rebalance (`µs`) | Subtree Move (`µs`) | Index Rebuild (`ms`) | JSON Serialize (`ms`) | JSON Deserialize (`ms`) | Payload (`KiB`) | Status |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| **100** | 28 | 31 | 0.93 | 247.98 | 2.44 | 0.123 | 0.282 | 1.976 | 70.2 | PASS |
| **1,000** | 36 | 32 | 1.77 | 187.32 | 2.39 | 0.394 | 1.024 | 7.664 | 303.1 | PASS |
| **10,000** | 25 | 15 | 1.07 | 129.49 | 3.83 | 2.407 | 6.323 | 47.880 | 2,621.9 | PASS |
| **50,000** | 202 | 77 | 10.72 | 243.42 | 98.95 | 36.114 | 39.657 | 261.125 | 12,973.9 | PASS |

Historical baseline archive: [`tests/perf/baselines/RESULTS.md`](../../../tests/perf/baselines/RESULTS.md). Full Phase 1 verification log: [`verification-report.md`](verification-report.md).
