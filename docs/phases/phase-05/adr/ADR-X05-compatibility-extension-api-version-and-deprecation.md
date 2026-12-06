# ADR-X05: Independent `extensionApiVersion` & Executed Cross-Language Deprecation Policy

**Purpose:** Govern extension host SemVer compatibility independently of wire framing and enforce a mechanically verified deprecation lifecycle (`§7.2`, `§14`, amends `ADR-S06`).

- **Status:** Accepted (`2026-12-06`)
- **Owners:** `contracts/versions.json`, `contracts/api/deprecations.json`, `tools/api-snapshot/test-deprecation-dry-run.mjs`
- **Related:** `ADR-S06`, `ADR-X04`

## Context
The boundary wire protocol (`protocolVersion = "1.0"`) and the extension contribution contract (`extensionApiVersion = "1.0.0"`) evolve at different cadences. Furthermore, written deprecation policies routinely rot unless tested end-to-end against real compilers and SemVer diff classifiers before the first real deprecation occurs.

## Decision
1. **Dedicated `extensionApiVersion` (`1.0.0`):** Added to `contracts/versions.json` and generated into Rust (`CURRENT_EXTENSION_API_VERSION`), TypeScript (`EXTENSION_API_VERSION`), Swift, Kotlin, and Dart. Manifests declare `ravzApi` SemVer ranges checked at registration (`EXT-004`).
2. **Freeze-Candidate vs Public Beta Lock (`[Default-D3]`):** `0.1.0` snapshots establish the Phase 5 Freeze Candidate; contractual SemVer 2.0 lock (`public-beta-semver-locked`) begins at Public Beta (`Phase 11`).
3. **Structured Deprecation Contract (`contracts/api/deprecations.json`):** Every deprecated `stable` symbol must carry both native language deprecation attributes (`#[deprecated]`, `/** @deprecated */`, `@available(*, deprecated)`, `@Deprecated`) and a registry record (`symbol`, `languages`, `since`, `removeNoEarlierThan`, `replacement`, `migrationNote`, `diagnosticCode`).
4. **Two-Minor Minimum Window & Major Removal Gate:** A deprecated `stable` symbol cannot be removed prior to `removeNoEarlierThan` (at least `2` minor releases + next major boundary). `classifySnapshotDiff` blocks early removal with `PREMATURE_DEPRECATION_REMOVAL`.
5. **Executed Dry-Run Proof (`test-deprecation-dry-run.mjs`):** Every `make check` run executes a 4-stage sandbox dry-run (`0.1.0 -> 0.2.0 deprecate + real rustc --error-format=json warning verification -> 1.1.0 blocked removal -> 2.0.0 planned major removal`) without leaving test symbols in production packages.

## Alternatives Considered
- **Coupling `ravzApi` to `protocolVersion`:** Rejected because additive contribution capabilities (`1.1.0`) should be targetable by extensions without bumping the carrier framing protocol.
- **Shipping a Permanent Dummy Deprecated Symbol in Production `ravz-api`:** Rejected to avoid polluting user autocomplete; isolated sandbox execution proves the exact same toolchain and compiler path cleanly.

## Consequences
- Deprecation warnings, non-breaking `DEPRECATION_ADDED` classification, and removal-window enforcement are continuously verified in CI.

## When to Revisit
At Phase 11 Public Beta when transitioning `freezeStatus` to `"public-beta-semver-locked"`.
