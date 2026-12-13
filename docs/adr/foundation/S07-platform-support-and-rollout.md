# S07 — Platform Support Matrix and Rollout Order

- **Status:** Accepted (confirmed `2026-12-06`: desktop Chromium 115+, Firefox 115+, Safari 16.4+ in v1 supported tier; iOS Safari & Android Chrome best-effort in v1 with documented gaps)
- **Date Verified:** 2026-12-06

## Context
Rollout order and minimum OS/browser versions determine CI targets and support commitments.

## Proposed Decision
- **Tier 1 (Implemented on host/CI; hardware sign-off pending):**
  - Web (`@ravz-sdk/react` over pure-`std` WASM): Chromium 115+, Firefox 115+, Safari 16.4+ (ES2022 + WebAssembly).
  - React Native (`@ravz-sdk/react-native` over C++17 JSI): React Native >= 0.74, React >= 18.2, Android API 24+ (`arm64-v8a`, `armeabi-v7a`, `x86_64`), iOS 14.0+.
- **Tier 2 (Planned — Phase 6):** Native iOS (Swift 5.9+, iOS 16+), Native Android (Kotlin 1.9+, API 24+), Flutter 3.19+.
- **Rollout Order:** Web + React Native first (already verified on host), followed by native iOS/Android/Flutter once S-2/S-4/S-5/S-6 physical-device runs complete.

## Evidence
- `docs/architecture/platform-matrix.md` records exact verified vs unverified cells.

## When to Revisit
- Upon user confirmation of minimum OS/browser floors or completion of S-5/S-6 physical device testing.
