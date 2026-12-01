# ADR-B03: Lossless Decimal-String `64`/`128`-Bit Wire IDs & Negotiated Offset Units

- **Status:** Accepted (`2026-12-01`)
- **Owners:** Boundary Protocol (`contracts/protocol/`, `crates/ravz-api`)
- **Implements:** `BND-012`, `BND-013`, `BND-014`

## Context
Rust represents `HandleId`, `epoch`, `seq`, `revision`, `seed`, and `timestampMs` as `u64` and `BlockId` as non-zero `u128`. JavaScript `Number` (IEEE-754 double) silently corrupts integers above `2^53 - 1` (`9,007,199,254,740,991`), and standard `JSON.stringify` throws on `BigInt`. Separately, Rust indexes strings in UTF-8 bytes while JS (`@ravz/core`), Kotlin/JVM, Objective-C/`NSString`, and Dart index strings in UTF-16 code units, and Swift `String.UnicodeScalarView` can operate on Unicode scalar values.

## Decision
1. **Decimal-string wire encoding for all `>= 64`-bit integers (`BND-014`):** Every `HandleId`, `BlockId`, `epoch`, `seq`, `revision`, `seed`, and `timestampMs` crosses the JSON wire as an ASCII decimal string (`^[0-9]+$`). Small bounded counts (`WireOffset.value`, `BoundaryLimits`) remain `u32`/safe JSON integers (`<= 2^31 - 1`), and IEEE-754 floats are banned across all boundary messages (`BND-013`).
2. **Explicit unit-tagged offsets (`BND-012`):** Every wire offset carries `{ unit: "utf8" | "utf16" | "scalar", value: u32 }`, and `CreateConfig.offsetUnit` configures the unit emitted by `RenderSession` in outbound `SelectionView` and `PatchOp::TextEdit` payloads (`utf16` default in `@ravz/core`).
3. **Boundary-entry conversion & rejection:** `ravz-api` converts inbound UTF-16 or scalar offsets to validated UTF-8 byte offsets before calling `ravz-editor`, rejecting mid-surrogate UTF-16 offsets (`TXT-INVALID-UTF16-OFFSET`) and mid-codepoint UTF-8 offsets (`TXT-INVALID-UTF8-BOUNDARY`) with zero state mutation (`BND-009`). `@ravz/core` rejects lone UTF-16 surrogates in JS strings before crossing.

## Consequences
- Zero precision loss across V8, JavaScriptCore, Hermes, JVM, Swift, and Dart VM/Web, verified with `> 2^53` seeds/IDs in `api-units-002` and `hostile-bnd-above-max-safe-integer-013`.
- Platform adapters never perform ad-hoc UTF-8 scanning over full block text on every keystroke.

## When to Revisit
Never expected within JSON wire protocol `1.x`.
