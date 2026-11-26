# ADR-D06: Hand-Written Bounds-Checked Iterative Versioned JSON Codec

- **Status:** Accepted
- **Date:** 2026-11-26 (updated 2026-11-26 with BOM rejection & iterative `Drop`)
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 01 — `crates/ravz-doc/src/serialize/`, `crates/ravz-doc/src/migrate/`

## Context

`ravz-doc` must decode untrusted JSON documents from host storage, network payloads, and clipboard inputs without crashing or leaking memory. Recursive-descent JSON parsers—and Rust's default recursive `Drop` on nested `enum JsonValue`—can overflow the OS thread stack on hostile deeply nested payloads (`[[[[...`), especially on mobile worker threads with 256–512 KiB stacks. External crates (`serde`, `serde_json`) are forbidden by `SYS-ADR-001`.

## Decision

1. **Iterative Heap-Stack Lexer & Parser (`serialize/json_parser.rs`):** Parse untrusted JSON with an explicit heap `Vec` stack bounded by `CodecLimits` (`max_payload_bytes = 32 MiB`, `max_blocks = 100,000`, `max_json_depth = 64`, `max_block_text_bytes = 1 MiB`), rejecting violations with `SER-LIMIT-EXCEEDED`.
2. **Strict Hostile-Input Rules (`SER-MALFORMED-JSON`):** Reject leading UTF-8 BOM (`0xEF 0xBB 0xBF`), duplicate object keys, unpaired UTF-16 `\uXXXX` surrogates, and trailing garbage bytes.
3. **Iterative `impl Drop for JsonValue`:** Drop nested arrays/objects via an explicit heap worklist so destroying deeply nested `JsonValue` trees never recurses on the call stack.
4. **Canonical Deterministic Encoding & Versioned Migrations:** `encode_document` emits keys in sorted order (`BTreeMap`, blocks sorted by `BlockId`, `deletedBlockIds` sorted ascending) with `schemaVersion: 1`, paired with `MigrationPipeline` (`SER-UNSUPPORTED-VERSION`).

## Alternatives Considered

- **`serde` + `serde_json`:** Rejected because `SYS-ADR-001` prohibits external crates and `serde_json` allows duplicate keys by default.
- **Recursive-descent hand-written parser:** Rejected because call-stack depth is unbounded on adversarial inputs and differs across OS thread stack sizes.
- **Binary-only wire format (MessagePack/CBOR):** Rejected for Phase 1 because JSON is human-inspectable, language-neutral for conformance vectors, and universally supported across web/mobile hosts.

## Consequences

- **Positive:** Zero call-stack recursion on parse or drop (verified at depth 1,000 on a 256 KiB stack), byte-for-byte deterministic snapshots, and zero panics on hostile corpora.
- **Negative:** Custom JSON parser and encoder must be maintained alongside schema evolutions.
- **Trade-offs:** Slightly slower than SIMD-tuned native JSON libraries (`39.7 ms` serialize / `261 ms` deserialize at 50k blocks) in exchange for zero dependencies, strict determinism, and hardened hostile-input bounds.

## When to Revisit

If a compact binary snapshot format is added alongside canonical JSON for ultra-large offline archives.

## Related Decisions & Docs

- [SYS-ADR-001](../../../adr/SYS-ADR-001-pure-rust-std-zero-external-deps.md)
- [ADR-D11: Fingerprints, Snapshots, Recovery & Persistence Port](ADR-D11-fingerprints-snapshots-recovery-and-persistence-port.md)
- [Phase 01 Operations & Testing](../operations-and-testing.md)
