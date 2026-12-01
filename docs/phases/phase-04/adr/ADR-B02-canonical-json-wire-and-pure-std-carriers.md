# ADR-B02: Canonical UTF-8 JSON Wire Encoding & Pure-`std` Zero-Dependency Carriers

- **Status:** Accepted (`2026-12-01`)
- **Owners:** Runtime, Web & Native Bindings (`crates/ravz-api/src/protocol`, `bindings/wasm`, `bindings/uniffi`)
- **Implements:** `SYS-ADR-001`, `SYS-ADR-005`, `ADR-S01`, `ADR-S08`, `ADR-S09`, `BND-010`, `BND-013`, `BND-016`

## Context
`SYS-ADR-001` and `./tools/arch-check/verify-zero-deps.sh` strictly forbid any external crate (`crates.io` or `git`) in `Cargo.toml`/`Cargo.lock` and any external npm dependency in SDK `package.json` manifests. External FFI generators such as `wasm-bindgen` (MIT/Apache-2.0 with proc-macro graph) and `uniffi` (`MPL-2.0` crate graph) violate the zero-external-dependency gate, while bespoke binary wire formats complicate schema validation, debugging, and forward-compatible evolution before profiling justifies them.

## Decision
1. **Canonical float-free UTF-8 JSON wire protocol (`v1.0`):** Boundary envelopes, requests, results, events, and errors use bounded iterative JSON (`parse_json_bounded`, max depth `32` by default) validated against Draft 2020-12 schemas under `contracts/schemas/v1/boundary/*.schema.json`. Inbound host-to-core messages enforce strict known-key validation (`additionalProperties: false`, `BND-010`), while outbound core-to-host decoders ignore unknown fields for forward compatibility (`BND-015`). Binary document payloads use RFC 4648 Base64 (`documentBytesBase64`).
2. **Pure-`std` WASM carrier (`bindings/wasm` + `@ravz/wasm`):** Compiles directly to `wasm32-unknown-unknown` with `-C opt-level=z -C strip=symbols`, importing only three narrow `ravz_host` callbacks (`ravz_host_entropy`, `ravz_host_geometry`, `ravz_host_notify`) and zero WASI/DOM symbols.
3. **Pure-`std` UniFFI-shaped C-ABI carrier (`bindings/uniffi`):** Exposes `#[repr(C)]` `RavzRustBuffer` and `RavzRustCallStatus` (`code: 0 | 1 | 2` + JSON `error_buf`) in pure Rust `std`, consumed identically by Swift (`RavzCore`), Kotlin/JNA (`dev.ravz.core`), C++17 conformance harnesses, and Phase 9 `dart:ffi`.

## Consequences & Measured Evidence
- Zero external Rust crates and zero external npm dependencies (`Apache-2.0 OR MIT` preserved end-to-end).
- `ravz_wasm.wasm` measures **`329,462 B` (`321.7 KiB`) gzip** and **`250,082 B` (`244.2 KiB`) brotli**, comfortably below the `350 KiB` Phase 0 provisional WASM gzip ceiling.
- Minimal crossing latency (`E1`) is **`6.1 µs` p50** on Native C-ABI and **`9.4 µs` p50** on WASM.

## When to Revisit
If Phase 6–8 profiling on `>= 10 MiB` document loads shows JSON wire framing exceeding latency budgets, add an optional `v1.1` length-prefixed binary envelope mode negotiated via `HostHello.requestedCapabilities`.
