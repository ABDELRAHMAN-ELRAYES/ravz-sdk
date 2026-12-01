# ADR-B05: Native Packaging, 16 KB ELF Alignment, R8 Rules, `PrivacyInfo.xcprivacy` & `Package.swift`

- **Status:** Accepted (`2026-12-01`)
- **Owners:** Build & Native Modules (`Package.swift`, `native/ios`, `native/android`, `tools/build`)
- **Implements:** `ADR-S05`, `ADR-S09`, `Phase 4 §14.3–§14.4`, `§17`

## Context
Apple App Store submissions require a `PrivacyInfo.xcprivacy` manifest inside third-party SDK bundles/XCFrameworks, and SwiftPM requires a root `Package.swift`. Google Play / Android 15+ mandates `16 KB` (`0x4000`) ELF `LOAD` segment alignment for all native `.so` libraries, and Android release builds with R8 full mode strip reflection-accessed JNA `Structure` fields unless consumer ProGuard rules are embedded inside the `.aar`.

## Decision
1. **iOS / SwiftPM layout:** Root `Package.swift` declares `RavzCore` (`native/ios/Sources/RavzCore`, bundling `PrivacyInfo.xcprivacy` with `NSPrivacyTracking = false` and empty `NSPrivacyAccessedAPITypes`) backed by local `dist/ios/RavzCoreFFI.xcframework` (`ios-arm64` + universal `ios-arm64_x86_64-simulator` built by `tools/build/build-xcframework.sh`).
2. **Android / Gradle AAR layout:** `native/android/ravz-core` packages `dev.ravz.core`, `useLegacyPackaging = false`, `consumer-rules.pro` keeping `RavzUniffiBridge` and JNA `Structure`/`Callback` members, and JNI libraries linked with `-Clink-arg=-Wl,-z,max-page-size=16384 -Clink-arg=-Wl,--build-id=none`.
3. **Reproducible `dist/` pipeline:** `tools/build/build-phase4-dist.sh` strips debug symbols into separate `.debug` artifacts, applies `--remap-path-prefix=${ROOT_DIR}=/ravz-sdk`, verifies zero leaked workstation paths via `strings`, and emits `dist/{manifest.json,size-report.json,SHA256SUMS}`. `tools/build/verify-reproducibility.sh` verifies bit-for-bit identical SHA-256 outputs across two clean builds from distinct symlinked workspace roots.

## Consequences
- Verified on Linux x86_64: `readelf -lW dist/native-linux/libravz_uniffi.so` confirms `0x4000` (`16,384`-byte) alignment on all 4 `LOAD` segments, `DT_NEEDED` contains only `libgcc_s.so.1`/`libc.so.6`/`ld-linux`, and `nm -D` exports exclusively the 10 `ravz_uniffi_*` symbols.
- Stripped x86_64 `libravz_uniffi.so` measures `1,725,936 B` raw (`734,321 B` gzip), documented honestly in `budget-reconciliation.md`.

## When to Revisit
In Phase 11 when publishing signed release artifacts and switching root `Package.swift` to URL+checksum binary targets.
