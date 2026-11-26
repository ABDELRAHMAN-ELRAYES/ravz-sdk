# Phase 0 — Operations, Testing, and Human-Runnable Spike Protocols

## 1. Local Verification Commands
Run all Phase 0 checks in one command:
```bash
make phase0-check
```
Run full repository verification and benchmarks:
```bash
make check
make bench
```
Individual Phase 0 tasks:
- `node tools/contracts-check/verify-contracts.mjs` — Validate meta-schemas, error registry, manifest, skeleton vectors, and negative fixtures.
- `node tools/tokens-gen/generate.mjs --check` — Verify zero drift across all 5 generated token targets.
- `node tools/tokens-gen/test-tokens-gen.mjs` — Determinism, golden, and negative token tests.
- `node tools/arch-check/verify-phase0-rules.mjs && node tools/arch-check/test-enforcement.mjs` — Prove architecture rules on repo + failing fixtures.
- `cargo run --manifest-path spikes/toy-engine/Cargo.toml --quiet` — Run Rust-native walking skeleton.
- `node --import ./tests/conformance/support/register-ts-resolve.mjs spikes/wasm-boundary/measure-wasm.mjs` — Run S-1 WASM baseline & skeleton parity.

## 2. Human-Runnable Protocols (Unexecuted Spikes)

### S-2 (Native Swift & Kotlin Builds)
1. **iOS (macOS + Xcode 15+):** `./tools/build/build-ios.sh` → record stripped slice sizes (`arm64` device + sim) and consume `RavzFfi.xcframework` from a SwiftPM test target running the 4 skeleton vectors + 10,000 create/dispose cycles in Instruments Leaks.
2. **Android (NDK r26+ + JDK 17):** `./tools/build/build-android.sh` → record stripped `.so` sizes (`arm64-v8a`, `armeabi-v7a`, `x86_64`) and run skeleton vectors + panic catch via JNI/Kotlin.

### S-4 (Flutter Route)
1. Load `libravz_ffi.{so,dylib}` via `dart:ffi` using signatures in `bindings/ffi/include/ravz_ffi.h`.
2. Execute the 4 skeleton vectors in `contracts/vectors/skeleton/` and compare canonical JSON output against `spikes/toy-engine`.
3. Embed a native text widget inside a Flutter `PlatformView` (`AndroidView` / `UiKitView`) and record focus, keyboard avoidance, and TalkBack/VoiceOver behavior.

### S-5 & S-6 (iOS and Android Text Input — 17-Row Manual Checklist)
Execute >= 3 trials per row on physical hardware (iPhone iOS 16+; >= 2 Android devices with Gboard + OEM keyboard). Record Pass / Partial / Fail + OS/device/keyboard versions:
1. *(must)* Fast Latin typing with Rust authoritative
2. *(must)* Autocorrect & predictive text apply + undo
3. Dictation text insertion
4. *(must)* Hardware keyboard arrows, word/line nav, shortcuts
5. *(must)* Japanese IME marked text + candidate conversion
6. *(must)* Chinese Pinyin IME composition
7. Korean Hangul composition
8. *(must)* Arabic RTL & mixed BiDi typing + caret movement
9. *(must)* ZWJ Emoji, skin tones, regional flags grapheme delete
10. *(must)* Selection handles, loupe, double-tap word, drag selection
11. *(must)* Plain & rich paste routed through engine (not direct storage mutation)
12. *(must)* System undo gesture does not conflict with engine history
13. *(must)* Remote edit arriving during active composition (no lost/duplicated chars)
14. Read-only mode
15. *(must)* VoiceOver (iOS) / TalkBack (Android) reading & navigation
16. Dynamic Type / font scaling & rotation
17. Keyboard avoidance & scroll-to-caret

Submit raw JSON baselines and completed checklists via PR updating `docs/phases/phase-00/spike-results.md` and `docs/architecture/platform-matrix.md`.
