# ADR-F02: Compact Delta Wire Format Across FFI

- **Status:** Accepted (Phase 03)
- **Context:** Passing the full serialized document (`2–13 MiB`) per keystroke would violate `FFI-003` and blow the `10 ms` local transaction budget.
- **Decision:** All mutating FFI dispatch functions encode a compact UTF-8 JSON delta containing only `changeSet`, `upsertedBlocks` (strictly `inserted ∪ updated ∪ moved` with precomputed UTF-16 & UTF-8 run bounds), `parentChildren` for `affectedParents`, `selection`, `toolbar`, and `composition`. Full-document payloads occur only in `load_serialized` and `export_serialized`.
- **Consequences:** Measured `1,122 bytes` per keystroke even on a `50,000`-block (`10.47 MiB`) document with `18.74 µs` p95 latency and zero UTF-16 index drift in JS.
- **When to Revisit:** If profiling ever shows wire serialization exceeding `1 ms` per transaction (at which point a compact binary TLV frame can replace JSON behind the same C-ABI).
