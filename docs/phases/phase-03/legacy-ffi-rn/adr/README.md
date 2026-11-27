# Phase 03 — Architecture Decision Records (`ADR-F01`–`ADR-F03`, `ADR-R01`–`ADR-R08`)

## FFI ADRs (`bindings/ffi`)
- [`ADR-F01`](ADR-F01-c-abi-opaque-handles-and-owned-buffers.md) — Hand-written `extern "C"` C-ABI with opaque handles & `RavzOwnedBuffer`
- [`ADR-F02`](ADR-F02-compact-delta-wire-format.md) — Compact JSON delta wire format across FFI
- [`ADR-F03`](ADR-F03-panic-fence-and-status-mapping.md) — Panic-fence `catch_unwind` + `RavzStatus` mapping

## React Native SDK ADRs (`packages/react-native`)
- [`ADR-R01`](ADR-R01-textinput-native-surface-architecture.md) — React Native `TextInput` / active surface architecture
- [`ADR-R02`](ADR-R02-synchronous-cpp-jsi-hostobject.md) — Synchronous C++ JSI `HostObject` over async bridge
- [`ADR-R03`](ADR-R03-composition-lock-and-commit-diff.md) — Composition-active lock & commit-on-end minimal diff
- [`ADR-R04`](ADR-R04-loop-guarded-utf16-selection-sync.md) — Loop-guarded UTF-16 selection sync & cross-block selection model
- [`ADR-R05`](ADR-R05-usesyncexternalstore-and-frequency-overlays.md) — `useSyncExternalStore` per-block store & frequency-separated overlays
- [`ADR-R06`](ADR-R06-tier1-baseline-vs-gated-layout-index.md) — Tier 1 baseline vs gated `src/layout-index/` editable virtualization
- [`ADR-R07`](ADR-R07-light-dark-theme-tokens.md) — Light/dark `EditorTheme` token structure
- [`ADR-R08`](ADR-R08-per-block-error-boundary-and-fallback.md) — Per-block `ErrorBoundary` & inert unknown-block fallback
