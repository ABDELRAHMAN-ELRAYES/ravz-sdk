# ADR-B06: Single-Source Protocol & Error Codegen (`tools/codegen/generate.mjs`)

- **Status:** Accepted (`2026-12-01`)
- **Owners:** Contracts & Codegen (`tools/codegen/generate.mjs`, `contracts/manifest.json`)
- **Implements:** `ADR-S10`, `Phase 4 §16`, `BND-015`

## Context
Maintaining hand-written command discriminants, protocol constants, wire enums, and 139 error/invariant codes separately across TypeScript, Swift, Kotlin, and Dart inevitably introduces silent drift and version skew across platforms.

## Decision
1. **Single authoritative contract inputs:** `tools/codegen/generate.mjs` hashes `contracts/versions.json`, `contracts/errors/codes.json`, and all 7 `contracts/schemas/v1/boundary/*.schema.json` files (`input-sha256: 3d22d9bc4577064a`) and deterministically generates:
   - TypeScript: `packages/core/src/generated/protocol.ts` (including `CustomCommandPayloadMap` declaration-merging seam for Phase 5 extensions)
   - Swift: `native/ios/Sources/RavzCore/Generated/RavzProtocolTypes.swift`
   - Kotlin: `native/android/ravz-core/src/main/kotlin/dev/ravz/core/generated/RavzProtocolTypes.kt`
   - Dart: `tools/codegen/generated/dart/ravz_protocol_types.dart`
2. **Forward-compatible unknown error code fallback (`§10.2`):** Every generated language maps unrecognized future error codes from newer core builds to `"unknown"` / `null` `knownCode` while preserving `rawCode` verbatim.
3. **Automated CI drift gate:** `node tools/codegen/generate.mjs --check` is registered in `contracts/manifest.json`, `Makefile` (`phase0-check`), `test-enforcement.mjs`, and `codegen_and_readiness.test.mjs` (which proves `--check` fails on deliberate tampering).

## Consequences
- Zero manual duplication of error codes, protocol constants, or wire enums across all 4 host languages.

## When to Revisit
In Phase 05 when adding plugin command/property TypeScript & native codegen helpers.
