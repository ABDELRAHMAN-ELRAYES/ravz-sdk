# Spike S-2 — Native Mobile FFI / UniFFI Boundary (`spikes/uniffi-boundary`)

- **Question:** Can one Rust core be exposed to Swift and Kotlin with acceptable stripped binary size, call latency, panic safety, and packaging (XCFramework / AAR), comparing hand-written pure-`std` C-ABI (`bindings/ffi`) vs UniFFI?
- **Hypothesis (H-B):** Coarse-grained batched C-ABI calls with `catch_unwind` panic fences satisfy safety and latency without external UniFFI proc-macro/MPL-2.0 dependency overhead; UniFFI remains a documented alternative if zero-dep policy is ever relaxed.
- **Method:** Measure host C-ABI (`ravz-ffi-bench`) as Linux baseline; provide human-runnable XCFramework (`tools/build/build-ios.sh`) and Android AAR/ABI (`tools/build/build-android.sh`) protocol for macOS/NDK hosts.
- **Pass/Fail Criteria:** Skeleton vectors identical on Swift & Kotlin; panic caught as typed error without host unwind; 10,000 create/dispose leak check; stripped per-ABI sizes recorded.
- **Time Box:** 2 days.
- **Environment Needs:** macOS + Xcode 15+ (SwiftPM/XCFramework), Android NDK r26+ + Gradle/Kotlin.
- **Status:** Not executed in this environment (Linux x86_64 host lacks Xcode, Swift, Kotlin, and Android NDK).
