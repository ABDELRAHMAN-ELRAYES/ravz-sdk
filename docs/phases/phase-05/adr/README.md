# Phase 05 — Architecture Decision Records (`ADR-P01`–`ADR-P07`)

- [`ADR-P01`](ADR-P01-ratified-ci-performance-and-size-budgets.md) — Ratified CI Performance & Binary-Size Budgets
- [`ADR-P02`](ADR-P02-prebuilt-native-artifacts-in-npm-tarball.md) — Prebuilt Android `.so` ABIs & iOS `XCFramework` Inside npm Tarball
- [`ADR-P03`](ADR-P03-abi-versioning-vs-platform-semver.md) — Core `ffiAbiVersion` vs. Platform Package Semver Compatibility Guard (`FFI-ABI-MISMATCH`)
- [`ADR-P04`](ADR-P04-release-lto-stripping-and-unwind-tradeoffs.md) — Full LTO, Symbol Stripping, Path Remapping & Mandatory `panic = "unwind"`
- [`ADR-P05`](ADR-P05-stress-and-ffi-soak-acceptance-thresholds.md) — 50k-Block Stress & 100k-Op FFI Memory-Soak Acceptance Criteria
- [`ADR-P06`](ADR-P06-standalone-consumer-verification-gate.md) — Mandatory Isolated `.tgz` Standalone Consumer Verification Gate (`REL-003`)
- [`ADR-P07`](ADR-P07-compact-parent-patches-delta-encoding.md) — Compact `O(touched)` `parentPatches` FFI Delta Optimization for Large Parents
