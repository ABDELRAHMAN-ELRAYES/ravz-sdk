# ADR-D08: Explicit Domain Error Enums with Stable String Error Codes

- **Status:** Accepted
- **Date:** 2026-03-01
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 01 — `crates/ravz-doc/src/model/error.rs`, `crates/ravz-doc/src/richtext/error.rs`, `contracts/errors/codes.json`, `docs/invariants.md`

## Context

`ravz-doc` errors cross C-ABI / WASM / JSI boundaries into TypeScript, Swift, Kotlin, and Dart, and are asserted by language-neutral JSON conformance vectors. Relying on human-readable error strings breaks programmatic handling when wording changes, while external macro crates (`thiserror`, `anyhow`) are forbidden by `SYS-ADR-001`.

## Decision

1. **Explicit Typed Enums:** Define `RichTextError` and `DocumentError` manually implementing `Display` and `std::error::Error` with zero macro dependencies.
2. **Stable Domain-Prefixed Codes:** Expose `pub const fn code(&self) -> &'static str` returning immutable domain-prefixed identifiers (`ID-*`, `STR-*`, `ORD-*`, `SCH-*`, `TXT-*`, `SER-*`).
3. **Contract Registry & Doc Parity:** Register every code in `contracts/errors/codes.json` and generate `docs/invariants.md` via `tools/contracts-check/gen-invariants-doc.mjs --check` to prevent silent drift between code and documentation.

## Alternatives Considered

- **`anyhow::Error` or `Box<dyn Error>`:** Rejected because external crates are banned (`SYS-ADR-001`) and type-erased errors lose exhaustive matching and stable machine codes.
- **Numeric integer error codes only:** Rejected because opaque integers are hard to diagnose in logs, conformance vectors, and cross-team incident reports compared to self-describing domain prefixes (`STR-CYCLE-DETECTED`).

## Consequences

- **Positive:** Exhaustive compile-time matching in Rust, stable programmatic FFI/conformance contracts, zero macro compile overhead, and automated doc parity.
- **Negative:** Adding a new error variant requires updating the enum, `Display`, `code()`, and `contracts/errors/codes.json`.
- **Trade-offs:** Minor boilerplate in exchange for rock-solid cross-language error stability.

## When to Revisit

Extend with downstream prefixes (`TX-*`, `CMD-*`, `SEL-*`, `MAP-*`, `CMP-*`, `HIS-*`, `EXT-*`, `FFI-*`) in Phases 2–4 while keeping Phase 1 codes immutable.

## Related Decisions & Docs

- [SYS-ADR-001](../../../adr/SYS-ADR-001-pure-rust-std-zero-external-deps.md)
- [SYS-ADR-005](../../../adr/SYS-ADR-005-language-neutral-contracts-and-conformance.md)
- [Generated Invariant Catalog](../../../invariants.md) | [Phase 01 Specification](../specification.md)
