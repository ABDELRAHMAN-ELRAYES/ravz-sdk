# Phase 01 Architecture Decision Records (`ADR-D*`)

| ADR | Decision | Status | When to Revisit |
| --- | --- | --- | --- |
| [ADR-D01](ADR-D01-normalized-block-store-and-derived-index.md) | Normalized `HashMap<BlockId, Block>` + Child-Owned `parent_id` | Accepted | Never unless traversal profiling disproves it |
| [ADR-D02](ADR-D02-base62-fractional-ordering-and-rebalancing.md) | Base-62 Fractional `PositionKey` + Localized Sibling Rebalancing | Accepted | When future collaboration requires sequence CRDT ordering |
| [ADR-D03](ADR-D03-injected-id-generator-and-reserved-zero.md) | Injected `IdGenerator` Port with Reserved `BlockId(0)` & Non-Reuse Guard | Accepted | When adding cross-device collision-resistant ID metadata |
| [ADR-D04](ADR-D04-capability-block-registry-and-builtins.md) | Capability-Based `BlockRegistry` & 12 Built-In Block Definitions | Accepted | When adding new core built-in block categories |
| [ADR-D05](ADR-D05-canonical-utf8-richtext-and-unicode-mapping.md) | Canonical UTF-8 `RichText` Runs + Explicit UTF-8 ↔ UTF-16 ↔ Grapheme Helpers | Accepted | If rope/piece-table storage is needed for multi-megabyte single blocks |
| [ADR-D06](ADR-D06-bounds-checked-iterative-json-codec.md) | Hand-Written Bounds-Checked Iterative Versioned JSON Codec | Accepted | If binary wire snapshots are added alongside JSON |
| [ADR-D07](ADR-D07-url-allowlist-and-host-media-refs.md) | URL Scheme Allowlist & Host-Owned Media Metadata | Accepted | If host apps require configurable custom URI schemes |
| [ADR-D08](ADR-D08-stable-error-code-taxonomy.md) | Explicit Domain Error Enums with Stable String Error Codes | Accepted | Expand prefixes in Part 2 (`TX-*`, `CMD-*`, `SEL-*`) |
| [ADR-D09](ADR-D09-prevalidated-atomic-model-transforms.md) | Pre-Validated All-or-Nothing Document Transformations | Accepted | Composed under journaled multi-op transactions in Part 2 |
| [ADR-D10](ADR-D10-naive-tree-oracle-and-prng-shrinking.md) | Independent Naive Nested-Tree Oracle & Pure-`std` PRNG Shrinker | Accepted | Extended with transaction & position-map oracles in Part 2 |
| [ADR-D11](ADR-D11-fingerprints-snapshots-recovery-and-persistence-port.md) | Pure-`std` SHA-256 Fingerprints, `DocumentSnapshot`, `LoadMode::Recovering`, and `DocumentStorage` Port | Accepted | When incremental Merkle hashing or async storage adapters are added |
