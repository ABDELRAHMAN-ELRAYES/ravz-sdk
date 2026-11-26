# Ravz SDK — Platform Support Matrix

Honest record of every platform target, verification status, evidence link, and unverified gaps as of `2026-11-26`.

| Platform | Target / Binding | Minimum Target (Proposed, ADR S07) | Status | Verified Here | Unverified / Pending | Evidence |
| --- | --- | --- | --- | --- | --- | --- |
| **Rust Core** | `x86_64-unknown-linux-gnu` (`std` only) | MSRV 1.75 (tested on 1.100.0) | **Verified** | Full unit, property (1,050 seeds), conformance, stress (50k blocks) | Tier-2 mobile target builds on this host | `make check`, `make bench` |
| **Web (WASM)** | `wasm32-unknown-unknown` (`packages/react`) | ES2022 + WebAssembly (Chrome 115+, Firefox 115+, Safari 16.4+) | **Verified on Node; browser manual matrix pending** | Pure-`std` WASM (0 host imports, 229 KiB brotli), 4/4 skeleton parity, W1–W5 baselines, 200-cycle 0 B growth | Multi-browser CJK/mobile Safari IME manual matrix | `tests/perf/baselines/phase0-wasm-baseline.json`, `make web-test` |
| **React Native** | C++17 JSI over `bindings/ffi` (`packages/react-native`) | RN >= 0.74, React >= 18.2, Android API 24+, iOS 14+ | **Host Verified; Device Pending** | C++17 ASan/UBSan (1k lifecycles / 10k dispatches, 0 leaks), N-API JSI conformance, Expo Android/iOS autolinking | Physical Android/iOS device APK/IPA run (no NDK/Xcode on host) | `make rn-test`, `apps/example-react-native` |
| **Native iOS** | C-ABI + Swift (`RavzFfi.xcframework`) | iOS 16+, Swift 5.9+ | **Unverified** | C-ABI header & host parity | XCFramework build, SwiftPM consumption, S-5 physical iPhone 17-row checklist | `spikes/uniffi-boundary/`, `spikes/mobile-text-input-ios/` |
| **Native Android** | C-ABI + Kotlin/JNI (`libravz_ffi.so`) | Android API 24+, Kotlin 1.9+ | **Unverified** | C-ABI header & host parity | NDK ABI build (`arm64-v8a`, `armeabi-v7a`, `x86_64`), S-6 physical device Gboard/OEM checklist | `spikes/uniffi-boundary/`, `spikes/mobile-text-input-android/` |
| **Flutter** | `dart:ffi` over `ravz_ffi.h` | Flutter 3.19+, Dart 3.3+ | **Unverified** | C-ABI header & host parity | Dart FFI runner, Platform Views keyboard/a11y testing | `spikes/flutter-route/` |
