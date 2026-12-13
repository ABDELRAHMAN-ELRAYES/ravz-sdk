# S05 — Repository Layout, Tooling, and Distribution Strategy

- **Status:** Accepted
- **Date Verified:** 2026-11-26

## Context
Engine crates, wire contracts, C-ABI/WASM bindings, and platform packages must evolve in lockstep while remaining independently consumable per platform.

## Decision
- **Monorepo:** Single repository (`crates/`, `bindings/ffi/`, `contracts/`, `packages/{react,react-native}/`, `apps/`, `tools/`, `tests/`, `spikes/` excluded from Cargo workspace).
- **Task Entry Points:** `Makefile` (`make phase0-check`, `make check`, `make bench`, `make stress`, `make release-dry-run`).
- **JS Tooling:** Zero external runtime/dev dependencies inside published SDK packages (`packages/react`, `packages/react-native`); Node ESM scripts (`tools/*`) require no third-party packages; `tsconfig.base.json` pins strict compiler flags.
- **SwiftPM Note:** When native iOS SwiftPM distribution launches (Phase 6), a root `Package.swift` (or dedicated binary mirror repo pointing at `RavzFfi.xcframework` release URL + checksum) will be added because SwiftPM requires `Package.swift` at repository root.

## Consequences
- Single atomic PRs keep Rust core, contracts, and TS wrappers synchronized.

## When to Revisit
- When Phase 6 adds native SwiftPM / Maven Central / pub.dev distribution pipelines.
