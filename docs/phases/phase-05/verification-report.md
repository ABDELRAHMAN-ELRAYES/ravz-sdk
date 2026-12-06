# Phase 05 — Honest Verification Report

- **Date:** `2026-12-06`
- **Host Environment:** Linux `x86_64` (`rustc` stable + `wasm32-unknown-unknown`, `Node v26.13.1`, pinned `tsc 4.9.5`, `GCC g++` C++17 with AddressSanitizer + UndefinedBehaviorSanitizer + LeakSanitizer).

---

## 1. Pre-Implementation Audit & Resolved Defaults (`[Default-D1]`..`[Default-D4]`)

Recorded in [audit-and-alignment.md](audit-and-alignment.md) and [spike-handler-boundary.md](spike-handler-boundary.md):
- **`[Default-D1]` Execution Tiers:** `T1` declarative contributions (`schema`, `template` commands, `keymaps`, `input_rules`, `ui_items`, `node_views`) promoted to `stable` Freeze Candidate; `T2` host handlers (`HandlerPort`, `events`, `decorations`) supported across Rust, `@ravz/core` (WASM), and `ravz-uniffi` (Swift/Kotlin/C-ABI) in `experimental` tier.
- **`[Default-D2]` Dart Surface Scope:** Dart API snapshot tracks generated boundary & extension protocol types (`tools/codegen/generated/dart/ravz_protocol_types.dart`); full `dart:ffi` runtime handle classes land in Phase 09.
- **`[Default-D3]` Freeze Candidate vs Contractual SemVer Lock:** `0.1.0` snapshots lock the **Freeze Candidate** (`MISSING_REVIEW_LOG_ENTRY` enforced in CI today); external SemVer 2.0 contractual lock activates at Public Beta (`Phase 11`).
- **`[Default-D4]` Reserved Namespaces:** `ravz.*`, `ravz-*`, `core.*`, and `inline.*` are reserved for first-party dogfooding (`EXT-002` / `EXT-009`).

---

## 2. Defects & Findings Caught During Verification

1. **Accidental Public Exports & Type Leaks Caught by Phase 5 API Audit (`30` items cleaned):**
   - Tightened all `10` internal submodules of `crates/ravz-api` from `pub mod` to `pub(crate) mod` and removed `19` internal helper types/functions from root `pub use`, immediately surfacing `5` dead internal methods (`BatchReplayCache::clear`, `EventStreamManager::{current_epoch, next_seq}`, `EditorSlot::is_in_callback`, `MonotonicHostClock::current`) which were deleted cleanly.
   - `verify-snapshots.mjs` caught `@ravz/wasm` type imports leaking through `CreateCoreEditorOptions` into `.d.ts`; replaced with `@ravz/core`-owned `CoreWasmLoadOptions` (`stable`) and `CoreHostCallbacks` (`experimental`), yielding `0` external imports in `@ravz/core`'s public `.d.ts` closure.
2. **Persistence Interplay (`ext.usedExtensions` vs Hard `requiredExtensions`):**
   - Verified `ravz-doc`'s top-level `requiredExtensions` intentionally aborts load on missing hard-mandatory extensions, whereas degradable Phase 5 extensions stamp `metadata.attributes["ext.usedExtensions"]` + `metadata.attributes["ext.kindVersions"]` so `preserveUnknownBlocks: true` preserves custom blocks losslessly and emits `EXT-019` warnings.
3. **GitHub Actions Runner Parity & `REL-001` Binary Budget:**
   - Audited all `8` `.github/workflows/*.yml` files: pinned `typescript@4.9.5` across workflows so `tsc --declaration` snapshot extraction matches local `tsc 4.9.5`, added `dtolnay/rust-toolchain@stable` to `api-snapshot.yml` for the `rustc` deprecation dry-run, and enabled `-C opt-level=s` in `build-host.sh` reducing stripped `libravz_ffi.so` from `1,586,416 B` to `1,327,904 B` (`244 KiB` below `REL-001`'s `1.5 MiB` ceiling).

---

## 3. Executed & Verified on This Host

| Check / Target | Result | Evidence |
| --- | --- | --- |
| **Zero External Dependencies (`SYS-ADR-001`)** | **PASS** | `./tools/arch-check/verify-zero-deps.sh` — `0` external crates in `Cargo.lock`, `0` external npm dependencies across all workspace packages and `apps/example-extension`. |
| **Architecture DAG, `#![forbid(unsafe_code)]` & Zero Engine Edits** | **PASS** | `verify-architecture.sh` + `verify-phase0-rules.mjs` + `test-enforcement.mjs` + mechanical `git status` check in `test-reference-extensions.mjs` (`0` source edits in `ravz-editor`, `ravz-render`, and `ravz-doc` core). |
| **Contracts, Schemas & `147` Vectors** | **PASS** | `verify-contracts.mjs` + `verify-vectors.mjs` — `28` Draft 2020-12 schemas (positive + negative cases), `173` error codes, `25` `ext` vectors + `122` prior vectors. |
| **`ravz-extension` Unit, Oracles & Fuzz (`6` targets)** | **PASS** | `cargo clippy --workspace --all-targets -- -D warnings` (`0` warnings) + `cargo test -p ravz-extension` (`11/11` suites green). |
| **Cross-Binding WASM Parity & `10k`-Cycle Leak Gate** | **PASS** | `phase5_extensions_wasm.test.mjs` — `25/25` `ext` vectors byte-identical to Rust `emit_ext_report`, prototype-pollution blocked, live JS `EXT-016` re-entrancy verified, `10,000` handler cycles = **`0 B`** WASM memory growth. |
| **Cross-Binding Native C-ABI ASan/UBSan/LSan Gate** | **PASS** | `phase5_extension_cabi_test.cpp` — `25/25` `ext` vectors byte-identical, live C-ABI `EXT-016` + C++ exception containment, `10,000` handler cycles = **`0` leaks**. |
| **Public API Tiers, Snapshots, `8` Negative Guards & Deprecation Proof** | **PASS** | `verify-snapshots.mjs` (`182` symbols: `150` `stable`, `28` `experimental`, `4` `internal`), `test-snapshot-guards.mjs` (`8/8` violations caught), `test-deprecation-dry-run.mjs` (real `rustc` `deprecated` warning + SemVer window proof), `generate-api-docs.mjs --check`. |
| **Reference Extensions & `14`-Case Hostile Corpus** | **PASS** | `test-reference-extensions.mjs` (`acme.alert`, `acme.timestamp`, `acme.badge`, `test.fault_pack`, lossless unknown-block round-trip) + `hostile_extension_corpus.test.mjs` (`14/14`). |
| **Benchmarks & Bit-for-Bit Reproducibility** | **PASS** | `make bench` (`bench-core`, `bench-ffi`, `bench-rn`, `bench-web`, `bench-ext`) + `./tools/build/verify-reproducibility.sh` (identical SHA-256 across clean builds for `ravz_wasm.wasm` and `libravz_uniffi.so`). |

---

## 4. Not Executed in This Environment (Honest Platform Disclosure)

1. **Trust Model Boundary (`ADR-X03`):** `ExtensionHost` provides fault containment and contract validation, **not** an OS/WASM security sandbox for untrusted code; manifest `capabilities` are contribution declarations, not security permissions.
2. **macOS / iOS `RavzCoreFFI.xcframework` & `swift build` / `swift test`:** Host is Linux without Apple Xcode/Swift toolchain; `RavzCore.swift` extension methods and generated Swift types were verified by snapshot extraction and wired into the `macos-latest` `ios-xcframework` job in `.github/workflows/bindings.yml`.
3. **Android NDK Cross-Compile & Physical Device Runs:** Offline Linux container has no `ANDROID_NDK_HOME` or Android device/emulator; `RavzEditor.kt` and generated Kotlin types were verified by snapshot extraction and wired into the `android-jni` job in `.github/workflows/bindings.yml`, while `libravz_uniffi.so` was verified natively on Linux under ASan/UBSan/LSan.
4. **Nightly `cargo-fuzz` & 32-Bit Stdlib Targets:** Multi-hour libFuzzer campaigns and 32-bit target cross-compiles remain scheduled for Phase 11 CI; deterministic in-process PRNG fuzz suites (`crates/ravz-extension/fuzz/targets.rs`) ran in `cargo test`.
5. **No Package Publication:** Zero packages were published to `crates.io`, `npm`, CocoaPods, SwiftPM tags, Maven Central, or `pub.dev`.
