# Spike S-4 — Flutter Route (`spikes/flutter-route`)

- **Question:** What are the viable routes to expose Rust core + native editing views to Flutter (`dart:ffi` over `bindings/ffi` C-ABI vs `flutter_rust_bridge` vs Platform Views)?
- **Hypothesis (H-N):** Direct `dart:ffi` against `bindings/ffi/include/ravz_ffi.h` preserves zero external Rust crates; Platform Views incur composition/keyboard/accessibility overhead that must be measured on real devices before Phase 9.
- **Method:** Human-runnable protocol: wire `dart:ffi` dynamic library loading against `libravz_ffi.{so,dylib,xcframework}`, run skeleton vectors, benchmark W1/W2, and test a Platform View hosting native text input.
- **Pass/Fail Criteria:** Skeleton vectors identical to Rust-native report; W1/W2 latency and Platform View keyboard/accessibility behavior recorded.
- **Time Box:** 2 days.
- **Environment Needs:** Flutter SDK 3.x+, Dart SDK 3.x+, Android NDK / Xcode.
- **Status:** Not executed in this environment (no Flutter or Dart SDK installed).
