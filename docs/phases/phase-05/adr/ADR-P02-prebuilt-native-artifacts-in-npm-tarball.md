# ADR-P02: Prebuilt Android `.so` ABIs & iOS `XCFramework` Inside npm Tarball

- **Status:** Accepted (Phase 05)
- **Context:** React Native consumers (starting with Tally) cannot be required to install a Rust toolchain, Cargo, or Android NDK cross-compilers just to run `npm install`. Previously `CMakeLists.txt` and `RavzSdk.podspec` pointed outside the package via `../../..` monorepo paths.
- **Decision:** Package self-contained `cpp/include/ravz_ffi.h`, compiled `dist/*.js` + `dist/*.d.ts`, `RavzSdk.podspec`, Android CMake resolution preferring `prebuilt/android/<abi>/libravz_ffi.so`, and iOS `prebuilt/ios/RavzFfi.xcframework` directly inside the `.tgz` tarball.
- **Consequences:** Consuming apps install `@ravz/react-native` cleanly with zero Rust toolchain and zero monorepo access. Future Kotlin/Swift packages in Part 6 reuse the same `tools/build/build-{android,ios}.sh` outputs.
- **When to Revisit:** If distribution scales past npm tarball limits (~6 MiB) and moves to Maven Central / SwiftPM binary targets.
