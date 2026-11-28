# Ravz SDK — Glossary

Standard terminology used across contracts, code, and ADRs.

- **Contract version:** Version of `contracts/` schemas, vectors, tokens, and error registry formats.
- **Document schema version:** Version of the persisted canonical JSON document format (`crates/ravz-doc`).
- **Protocol version:** Version of the host-to-core FFI/WASM wire protocol (`ffiAbiVersion` / `extensionAbiVersion`).
- **SDK version:** Semantic version of a published platform package (`@ravz-sdk/react`, `@ravz-sdk/react-native`).
- **Local revision:** Monotonic change counter within a single live editor instance.
- **Render epoch:** Strictly monotonic `u64` synchronization counter owned by a `RenderSession` (`crates/ravz-render`) governing incremental patch continuity (`REN-014`) and geometry query freshness (`REN-018`).
- **Storage version:** Host backend concurrency token (outside SDK scope).
- **FixedPx (`Q26.6`):** Signed 32-bit fixed-point logical pixel coordinate scaled by `64` (`1/64` logical px), used in `ravz-render` geometry and token contracts to eliminate IEEE-754 float drift (`ADR R04`).
- **Native island (`ViewClass::Island`):** A block rendered by a platform-native view receiving a bounded, `untrusted: true` property snapshot and declaring a mandatory fallback for platforms lacking that island (`ADR R06`).
- **Style role:** Closed semantic styling identifier (`block.*`, `inline.*`, `decoration.*` in `contracts/style/roles.json`) resolved against `contracts/tokens/tokens.json` (`ADR R08`).
- **Design A:** Rendering strategy where the SDK owns text shaping, line breaking, and canvas painting. Rejected in ADR S02.
- **Design B:** Rendering strategy where Rust emits a platform-neutral view model + incremental deltas and each platform renders via native text widgets. Accepted in ADR S02.
- **Walking skeleton:** End-to-end execution of trivial conformance vectors (`contracts/vectors/skeleton/`) proving parity across Rust-native and host bindings.
- **PositionKey:** Base-62 ASCII fractional ordering key (`<= 64` bytes) ordering sibling blocks under a parent without full-list renumbering.
- **Composition lock (`INP-002`):** Policy forbidding JS/Rust from overwriting native text input buffers while an OS IME composition is active.
