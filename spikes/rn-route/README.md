# Spike S-3 — React Native Route (`spikes/rn-route`)

- **Question:** What are the viable routes to expose Rust core + native editing views to React Native (synchronous C++ JSI HostObject vs Fabric native view wrapping)?
- **Hypothesis (H-N):** Synchronous C++ JSI HostObject over `bindings/ffi` C-ABI (`packages/react-native/cpp/`) provides sub-millisecond edits with React Native's native `TextInput`; custom Fabric view wrapping is evaluated if RN `TextInput` IME/selection edge cases fail on physical devices.
- **Method:** Verify C++17 ASan/UBSan JSI harness (`ffi_jsi_asan_test`) + N-API real-FFI conformance (`run-jsi-conformance.mjs`) + Expo autolinking (`apps/example-react-native`); supply device runbook for Android/iOS Dev Client.
- **Pass/Fail Criteria:** End-to-end batch call + patch streaming + 0 ASan/LSan leaks on 1,000 lifecycles / 10,000 dispatches; Expo Dev Client autolinking verified on Android & iOS.
- **Time Box:** 2 days.
- **Environment Needs:** Node.js + g++ ASan (host), Android NDK / Xcode (device).
- **Status:** Partially executed (host C++ JSI/ASan, N-API conformance, and Expo prebuild autolinking verified; physical Android/iOS device execution pending NDK/Xcode).
