# Ravz SDK — Glossary

Standard terminology used across contracts, code, and ADRs.

- **Contract version:** Version of `contracts/` schemas, vectors, tokens, and error registry formats.
- **Document schema version:** Version of the persisted canonical JSON document format (`crates/ravz-doc`).
- **Protocol version:** Version of the host-to-core FFI/WASM wire protocol (`ffiAbiVersion` / `extensionAbiVersion`).
- **SDK version:** Semantic version of a published platform package (`@ravz-sdk/react`, `@ravz-sdk/react-native`).
- **Local revision:** Monotonic change counter within a single live editor instance.
- **Storage version:** Host backend concurrency token (outside SDK scope).
- **Design A:** Rendering strategy where the SDK owns text shaping, line breaking, and canvas painting. Rejected in ADR S02.
- **Design B:** Rendering strategy where Rust emits a platform-neutral view model + incremental deltas and each platform renders via native text widgets. Accepted in ADR S02.
- **Walking skeleton:** End-to-end execution of trivial conformance vectors (`contracts/vectors/skeleton/`) proving parity across Rust-native and host bindings.
- **PositionKey:** Base-62 ASCII fractional ordering key (`<= 64` bytes) ordering sibling blocks under a parent without full-list renumbering.
- **Composition lock (`INP-002`):** Policy forbidding JS/Rust from overwriting native text input buffers while an OS IME composition is active.
