# Phase 01 — Normative Specification

> **Authority:** Source of truth is `crates/ravz-doc` paired with [`contracts/schemas/v1/document/builtin-blocks.json`](../../../contracts/schemas/v1/document/builtin-blocks.json) and [`contracts/errors/codes.json`](../../../contracts/errors/codes.json) (rendered to [`docs/invariants.md`](../../invariants.md)).

## 1. Domain Model & Entity Lifecycle (`crates/ravz-doc/src/model/`)

- **`DocumentId(u128)`, `BlockId(u128)` & `TxId(u128)`:** Non-zero 128-bit identifiers serialized as 32-character lowercase hexadecimal strings (`00000000000000000000000000000001`). `0` is strictly reserved (`ID-ZERO-RESERVED`).
- **Version Vocabulary (`ContractVersion(u32)` & `DocumentSchemaVersion(u32)`):** Strongly typed wire contract and document envelope schema versions (`CURRENT = 1`).
- **`ParentId`:** `ParentId::Root` (`null` in JSON) or `ParentId::Block(BlockId)`.
- **Forward-Compatible Preservation (`extras` & `requiredExtensions`):** Unknown top-level and per-block JSON fields survive `decode_document` -> `encode_document` canonically inside `extras` (bounded by `Limits::max_extension_bytes`). Under `UnknownBlockPolicy::PreserveInert`, unregistered non-`core.*` blocks can be loaded, moved, deleted, and restored via undo, while direct text edits or type conversions fail with `SCH-OPAQUE-BLOCK-EDIT`.
- **Deleted-ID Non-Reuse (`ID-DUPLICATE-BLOCK`):** Retired `BlockId`s are recorded in `Document::deleted_block_ids` (persisted as `deletedBlockIds`) and rejected if ever re-inserted. Only transaction rollback or explicit history undo inside the kernel may unretire an ID during atomic restoration.
- **Single Containment Authority:** `Block.parent_id` and `Block.position` are canonical; `ChildrenIndex` is strictly derived and reconstructed deterministically via `Document::rebuild_indexes()`.
- **Nesting Ceiling (`MAX_NESTING_DEPTH = 32`):** Root blocks have depth `1`. Ancestor chains exceeding `32` fail with `STR-MAX-DEPTH`; loops fail with `STR-CYCLE-DETECTED`.
- **Immutable Snapshots (`DocumentSnapshot`):** Captures an `Arc<Document>` (`Send + Sync`) isolated from all subsequent mutations on the live `Document`.

### Diagram 1 — Block Lifecycle State Machine

```mermaid
stateDiagram-v2
    [*] --> NonExistent
    NonExistent --> Active : insert_block or InsertBlock (non-zero ID, valid schema)
    Active --> Active : update text, props, move, or change_type (atomic)
    Active --> RetiredDeleted : remove_block or RemoveBlock (recorded in deleted_block_ids)
    RetiredDeleted --> RetiredDeleted : re-insert same BlockId rejected (ID-DUPLICATE-BLOCK)
    RetiredDeleted --> Active : atomic rollback or inverse undo (kernel unretire only)
```

---

## 2. Built-In Block Schema Matrix (`BlockRegistry`)

Matches [`contracts/schemas/v1/document/builtin-blocks.json`](../../../contracts/schemas/v1/document/builtin-blocks.json) 1-to-1 (enforced by `tools/arch-check/tests/spec_parity.rs`):

| Type ID | Text Capability | Child Constraint | Required Properties | Optional Properties | Default Properties |
| --- | --- | --- | --- | --- | --- |
| `core.paragraph` | `RichText` | `Disallowed` | — | — | `{}` |
| `core.heading` | `RichText` | `Disallowed` | `level: 1 \| 2 \| 3` | — | `{"level": 1}` |
| `core.bullet_list_item` | `RichText` | `OnlyTypes` (lists/text/code/toggle) | — | — | `{}` |
| `core.numbered_list_item` | `RichText` | `OnlyTypes` (lists/text/code/toggle) | — | `start: 1..=u32::MAX` | `{}` |
| `core.todo_item` | `RichText` | `OnlyTypes` (lists/text/code/toggle) | `checked: bool` | — | `{"checked": false}` |
| `core.quote` | `RichText` | `OnlyTypes` (`paragraph`, lists, `code`) | — | — | `{}` |
| `core.callout` | `RichText` | `OnlyTypes` (`paragraph`, lists, `quote`, `code`, media) | `tone: non-empty str` | `icon: str \| null` | `{"tone": "info"}` |
| `core.toggle` | `RichText` | `AnyRegistered` | `collapsed_default: bool` | — | `{"collapsed_default": false}` |
| `core.divider` | `None` | `Disallowed` | — | — | `{}` |
| `core.image` | `None` | `Disallowed` | `alt: str` + (`asset_id` or safe `uri`) | `width > 0`, `height > 0` | `{"alt": ""}` |
| `core.file` | `None` | `Disallowed` | `file_name`, `byte_size >= 0`, `mime` + (`asset_id` or safe `uri`) | — | `{}` |
| `core.code` | `PlainText` | `Disallowed` | `language: str` | — | `{"language": "plain"}` |

Custom block definitions can be registered at runtime via `BlockRegistry::register` using non-`core.*` namespaces.

---

## 3. Base-62 Fractional Ordering & Rich-Text Coordinate Systems

### 3.1 Base-62 Fractional Ordering (`crates/ravz-doc/src/ordering/key.rs`)

- **Alphabet:** `0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz` (`62` ASCII bytes in strict byte order `'0' < '9' < 'A' < 'Z' < 'a' < 'z'`).
- **Constraints (`ORD-001`):** Non-empty, `<= 64` bytes (`MAX_POSITION_KEY_LEN`), ASCII base-62 characters only.
- **Tie-Breaking (`ORD-002`):** Siblings sort deterministically by `(block.position, block.id)`.
- **Key Generation & Localized Rebalancing (`ORD-003`):**
  - Initial child: `PositionKey::initial()` = `"V"` (digit `31`).
  - Generated keys never end with `'0'`, guaranteeing infinite theoretical subdivision.
  - When `PositionKey::between(left, right)` returns `None` (exceeds `64` bytes or encounters external adjacent keys with no gap such as `"A"` and `"A0"` or before `"0"`), `PositionKey::rebalance_keys(count)` reassigns compact, evenly spaced base-62 keys to **only** that parent's direct children.

### 3.2 Rich Text, Normalization & Unicode Coordinates (`crates/ravz-doc/src/richtext/`)

- **Marks:** `Bold`, `Italic`, `Underline`, `Strikethrough`, `InlineCode`, `Link { href, title }`.
- **URL Allowlist (`TXT-UNSAFE-URL`):** `href` and media `uri` values must be non-empty, `<= 4,096` bytes (`MAX_URL_BYTES`), contain no ASCII control characters, and use an allowlisted scheme (`https:`, `http:`, `mailto:`, `tel:`, or relative `/`). `javascript:`, `vbscript:`, and `data:` are unconditionally rejected.
- **Canonical 3-Step Normalization (`TXT-001`):**
  1. Empty `InlineSegment::Text` runs are removed.
  2. `MarkSet` is sorted by `Mark` order with at most one mark per `MarkKind` (applying a new `Link` replaces any prior `Link` on that range).
  3. Adjacent `InlineSegment::Text` runs with identical `MarkSet` are merged.

| Segment Variant | Plain-Text Projection | Canonical UTF-8 Width | Platform UTF-16 Width |
| --- | --- | --- | --- |
| `Text { text, .. }` | `text` | `text.len()` bytes | `text.chars().map(char::len_utf16).sum()` |
| `HardBreak` | `"\n"` | `1` byte | `1` code unit |
| `InlineNode { .. }` | `"\u{FFFC}"` | `3` bytes (atomic; mid-bytes invalid) | `1` code unit |

- **Explicit Unicode Coordinate Newtypes (`base/unicode_units.rs`):** `Utf8Offset(u32)`, `ScalarOffset(u32)`, and `Utf16Offset(u32)` enforce 32-bit/64-bit width parity (`UNICODE_DATA_VERSION = "15.1.0"`) with checked conversions (`utf8_to_utf16`, `utf16_to_utf8`, `utf8_to_scalar`, `scalar_to_utf8`, `scalar_to_utf16`, `utf16_to_scalar`), rejecting mid-code-point UTF-8 offsets (`TXT-INVALID-UTF8-BOUNDARY`) and split UTF-16 surrogate pairs (`TXT-INVALID-UTF16-OFFSET`).
- **NUL-Byte Policy (`TXT-NUL-BYTE`):** Embedded NUL (`U+0000` / `\0`) is unconditionally rejected on text insertion, segment validation, and JSON deserialization.
- **Extended Grapheme Clusters (`TXT-004`):** UAX #29-aligned pure-`std` scanner handles CRLF, Hangul Jamo, Emoji ZWJ sequences (`👨‍👩‍👧‍👦`), Fitzpatrick skin-tone modifiers, variation selectors (`❤️`), paired Regional Indicator flags (`🇪🇬🇸🇦` -> 2 clusters), and Arabic tashkeel/Quranic combining marks (`\u{064B}`..`\u{065F}`).

---

## 4. Transactions, Fingerprints, Recovery & Persistence Port

### 4.1 Atomic Transactions (`ops/` & `kernel/`)

- Every multi-operation `TransactionPlan` executes through `TransactionExecutor::execute(doc, registry, id_gen, next_revision, plan)`.
- Mutations record pre-state entries in a localized rollback journal. If any operation fails validation, the journal rolls back every prior mutation in reverse order, leaving the `Document` and its SHA-256 fingerprint **bit-for-bit identical** to pre-transaction state.
- Successful execution returns `TransactionOutcome` containing `ChangeSet` (with sorted disjoint block delta sets plus per-block applied-order `TextEditDescriptor { offset, deleted_len, inserted_len }` and `MarkChangeDescriptor { start, end }`), `PositionMap`, and lossless `ExecutedOp` pairs.
- Mid-transaction fault injection (`TransactionExecutor::execute_with_fault_injection`) catches panics via `catch_unwind`, replays `RollbackJournal`, and returns `TX-ATOMIC-ROLLBACK` with zero partial state.

### Diagram 2 — Document Creation & Snapshot Capture Sequence

```mermaid
sequenceDiagram
    participant Caller
    participant IdGen as IdGenerator
    participant Doc as Document
    participant Reg as BlockRegistry
    participant Snap as DocumentSnapshot
    participant Hash as SHA256Fingerprint

    Caller->>IdGen: next_document_id()
    IdGen-->>Caller: DocumentId (non-zero)
    Caller->>Doc: Document.new(doc_id)
    Caller->>Doc: insert_block(Root, None, NewBlock, reg, id_gen)
    Doc->>Reg: validate schema, properties, and URLs
    Doc->>Doc: insert into blocks map and update ChildrenIndex
    Doc-->>Caller: Ok(BlockId)
    Caller->>Snap: DocumentSnapshot.capture(doc)
    Snap-->>Caller: Arc Document (Send + Sync)
    Caller->>Hash: snap.fingerprint()
    Hash->>Hash: encode_document then pure-std SHA-256
    Hash-->>Caller: Ok(Fingerprint 64 hex chars)
```

### Diagram 3 — Atomic Transaction Execution & Rollback Sequence

```mermaid
sequenceDiagram
    participant Caller
    participant Exec as TransactionExecutor
    participant Reg as BlockRegistry
    participant Doc as Document
    participant Val as validate_document

    Caller->>Exec: execute(doc, reg, id_gen, next_rev, plan)
    loop For each Operation in plan
        Exec->>Reg: validate schema, capability, and props
        Exec->>Doc: record rollback entry and apply op
        alt Operation Fails
            Exec->>Doc: replay rollback journal in reverse
            Exec-->>Caller: Err(TransactionError) - doc and fingerprint unchanged
        end
    end
    Exec->>Val: targeted invariant check
    alt Invariant Violation
        Exec->>Doc: replay rollback journal in reverse
        Exec-->>Caller: Err(TransactionError)
    else Valid
        Exec-->>Caller: Ok(TransactionResult with ChangeSet, InverseOps, PositionMap)
    end
```

### 4.2 Canonical Codec, SHA-256 Fingerprints & `LoadMode::Recovering`

- **Strict Decode (`decode_document` / `LoadMode::Strict`):** Rejects UTF-8 BOM (`0xEF 0xBB 0xBF`), duplicate object keys, lone surrogates, trailing garbage, `CodecLimits` breaches, unsupported `schemaVersion`, and any structural/schema invariant failure.
- **Conservative Recovery (`decode_document_with_mode(..., LoadMode::Recovering)`):**
  1. Preserves text from blocks with unrecoverable IDs (zero, malformed, or duplicate `BlockId`) in `RecoveryReport::quarantined` (`QuarantinedBlock { raw_id, reason_code, extracted_text }`).
  2. Re-attaches orphaned blocks, disallowed parent-child pairs, cycle edges, and blocks exceeding `MAX_NESTING_DEPTH` deterministically to `ParentId::Root`.
  3. Regenerates invalid or duplicate sibling `PositionKey`s via `PositionKey::rebalance_keys`.
  4. Rebuilds `ChildrenIndex` and validates the recovered document via `validate_document`. Re-encoding and re-loading a recovered document is idempotent.
- **Persistence Port (`storage_port.rs`):** `DocumentStorage` defines `load(doc_id)`, `append_ops(doc_id, ops, expected)`, and `write_snapshot(doc_id, snapshot, expected)`. `rebuild_document` decodes the snapshot and replays all `pending_ops` in order through `TransactionExecutor::execute`.

### Diagram 4 — Persistence Rebuild & Fingerprint Verification Sequence

```mermaid
sequenceDiagram
    participant Host
    participant Store as DocumentStorage
    participant Codec as decode_document
    participant Exec as TransactionExecutor
    participant Hash as verify_document_fingerprint

    Host->>Store: load(doc_id)
    Store-->>Host: Ok(StoredDocument with snapshot, pending_ops, version)
    Host->>Codec: decode_document(snapshot_json, registry)
    Codec-->>Host: Ok(Document)
    loop For each OpRecord in pending_ops
        Host->>Exec: execute(doc, registry, id_gen, rev, record.plan)
        Exec-->>Host: Ok(TransactionResult)
    end
    Host->>Hash: verify_document_fingerprint(doc, expected_hex)
    Hash-->>Host: Ok or Err(SER-MALFORMED-JSON)
```

### Diagram 5 — Decode & Recovery Lifecycle State Machine

```mermaid
stateDiagram-v2
    [*] --> ReceivedBytes
    ReceivedBytes --> RejectedError : UTF-8 BOM or payload exceeds max_payload_bytes
    ReceivedBytes --> ParsedBoundedJson : parse_json_bounded (depth <= 64)
    ParsedBoundedJson --> RejectedError : Malformed JSON, duplicate key, or lone surrogate
    ParsedBoundedJson --> StrictDecode : Strict load mode
    ParsedBoundedJson --> RecoveringDecode : Recovering load mode
    StrictDecode --> RejectedError : Any ID, STR, ORD, SCH, or TXT violation
    StrictDecode --> IndexRebuilt : All blocks valid
    RecoveringDecode --> IndexRebuilt : Repair orphans, cycles, keys and quarantine bad IDs
    IndexRebuilt --> ValidatedDocument : validate_document succeeds
    ValidatedDocument --> [*]
    RejectedError --> [*]
```

---

## 5. Stable Error & Invariant Code Catalog

Authoritative machine-readable registry: [`contracts/errors/codes.json`](../../../contracts/errors/codes.json) (generated table in [`docs/invariants.md`](../../invariants.md), verified via `node tools/contracts-check/gen-invariants-doc.mjs --check`).

| Error Code | Domain | Trigger Condition |
| --- | --- | --- |
| `ID-ZERO-RESERVED` | Identity | `BlockId(0)` or `DocumentId(0)` constructed or decoded |
| `ID-DUPLICATE-BLOCK` | Identity | Active duplicate `BlockId` or reuse of a deleted `BlockId` |
| `ID-NOT-FOUND` | Identity | Referenced `BlockId` or `after_sibling` does not exist |
| `ID-INVALID-FORMAT` | Identity | Malformed non-hexadecimal or >32-char wire ID string |
| `STR-MISSING-PARENT` | Structure | `parent_id` references a missing `BlockId` |
| `STR-CYCLE-DETECTED` | Structure | Self-parenting or ancestor cycle on move/validation |
| `STR-MAX-DEPTH` | Structure | Block or moved subtree exceeds `MAX_NESTING_DEPTH` (`32`) |
| `STR-INDEX-PARITY` | Structure | Derived `children_by_parent` diverges from canonical `blocks` |
| `STR-INCOMPATIBLE-MERGE` | Structure | Non-sibling, non-adjacent, or capability-incompatible block merge |
| `ORD-INVALID-KEY` | Ordering | Empty, `> 64`-byte, or non-base62 `PositionKey` |
| `SCH-UNKNOWN-BLOCK-TYPE` | Schema | Unregistered `BlockTypeId` |
| `SCH-CHILDREN-DISALLOWED` | Schema | Child placed under a `ChildConstraint::Disallowed` parent |
| `SCH-INVALID-CHILD-TYPE` | Schema | Child type not listed in parent's `ChildConstraint::OnlyTypes` |
| `SCH-INVALID-PROPERTY` | Schema | Missing, unknown, or out-of-range block property |
| `SCH-TEXT-CAPABILITY` | Schema | Text on `TextCapability::None` or marks/nodes on `PlainText` |
| `SCH-CONVERSION-DISALLOWED` | Schema | Disallowed `change_block_type` transition |
| `SCH-OPAQUE-BLOCK-EDIT` | Schema | Direct text edit or type conversion on an unregistered `PreserveInert` block |
| `SCH-INVALID-SCHEMA` | Schema | Custom registration uses `core.*`, lacks `<vendor>.<name>`, or has dangling child/conversion types |
| `TXT-INVALID-UTF8-BOUNDARY` | Rich Text | Byte offset out of bounds or mid-UTF-8 scalar / mid-`InlineNode` |
| `TXT-INVALID-UTF16-OFFSET` | Rich Text | UTF-16 offset out of bounds or mid-surrogate pair |
| `TXT-RANGE-OUT-OF-BOUNDS` | Rich Text | `start > end` or `end > len_utf8()` |
| `TXT-GRAPHEME-BOUNDARY` | Rich Text | Offset splits an extended grapheme cluster |
| `TXT-UNSAFE-URL` | Rich Text | Empty, control-char, or disallowed URL scheme (`javascript:`, `vbscript:`, `data:`) |
| `TXT-INVALID-INLINE-NODE` | Rich Text | Empty `InlineNode` kind |
| `TXT-PLAIN-TEXT-VIOLATION` | Rich Text | Marks or inline nodes in plain-text validation |
| `TXT-INVALID-MARK` | Rich Text | Invalid color hex/token payload on `TextColor` or `Highlight` mark |
| `TXT-NUL-BYTE` | Rich Text | Embedded NUL (`U+0000`) byte inside text run or inline node kind |
| `SER-LIMIT-EXCEEDED` | Serialization | Exceeded `Limits` / `CodecLimits` (`max_document_bytes`, `max_blocks`, `max_json_depth`, `max_block_text_bytes`, `max_extension_bytes`) |
| `SER-UNSUPPORTED-VERSION` | Serialization | Missing migration step or future `schemaVersion` |
| `SER-MALFORMED-JSON` | Serialization | UTF-8 BOM, syntax, escape, unpaired surrogate, duplicate key, trailing garbage, or fingerprint mismatch |
| `SER-CANCELLED` | Serialization | Cooperative `CancellationHook` triggered during decode, migration, or `check_integrity` |
| `SER-UNSUPPORTED-EXTENSION` | Serialization | Envelope `requiredExtensions` entry not satisfied by `BlockRegistry` |
| `MIG-PRECONDITION-FAILED` | Serialization | Migration step rejected envelope precondition or failed to advance `schemaVersion` |
