# Phase 01 : Block Document Engine

> **Status:** **Implemented** (`crates/ravz-doc`, `crates/ravz-conformance`, `contracts/schemas/v1/document/`, `contracts/errors/codes.json`, `docs/invariants.md`, `tests/security/hostile-inputs/corpus.json`, `tests/perf/harness/core/`).
> **Host-Blocked / Deferred Verification:** Nightly `cargo-fuzz` libFuzzer targets and `wasm32` / 32-bit target cross-compilation are not installed in this Linux host environment (see [Verification Report](verification-report.md)).

## Context

**What this phase is:** Phase 01 is the foundational **Block Document Engine** (`crates/ravz-doc`) at the bottom of the Ravz SDK stack. It defines the canonical in-memory data model, schema registry, fractional sibling ordering, Unicode-safe rich text, atomic transactions, SHA-256 content fingerprinting, conservative recovery, and deterministic JSON codec that every higher phase depends on.

**What it does:** It guarantees that a block document can only be mutated through validated, atomic, deterministic operations—never panicking on hostile inputs, never losing text silently during recovery, and always serializing identical logical documents to identical bytes—with zero external Rust dependencies (`std` only) and no storage, auth, or UI coupling.

## 1. Phase 01 Package Index

| Document | Scope | Status |
| --- | --- | --- |
| [README.md](README.md) | Architecture, module inventory, data model, storage port, and cross-phase integration (5 inline Mermaid diagrams) | Implemented |
| [specification.md](specification.md) | Domain rules, 12 built-in block contracts, ordering/Unicode algorithms, transactions, recovery, and error catalog (5 inline Mermaid diagrams) | Implemented |
| [operations-and-testing.md](operations-and-testing.md) | Recovery runbook, resource bounds, hostile-input hardening, test inventory, and release benchmarks (1 inline Mermaid diagram) | Implemented |
| [verification-report.md](verification-report.md) | Phase 1 hardening audit and exact command verification results | Implemented |
| [adr/README.md](adr/README.md) | Phase 1 ADRs (`ADR-D01` through `ADR-D11`) | Implemented |

---

## 2. Architectural Purpose & Scope Boundaries

Phase 01 (`crates/ravz-doc`) is the single canonical authority for document identity, normalized block storage, parent-child containment, fractional sibling ordering, capability-driven block schemas, normalized UTF-8 rich text, UTF-8 ↔ UTF-16 ↔ extended grapheme coordinate mapping, atomic transactions, deterministic SHA-256 content fingerprinting, conservative document recovery, and versioned canonical JSON serialization.

- **Pure-`std` Zero-Dependency Isolation (`SYS-ADR-001`):** `crates/ravz-doc` depends exclusively on the Rust standard library (`std`), enforces `#![forbid(unsafe_code)]`, forbids `std::{fs,net,env,process}` and wall-clock/monotonic timers (`SystemTime`, `Instant`), and bans `.unwrap()`, `.expect()`, and `panic!()` in all non-test library code.
- **SDK Scope Boundary (`SYS-ADR-002`):** Serialization and the synchronous `DocumentStorage` trait port are SDK-owned; actual databases, filesystem persistence, authentication, multi-user sync, and collaboration are host-application concerns.
- **Single-Crate `ravz-base` Consolidation:** Shared primitives (`base/`: generated `Code` table, `Diagnostic`, `Limits`, `Meter`, `CancellationHook`, `Utf8Offset`/`ScalarOffset`/`Utf16Offset`, `ContractVersion`, `DocumentSchemaVersion`, plus `DocumentId`, `BlockId`, `TxId`) live inside `crates/ravz-doc` rather than a separate crate so `tools/arch-check/verify-architecture.sh` preserves the strict 0-dependency DAG (`ravz-editor -> ravz-doc -> std`).

### Diagram 1 — Component Structure

```mermaid
flowchart TD
    subgraph Contracts["contracts/ (Language-Neutral Authority - Implemented)"]
        Schemas["schemas/v1/document/ (builtin-blocks.json, envelope)"]
        ErrCodes["errors/codes.json (Stable Error and Invariant Registry)"]
        Vectors["vectors/ (rich-text-unicode, ordering, ops, serialization)"]
    end

    subgraph Conformance["crates/ravz-conformance (Dev-Only - Implemented)"]
        Oracles["oracles.rs (NaiveTreeOracle)"]
        Prng["prng.rs (SplitMix64 + Delta Shrinker)"]
        Runner["conformance.rs (JSON Vector Runner)"]
    end

    subgraph Doc["crates/ravz-doc (Implemented - Pure std, forbid unsafe_code)"]
        Model["model/ (Document, Block, ChildrenIndex, Snapshot, Ids, Error)"]
        Ordering["ordering/ (Base-62 PositionKey + Rebalance)"]
        RichText["richtext/ (RichText, MarkSet, UTF-8/UTF-16, Graphemes, URL)"]
        Schema["schema/ (BlockRegistry: 12 Built-Ins + Custom)"]
        Ops["ops/ and kernel/ (Operation, TransactionExecutor, ChangeSet)"]
        Inv["invariants/ (validate_document + LoadMode Recovering)"]
        Ser["serialize/ and migrate/ (Bounded JSON, SHA-256, Migrations)"]
        Port["storage_port.rs (DocumentStorage Trait + rebuild_document)"]
    end

    Conformance --> Doc
    Conformance -. "executes" .-> Vectors
    Schema -. "1-to-1 parity" .-> Schemas
    Model -. "stable codes" .-> ErrCodes
    Ops --> Model
    Ops --> Schema
    Ops --> Ordering
    Inv --> Model
    Inv --> Schema
    Inv --> Ser
    Ser --> Model
    Ser --> RichText
    Port --> Ser
    Port --> Ops
    Model --> RichText
    Model --> Ordering
```

---

## 3. Subsystem Inventory

### 3.1 `crates/ravz-doc` Modules (`Implemented`)

| Module Path | Responsibility & Owned State | Key Exported Types / Functions | Internal Dependencies |
| --- | --- | --- | --- |
| `crates/ravz-doc/src/base/` | Generated error/invariant `Code` table, `Diagnostic`, `Limits` + hard ceilings, `Meter`, cooperative `CancellationHook`, explicit Unicode offset newtypes, and version vocabulary | `Code`, `codes::*`, `ALL_CODES`, `Diagnostic`, `Limits`, `Meter`, `CancellationHook`, `AtomicCancellationToken`, `Utf8Offset`, `ScalarOffset`, `Utf16Offset`, `UNICODE_DATA_VERSION`, `ContractVersion`, `DocumentSchemaVersion` | `model`, `richtext`, `serialize` |
| `crates/ravz-doc/src/model/` | Canonical `HashMap<BlockId, Block>`, derived `ChildrenIndex`, retired `deleted_block_ids`, preserved `extras` & `requiredExtensions`, immutable `Arc`-backed snapshots, IDs, and error taxonomy | `Document`, `DocumentMetadata`, `DocumentSnapshot`, `Block`, `NewBlock`, `PropertyMap`, `MediaRef`, `DocumentId`, `BlockId`, `TxId`, `ParentId`, `IdGenerator`, `SeededIdGenerator`, `DocumentError` | `ordering`, `richtext`, `schema` |
| `crates/ravz-doc/src/ordering/` | Base-62 fractional ordering (`<= 64` bytes), `(PositionKey, BlockId)` tie-breaking, and localized sibling rebalancing | `PositionKey`, `MAX_POSITION_KEY_LEN`, `PositionKey::first`, `PositionKey::before`, `PositionKey::after`, `PositionKey::between`, `PositionKey::rebalance_keys` | `model::ids`, `model::error` |
| `crates/ravz-doc/src/richtext/` | Normalized UTF-8 inline runs, NUL-byte rejection (`TXT-NUL-BYTE`), sorted `MarkSet`, zero-alloc UTF-8 ↔ UTF-16 translation, pure-`std` UAX #29 grapheme scanner, strict URL allowlist | `RichText`, `InlineSegment`, `Mark`, `MarkKind`, `MarkSet`, `RichTextError`, `MAX_URL_BYTES`, `validate_safe_url` | Rust `std` only |
| `crates/ravz-doc/src/schema/` | Capability-based `BlockRegistry` with 12 built-in block definitions, namespaced custom block registration, opaque-block policy, and schema self-validation | `BlockRegistry`, `BlockDefinition`, `TextCapability`, `ChildConstraint`, `UnknownBlockPolicy`, `PropertyValidator`, `builtin::*` | `model`, `richtext` |
| `crates/ravz-doc/src/ops/` | Atomic operation primitives, transaction plans, change sets with per-block UTF-8 `TextEditDescriptor`s, and lossless inverse operations | `Operation`, `TransactionPlan`, `ExecutedOp` | `model`, `ordering`, `richtext` |
| `crates/ravz-doc/src/kernel/` | All-or-nothing transactional execution with localized rollback journal, fault-injection unwind rollback, granular `ChangeSet`, and position mapping | `TransactionExecutor`, `TransactionOutcome`, `TransactionError`, `ChangeSet`, `TextEditDescriptor`, `MarkChangeDescriptor`, `PositionMap` | `model`, `ops`, `schema`, `invariants` |
| `crates/ravz-doc/src/invariants/` | Targeted `O(touched)` validation, full `validate_document`, bounded multi-violation `check_integrity`, and conservative `LoadMode::Recovering` repair + quarantine | `validate_targeted`, `validate_document`, `check_integrity`, `IntegrityReport`, `LoadMode`, `RecoveryDiagnostic`, `QuarantinedBlock`, `RecoveryReport`, `decode_document_with_mode` | `base`, `model`, `schema`, `ordering`, `serialize` |
| `crates/ravz-doc/src/serialize/` | Bounded iterative JSON parser (BOM rejection, heap-stack parse + iterative `Drop`), metered canonical encoder/decoder with `extras` & `requiredExtensions` preservation, cooperative cancellation, and pure-`std` FIPS 180-4 SHA-256 fingerprinting | `CodecLimits`, `JsonValue`, `parse_json_bounded`, `encode_document`, `decode_document`, `decode_document_with_limits_and_cancel`, `Fingerprint`, `sha256_bytes`, `sha256_hex`, `compute_document_fingerprint`, `verify_document_fingerprint` | `base`, `model`, `richtext`, `schema`, `migrate` |
| `crates/ravz-doc/src/migrate/` | Sequential `schemaVersion` upgrade pipeline with step-progression verification and cooperative cancellation | `MigrationPipeline`, `SchemaMigrator` | `base`, `serialize::JsonValue`, `model::error` |
| `crates/ravz-doc/src/storage_port.rs` | Pure synchronous persistence port trait and deterministic snapshot + op-log replay helper (no I/O) | `StorageVersion`, `StorageError`, `OpRecord`, `SnapshotRecord`, `StoredDocument`, `DocumentStorage`, `rebuild_document` | `model`, `schema`, `serialize`, `kernel` |

### 3.2 `crates/ravz-conformance` Modules (`Implemented`, Dev-Only)

| Module Path | Responsibility | Key Exported Types / Functions |
| --- | --- | --- |
| `crates/ravz-conformance/src/oracles.rs` | Independent naive nested-tree oracle (`Vec<NaiveNode>`) for differential verification | `NaiveTreeOracle`, `FullCloneTxOracle`, `MarkerPositionOracle` |
| `crates/ravz-conformance/src/prng.rs` | Deterministic pure-`std` PRNG and delta-debugging failure shrinker | `SplitMix64`, `XorShift64Star`, `shrink_sequence` |
| `crates/ravz-conformance/src/conformance.rs` | Language-neutral JSON conformance vector loader and assertion engine | `run_all_vectors` |

### Diagram 2 — Runtime Component Interaction

```mermaid
flowchart LR
    Caller["Host App or ravz-editor (Phase 2)"] --> Exec["TransactionExecutor or Document Transforms"]
    Caller --> Load["decode_document or decode_document_with_mode"]
    Caller --> Snap["DocumentSnapshot capture"]

    Exec --> Reg["BlockRegistry (Schema and Capabilities)"]
    Exec --> Ord["PositionKey (Between and Rebalance)"]
    Exec --> Doc["Document (Canonical blocks + ChildrenIndex)"]
    Exec --> Val["validate_document"]

    Load --> Parser["parse_json_bounded (BOM, Depth, Limit Checks)"]
    Parser --> Mig["MigrationPipeline"]
    Mig --> Rec["Strict or Recovering Builder + Quarantine"]
    Rec --> Val

    Doc --> Codec["encode_document (Canonical JSON v1)"]
    Codec --> Hash["compute_document_fingerprint (Pure-std SHA-256)"]
    Codec --> Port["DocumentStorage Port (Host Implementation)"]
    Snap --> Hash
```

---

## 4. Data, Serialization & Storage Port Architecture

### 4.1 In-Memory Representation & Immutable Snapshots

- **Normalized Block Store (`ADR-D01`):** `Document::blocks` (`HashMap<BlockId, Block>`) is the single authoritative owner of every active block, its `parent_id: ParentId`, and its `position: PositionKey`.
- **Derived Hierarchy Index:** `Document::children_index` (`ChildrenIndex`) caches ordered `Vec<BlockId>` per `ParentId` sorted by `(PositionKey, BlockId)`. It is never authoritative and is deterministically rebuildable via `Document::rebuild_indexes()`.
- **Non-Reuse Tombstone Set:** `Document::deleted_block_ids` (`HashSet<BlockId>`) retires deleted IDs for the lifetime of the document (`ID-DUPLICATE-BLOCK`).
- **Thread-Safe Snapshots (`ADR-D11`):** `DocumentSnapshot` wraps `Arc<Document>` with compile-time `Send + Sync` assertions, enabling background indexing, export, or fingerprinting without mutating or locking the live document.

### 4.2 Canonical Serialization & Content Fingerprinting

- **Deterministic JSON v1 Envelope:** `encode_document` emits keys in sorted canonical order (`schemaVersion`, `documentId`, `metadata`, `blocks` sorted by `BlockId`, `deletedBlockIds` sorted ascending) with zero non-deterministic map iteration.
- **Content Fingerprints (`ADR-D11`):** `compute_document_fingerprint(&doc)` hashes the canonical UTF-8 JSON bytes with a pure-`std` FIPS 180-4 SHA-256 implementation (`Fingerprint` — 64 lowercase hex characters), guaranteeing identical hashes for identical logical documents across runs and platforms.
- **Hostile-Input Hardening:** `parse_json_bounded` rejects UTF-8 BOM (`0xEF 0xBB 0xBF`), enforces `CodecLimits` before and during parsing, uses an explicit heap stack for nesting depth (`<= max_json_depth`), and `JsonValue` implements iterative `Drop` so dropping deeply nested values never overflows small OS thread stacks (verified on a 256 KiB stack at depth 1,000).

### 4.3 Persistence Port (`storage_port.rs`)

- **No Built-In Storage Engine:** `ravz-doc` exposes only the synchronous `DocumentStorage` trait (`load`, `append_ops`, `write_snapshot`) with optimistic concurrency (`expected: Option<&StorageVersion>` -> `StorageError::Conflict`).
- **Deterministic Replay:** `rebuild_document(stored, registry, id_gen)` decodes `SnapshotRecord::document_json` and replays `pending_ops` sequentially via `TransactionExecutor::execute`, guaranteeing byte-identical state and fingerprint parity with a live document.

### Diagram 3 — Untrusted Deserialization & Recovery Data Flow

```mermaid
flowchart LR
    Raw["Untrusted UTF-8 JSON"] --> BomSize["Check No UTF-8 BOM and len <= max_payload_bytes"]
    BomSize --> Parse["Iterative Heap-Stack Parser (depth <= 64, no dup keys)"]
    Parse --> Mig["MigrationPipeline (schemaVersion validate or upgrade)"]
    Mig --> Mode{"LoadMode?"}
    Mode -->|"Strict"| StrictBuild["Decode All Blocks and Props (Fail Fast on Violation)"]
    Mode -->|"Recovering"| RecBuild["Repair Orphans, Cycles, Depth, Keys; Quarantine Bad IDs"]
    StrictBuild --> Idx["rebuild_indexes()"]
    RecBuild --> Idx
    Idx --> Val["validate_document(registry)"]
    Val --> Out["Validated Document or RecoveryReport"]
```

### Diagram 4 — Document Domain Model

```mermaid
erDiagram
    DOCUMENT ||--o{ BLOCK : "contains"
    DOCUMENT ||--o{ DELETED_BLOCK_ID : "retires"
    DOCUMENT ||--o| DOCUMENT_SNAPSHOT : "captures"
    BLOCK ||--o{ BLOCK : "parent_id"
    BLOCK ||--o{ INLINE_SEGMENT : "content"
    INLINE_SEGMENT ||--o{ MARK : "marks"
    STORED_DOCUMENT ||--|| SNAPSHOT_RECORD : "base snapshot"
    STORED_DOCUMENT ||--o{ OP_RECORD : "pending_ops"

    DOCUMENT {
        u128 id PK "Non-zero DocumentId"
        u32 schema_version "Current version 1"
        string metadata "Application BTreeMap attributes"
    }
    BLOCK {
        u128 id PK "Non-zero BlockId"
        string block_type "Registered BlockTypeId"
        u128 parent_id FK "Root or parent BlockId"
        string position "Base-62 up to 64 bytes"
        string properties "Validated PropertyMap"
    }
    DELETED_BLOCK_ID {
        u128 block_id PK "Never reused ID-DUPLICATE-BLOCK"
    }
    INLINE_SEGMENT {
        string kind "Text, HardBreak, or InlineNode"
        string text "Canonical UTF-8"
    }
    MARK {
        string kind "Bold, Italic, Underline, Strike, Code, Link"
        string href "Allowlisted URL for Link"
    }
    DOCUMENT_SNAPSHOT {
        string inner "Immutable Send Sync Arc Document"
        string fingerprint "64-hex SHA-256"
    }
    STORED_DOCUMENT {
        string version "Opaque StorageVersion"
    }
    SNAPSHOT_RECORD {
        string document_json "Canonical JSON v1"
        u64 covered_ops "Compacted op count"
    }
    OP_RECORD {
        u64 tx_id "Idempotent transaction ID"
        string plan "Atomic TransactionPlan"
    }
```

---

## 5. Cross-Phase Integration & Known Limitations

### Diagram 5 — Cross-Phase Integration

```mermaid
flowchart LR
    subgraph P1["Phase 01: Block Document Engine (Implemented)"]
        DocCore["crates/ravz-doc (Model, Ordering, RichText, Kernel, Invariants, Codec, Port)"]
    end

    subgraph P2["Phase 02: Headless Editor Engine (Implemented)"]
        EdCore["crates/ravz-editor (Selection, History, Commands, IME, Clipboard, Plugins)"]
    end

    subgraph P35["Phases 03-05: FFI, Extensions and Packaging (Implemented)"]
        Ffi["bindings/ffi (C-ABI and WASM), packages/react, packages/react-native"]
    end

    subgraph P6["Phase 06+: Native Mobile and Flutter (Planned)"]
        Native["bindings/kotlin, swift, dart and native/android, ios, flutter"]
    end

    subgraph Host["Host Application (External)"]
        Store["DocumentStorage Impl (SQLite, IndexedDB, or Cloud)"]
    end

    DocCore --> EdCore
    EdCore --> Ffi
    Ffi -. "planned consumers" .-> Native
    DocCore -. "implements trait" .-> Store
```

### Known Limitations & Active Boundaries

1. **No Built-In Persistence or Sync:** `ravz-doc` provides `DocumentStorage` and `rebuild_document` only; durable I/O, conflict resolution across devices, and CRDT/OT collaboration remain outside Phase 1 scope (`SYS-ADR-002`).
2. **Synchronous Single-Process Port:** `DocumentStorage` is intentionally synchronous to remain zero-dependency (`std` only) and FFI-friendly; async host runtimes wrap it at the host boundary.
3. **Whole-Document Canonical Hashing:** `compute_document_fingerprint` hashes the full canonical JSON encoding rather than an incremental Merkle tree; for 50k-block documents this costs ~40 ms (`encode_document`), so callers should fingerprint at save/snapshot boundaries rather than per keystroke.
4. **Host Toolchain Gaps:** Nightly `cargo-fuzz` and 32-bit / updated `wasm32` sysroots (`E0514` mismatch between Arch `rustc 1.100.0` and `.cache/rust-wasm-sysroot` `1.99.0`) are unavailable on this host machine; pure-`std` deterministic hostile-corpus and PRNG tests cover those invariants on `x86_64` Linux.
