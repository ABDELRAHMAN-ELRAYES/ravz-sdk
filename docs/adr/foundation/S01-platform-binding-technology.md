# S01 — Platform Binding Technology per Target

- **Status:** Accepted with unproven assumptions (Web & RN host proven; Swift/Kotlin/Flutter device runs pending)
- **Date Verified:** 2026-11-26

## Context
Ravz SDK targets Web, React Native, iOS, Android, and Flutter from one pure-`std` Rust core (`SYS-ADR-001`, `AGENTS.md`).

## Decision
- **Web:** Pure-`std` `wasm32-unknown-unknown` (`bindings/ffi` → `packages/react/wasm/ravz_ffi.wasm`, 0 host imports, no `wasm-bindgen`).
- **React Native:** Synchronous C++17 JSI `HostObject` over hand-written `extern "C"` C-ABI (`bindings/ffi/include/ravz_ffi.h`, `packages/react-native/cpp/`).
- **Native iOS / Android (Phase 6):** Hand-written C-ABI (`bindings/ffi`) wrapped by thin Swift (`RavzFfi.xcframework`) and Kotlin/JNI (`libravz_ffi.so`) facades. UniFFI (MPL-2.0) is rejected under the current zero-external-dep policy (`SYS-ADR-001`), retained as fallback only if zero-dep policy is lifted.
- **Flutter (Phase 6):** Direct `dart:ffi` over `bindings/ffi/include/ravz_ffi.h`; Platform Views deferred until S-4 device benchmarks complete.

## Evidence
- S-1 (`tests/perf/baselines/phase0-wasm-baseline.json`): `ravz_ffi.wasm` = `234,990 B` brotli, 0 host imports, W4 p95 `0.051 ms`, 0 B linear memory growth across 200 cycles.
- S-3 (`make rn-test`): `ffi_jsi_asan_test` passes 1,000 lifecycles + 10,000 dispatches with 0 ASan/LSan leaks; `run-jsi-conformance.mjs` passes all vectors.
- S-2, S-4: Not executed on Linux host (no Xcode/NDK/Flutter SDK).

## Consequences
- Zero external crates in Rust core/FFI; identical C-ABI header across RN, Swift, Kotlin, and Dart.
- Hand-maintained wire codecs require strict conformance vector parity (`contracts/vectors/`).

## When to Revisit
- If S-2/S-4 device runs show hand-written Swift/Kotlin/Dart wrappers become a maintenance bottleneck, or if `SYS-ADR-001` is relaxed to allow UniFFI.
