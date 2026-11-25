# ADR-D08: Explicit Domain Error Enums with Stable String Error Codes

- **Status:** Accepted
- **Phase:** Phase 01 (`crates/ravz-doc/src/richtext/src/error.rs`, `crates/ravz-doc/src/error.rs`)

## Context

Cross-language bindings (C-ABI, TypeScript, Kotlin, Swift, Dart) and language-neutral JSON conformance vectors need stable, programmatic error identifiers without macro crates (`thiserror`/`anyhow`).

## Decision

Implement `RichTextError` and `DocumentError` as explicit Rust enums manually implementing `Display` and `std::error::Error`, with `const fn code(&self) -> &'static str` returning stable domain-prefixed codes (`ID-*`, `STR-*`, `ORD-*`, `SCH-*`, `TXT-*`, `SER-*`).

## Consequences

- **Positive:** Zero macro compile overhead, stable FFI/conformance error contracts, and exhaustive pattern matching.
- **Negative:** Boilerplate `Display` arms when adding new error variants.

## When to Revisit

Extend with editor/FFI prefixes (`TX-*`, `CMD-*`, `SEL-*`, `MAP-*`, `CMP-*`, `HIS-*`, `EXT-*`, `FFI-*`) in Parts 2–3.
