# ADR-X04: Three-Tier Public API Classification & Automated Five-Language Snapshot Guard

**Purpose:** Prevent accidental public exports, unreviewed breaking changes, and internal/third-party type leaks across all five shipped language surfaces (`§12`, `§13`).

- **Status:** Accepted (`2026-12-06`)
- **Owners:** `contracts/api/`, `tools/api-snapshot/`, `.github/workflows/api-snapshot.yml`, `docs/api-review-log.md`
- **Related:** `ADR-S06`, `ADR-S10`, `ADR-B01`, `ADR-B06`

## Context
Ravz exposes public APIs across five languages (`ravz-api` Rust, `@ravz/core` TypeScript, `RavzCore` Swift, `dev.ravz.core` Kotlin, and `ravz_protocol_types` Dart). Without automated multi-language surface extraction and tier enforcement, internal implementation modules (`ravz_api::batch`, `RavzUniffiBridge`, `@ravz/wasm` carrier types) or silent signature breaks can ship unnoticed.

## Decision
1. **Mandatory Three-Tier Classification (`contracts/api/tiers.json`):** Every exported symbol in all 5 surfaces is classified as `stable`, `experimental`, or `internal`. Unannotated public symbols fail CI (`UNANNOTATED_PUBLIC_SYMBOL`).
2. **Three-Way Tier Agreement:** Source annotations (`/// @tier`, `/** @tier */`, `@file-tier`), runtime manifests (`EXPORT_MANIFEST`, `CORE_EXPORT_MANIFEST`), and `contracts/api/tiers.json` must match 100% (`TIER_MISMATCH`).
3. **Transitive Declaration Extraction & Leak Prevention (`extractors.mjs`):**
   - TypeScript declarations are emitted via pinned `tsc 4.9.5 --declaration --emitDeclarationOnly` and walked transitively from `index.d.ts`, mechanically proving zero `./internal/*` and zero `@ravz/wasm` or third-party imports appear in public `.d.ts` files (`THIRD_PARTY_TYPE_LEAK`).
   - `stable` signatures are checked for word-boundary references to `internal` symbols (`INTERNAL_TYPE_IN_STABLE_SIG`).
4. **Drift Classification & Review Ledger (`verify-snapshots.mjs`):**
   - Distinguishes `TOOLING_DRIFT` (extractor version mismatch) from `API_CHANGE`.
   - Requires a matching human review entry in `docs/api-review-log.md` (`MISSING_REVIEW_LOG_ENTRY`) for any `stable` addition, deprecation, or removal.
   - Proven by `8` negative sandbox fixtures in `test-snapshot-guards.mjs`.

## Alternatives Considered
- **Rust-Only `cargo-public-api` External Tool:** Violates zero-external-tooling/offline auditability and leaves TypeScript, Swift, Kotlin, and Dart unguarded.
- **Manual PR Checklist Without Committed Snapshots:** Rejected—human review alone misses transitive `.d.ts` and re-export leaks (our automated audit caught `30` accidental exports/leaks in Phase 5).

## Consequences
- `182` symbols (`150` `stable`, `28` `experimental`, `4` `internal`) are locked and documented automatically in `docs/api/*.md` (`internal` omitted).

## When to Revisit
Expand `contracts/api/tiers.json` as Phases 06–09 introduce Web DOM, React Native, native mobile UI, and Flutter `dart:ffi` packages.
