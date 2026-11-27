# Phase 03 — Operations, Verification & Honest Hardware Matrix

## 1. Automated Verification Commands (`make check && make bench`)

| Suite | Command | Verified Scope |
| --- | --- | --- |
| Zero-dependency audit | `./tools/arch-check/verify-zero-deps.sh` | Zero external Rust crates + `packages/react-native/package.json` `dependencies: {}` & `devDependencies: {}` |
| Architecture & ABI parity | `./tools/arch-check/verify-architecture.sh` | Core `#![forbid(unsafe_code)]`, FFI `catch_unwind` + `ravz_ffi.h` 16-symbol exact parity, TS `exports` isolation |
| C++17 ASan / LSan Leak Suite | `./target/host-tests/ffi_jsi_asan_test` | Null/UTF-8/mode guards, panic-fence probe (`FFI-PANIC-CAUGHT`), compact delta sizing, **1,000 lifecycles + 10,000 dispatches with 0 leaks** |
| JSI/FFI Conformance Suite | `node tests/conformance/react-native/run-jsi-conformance.mjs` | Runs JSON conformance vectors through TypeScript -> N-API `libravz_ffi.a`: rich-text/UTF-16 (9), serialization (11), editor-tx (3), IME (3), multilingual sample (1) |
| RN Store / Adapter / Layout Suite | `node --test tests/conformance/react-native/react_native_sdk.test.mjs` | `RND-001` 1,000-block **0-rerender** proof, `INP-002` IME lock, `INP-003` selection loop guard, `LAY-001`/`LAY-002`, `A11Y-001`, theme schema parity, clipboard slice |
| Host Release FFI + Store Benchmarks | `make bench` | `ravz-core-bench`, `ravz-ffi-bench` (100–50,000 blocks), `bench_store_and_bridge.mjs` (`100`–`10,000` blocks) |

---

## 2. Honest Device, Keyboard IME & Accessibility Support Matrix

> **Honesty Rule:** Only environments directly executed on real hardware or host toolchains are marked **Verified**. Mobile physical-device measurements are tracked explicitly as **Pending Hardware Run** until executed on target Android/iOS hardware (host machine runs Linux `x86_64` with 0 attached `adb` devices and no macOS/Xcode toolchain).

| Capability / Environment | Test Method | Observed Status | Notes |
| --- | --- | --- | --- |
| **Linux Host C-ABI (`libravz_ffi.{a,so}`)** | `cargo test` + C++17 ASan/LSan | **Verified** | 0 leaks across 1,000 lifecycles + 10,000 dispatches; `p95 = 18.74 µs` at 50k blocks |
| **Linux Host JS <-> FFI <-> `EditorStore`** | Node `v26.10.0` N-API addon | **Verified** | `p95 = 0.0160 ms` at 10k blocks; **0 / 999** unaffected blocks notified |
| **Android NDK / Gradle / CMake Build** | `tools/build/build-android.sh` | **Build Wiring Authored; Pending NDK Run** | Requires `ANDROID_NDK_HOME` + Android Rust targets installed |
| **iOS Podspec / ObjC++ / XCFramework** | `tools/build/build-ios.sh` | **Build Wiring Authored; Pending macOS Run** | Requires macOS + Xcode + Apple Rust targets |
| **Android Gboard / Samsung IME** | `InputController` + `TextInput` | **Pending Hardware Run** | Core `INP-002`/`CMP-*` contracts verified via FFI conformance; real IME testing pending device |
| **iOS English / CJK / Arabic Keyboards** | `InputController` + `writingDirection` | **Pending Hardware Run** | `INP-002`, RTL directionality, and ZWJ emoji diffs unit-tested on host |
| **VoiceOver (iOS) / TalkBack (Android)** | `AccessibilityProps` (`A11Y-001`) | **Pending Hardware Run** | Roles, states, labels, and announcements unit-tested on host; screen-reader pass pending device |
| **Mobile Scroll FPS & Typing-to-Render p95** | Android Perfetto / Xcode Instruments | **Pending Hardware Run** | Triggers Tier 2 `src/layout-index/` default promotion per `ADR-R06` if `p95 > 50 ms` or `< 55 FPS` |

---

## 3. Running Mobile Hardware Profiling (When Devices Are Attached)

1. Build native Android libraries: `export ANDROID_NDK_HOME=... && ./tools/build/build-android.sh`.
2. Build `apps/example-react-native-bare/` in Release mode on a representative lower-end Android device and supported iOS device (`build-ios.sh` on macOS).
3. Load the 1,000-block synthetic document and record Perfetto/Systrace + Xcode Core Animation frame timings while typing rapidly and scrolling fast.
4. If Tier 1 breaches `p95 < 50 ms` typing-to-render or drops below `55 FPS` scroll smoothness, enable `virtualization="layout-index"` as default per `ADR-R06`.
