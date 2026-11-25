# Phase 05 — Operations, Hardware Profiling Runbook & Release Audit

## 1. Local & CI Verification Gate Commands

| Gate | Command | Enforced Scope |
| --- | --- | --- |
| Core Checks + ASan + RN + Release Check | `make check` | `verify-zero-deps.sh`, `cargo fmt --check`, `clippy --all-targets -D warnings`, `verify-architecture.sh`, `cargo test --workspace`, `conformance`, `ffi_jsi_asan_test`, `rn-test` + `tsc`, `verify-release-package.sh`, `verify-bundle-size.sh` |
| Performance Regression Benchmarks | `make bench` | `ravz-core-bench`, `ravz-ffi-bench`, `bench_store_and_bridge.mjs` (`100..50,000` blocks) |
| Adversarial & Memory Soak Stress Suite | `make stress` | `STRESS-001..005` release stress & 100k C-ABI RSS soak (`ravz-stress-tests`) |
| Packaging & Standalone Consumer Dry-Run | `make release-dry-run` | `pack-react-native.sh`, `verify-bundle-size.sh`, `verify-standalone-consumer.sh` (`/tmp` isolated `.tgz` install, C++ JSI compile, `tsc`, Node ESM smoke) |

## 2. Mobile Hardware Profiling Runbook (Android Perfetto & iOS Instruments)

Because desktop/simulator timings never validate lower-end ARM thermal & GC frame budgets:

1. **Cross-Compile Native Binaries in CI (`.github/workflows/release.yml`) or Mobile Hosts:**
   - Android (`arm64-v8a`, `armeabi-v7a`, `x86_64`): `export ANDROID_NDK_HOME=/path/to/ndk/26.3.11579264 && ./tools/build/build-android.sh`
   - iOS (macOS + Xcode): `./tools/build/build-ios.sh`
2. **Build `apps/example-react-native-bare/` in Release Mode (Hermes Enabled):**
   - Load the 10,000-block synthetic document (`buildSyntheticDemoDocJson(10000)`).
   - Attach [`MobilePerfProfiler`](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/tests/perf/harness/react-native/mobile_profiler.ts) around keystroke dispatch and commit/frame callbacks.
3. **Capture First-Party OS Traces:**
   - **Android (Representative Lower-End Device):** Record 30s typing + fast fling scroll via Android Studio Profiler / `perfetto` (`FrameTimeline` / `Choreographer#doFrame` `16.67 ms` budget).
   - **iOS (Supported Physical iPhone):** Record 30s typing + scroll via Xcode Instruments (**Time Profiler**, **Core Animation FPS**, and **Allocations/Leaks**).
4. **Validate & Record Baselines Honestly:**
   - Validate exported trace JSON: `node tools/release/record-device-profile.mjs device-trace.json` (fails loudly if `PERF-002 >= 50 ms`, `PERF-003 !== 0`, or `PERF-004 < 55 FPS`).
   - Record exact device model, OS version, build mode, and measured percentiles into [`tests/perf/baselines/RESULTS.md`](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/tests/perf/baselines/RESULTS.md).

## 3. Standalone Consumer Pre-Publish Checklist (`REL-003`)

- [x] Zero external runtime crates in `Cargo.lock` and `dependencies: {}` + `devDependencies: {}` in `packages/react-native/package.json`.
- [x] C-ABI header synchronized (`bindings/ffi/include/ravz_ffi.h` == `packages/react-native/cpp/include/ravz_ffi.h`).
- [x] Android `CMakeLists.txt` and iOS `RavzSdk.podspec` resolve headers and prebuilts cleanly inside package root with zero `../../` escapes.
- [x] Isolated `/tmp` `.tgz` install, C++17 JSI compile, strict `tsc`, Node ESM custom-block/inline execution, and `FFI-ABI-MISMATCH` guard pass via `make release-dry-run`.
- [ ] Physical lower-end Android & supported iOS release app smoke run captured once target hardware / NDK / macOS runners execute `.github/workflows/release.yml`.
