# `ravz-core` (Android Kotlin Module — Experimental Phase 4)

Purpose: Generated protocol data types (`dev.ravz.core.generated`) plus thin `AutoCloseable` lifecycle/error wrapper (`RavzEditor.kt`) and R8/ProGuard consumer rules (`consumer-rules.pro`) over `libravz_uniffi.so` (`Phase 4 §14.2`, `§14.4`).

- **Stability Tier:** `experimental` (no `stable` exports until Phase 5).
- **16 KB Page-Size Alignment:** Native `.so` libraries link with `-Wl,-z,max-page-size=16384` and `useLegacyPackaging = false`.
- **Scope:** No Android `View`, Jetpack Compose, `InputConnection`, or Kotlin `Flow` (owned by Phase 8).
