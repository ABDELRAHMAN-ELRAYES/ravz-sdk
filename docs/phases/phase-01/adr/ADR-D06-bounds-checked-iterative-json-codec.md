# ADR-D06: Hand-Written Bounds-Checked Iterative Versioned JSON Codec

- **Status:** Accepted
- **Phase:** Phase 01 (`crates/ravz-doc/src/codec.rs`, `migrations.rs`)

## Context

Recursive-descent JSON parsers overflow the native thread stack on hostile deeply nested inputs (`[[[[...`), and external crates like `serde_json` are prohibited by `SYS-ADR-001`.

## Decision

Implement a hand-written JSON lexer, **iterative heap-stack parser** bounded by `CodecLimits` (`max_payload_bytes`, `max_blocks`, `max_json_depth`, `max_block_text_bytes`), deterministic pre-order + `BTreeMap` serializer, and versioned `MigrationPipeline` (`schemaVersion: 1`).

## Consequences

- **Positive:** Zero call-stack recursion over untrusted JSON depth, byte-for-byte deterministic snapshots, full UTF-16 surrogate-pair `\uXXXX` handling, and zero panics on malformed payloads.
- **Negative:** Custom parser/encoder must be maintained alongside schema changes.

## When to Revisit

If a compact binary snapshot format is added alongside JSON for ultra-large offline archives.
