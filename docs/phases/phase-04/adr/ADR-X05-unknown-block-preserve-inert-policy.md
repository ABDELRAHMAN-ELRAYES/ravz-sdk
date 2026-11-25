# ADR-X05: `UnknownBlockPolicy::PreserveInert` Default on `RavzEditor` vs Strict Core Codec

- **Status:** Accepted (Phase 04)
- **Context:** A document created on desktop or by a newer Tally release with custom blocks may be opened in a mobile build lacking that extension. Strict core conformance (`SER-ERR-005`) still expects low-level `decode_document` to reject unknown block types by default.
- **Decision:** Retain `UnknownBlockPolicy::Reject` as the default in `BlockRegistry` / `decode_document` while configuring `RavzEditor` to default to `UnknownBlockPolicy::PreserveInert` (with `strictSchema: true` opting back into `Reject`). Inert unknown non-`core.*` blocks preserve their type ID, properties, and content through round-trips and render via `UnknownBlockFallback`.
- **Consequences:** Zero accidental data loss for forward-compatible documents in user-facing editors while preserving strict low-level conformance contracts.
- **When to Revisit:** Only if strict schema rejection becomes mandatory at the high-level editor layer.
