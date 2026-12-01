# Phase 4 — React Native & Flutter Readiness (`§15`, `H-A7`)

**Status:** `Implemented` (Readiness artifacts, carrier verification, generated Dart types, and `H-A7` API-shape review complete; full framework UI packages remain scoped to Phase 7 and Phase 9).

---

## 1. Scope & Boundary Alignment (`§2.3`, `§15`)

Phase 4 prepares the runtime facade (`ravz-api`), narrow native carrier (`ravz-uniffi`), and single-source protocol codegen (`tools/codegen/generate.mjs`) so Phase 7 (`packages/react-native`) and Phase 9 (`native/flutter`) consume the **exact same boundary protocol (`v1.0`)** without changing `ravz-api`.

Per `§2.3` and `verify-phase0-rules.mjs`, Phase 4 strictly avoids creating premature UI/framework implementation packages (`native/flutter` remains absent until Phase 9).

---

## 2. React Native Readiness (Phase 7 Consumer — `§15.1`, `ADR-S06`)

| Readiness Dimension | Phase 4 Deliverable | Verification |
|---|---|---|
| **Android Carrier Packaging** | `native/android/ravz-core` ships `libravz_uniffi.so` with `useLegacyPackaging = false` and `-Wl,-z,max-page-size=16384` (16 KB ELF `LOAD` alignment for Android 15+) plus R8 consumer rules ([consumer-rules.pro](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/native/android/ravz-core/consumer-rules.pro)). | `readelf -lW` alignment check (`>= 0x4000`) & `DT_NEEDED` allow-list. |
| **iOS Carrier Packaging** | [Package.swift](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/Package.swift) + `RavzCoreFFI.xcframework` (`ios-arm64`, `ios-arm64_x86_64-simulator`) + [PrivacyInfo.xcprivacy](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/native/ios/Sources/RavzCore/PrivacyInfo.xcprivacy) declaring zero tracking and zero required-reason APIs. | Consumer structure & privacy manifest validation. |
| **JS / TS Facade Reuse** | `@ravz/core` ([packages/core/src/editor.ts](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/packages/core/src/editor.ts)) accepts any `WasmCarrier`-compatible synchronous narrow carrier (`negotiate`, `create`, `call`, `drain`, `dispose`) — Phase 7's JSI TurboModule implements those 5 methods directly over C++ `ravz_uniffi.h` without duplicating command builders, `RavzError`, or selector store logic! | Verified via injected carrier tests in [phase4_core_and_wasm.test.mjs](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/tests/conformance/wasm/phase4_core_and_wasm.test.mjs). |
| **Threading & Fabric Synchronous Layout** | `ravz_uniffi_call` is synchronous and thread-safe (`Mutex` per slot, released prior to `on_notify` per `BND-007`). React Native's UI / ShadowTree thread and JS thread can share or serialize calls safely without deadlocking on reentrant notifications. | 16-thread ASan/UBSan test in [phase4_uniffi_cabi_test.cpp](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/tests/conformance/native-host/phase4_uniffi_cabi_test.cpp). |

---

## 3. Flutter Readiness (Phase 9 Consumer — `§15.2`, `ADR-S07`)

| Readiness Dimension | Phase 4 Deliverable | Verification |
|---|---|---|
| **C-ABI Header for `ffigen` / `dart:ffi`** | Pure C99/C11 header [ravz_uniffi.h](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/bindings/uniffi/include/ravz_uniffi.h) using fixed-width integers (`uint64_t`, `int8_t`, `size_t`), POD structs (`RavzRustBuffer`, `RavzRustCallStatus`, `RavzHostServicesVTable`), and zero C++ types or macros unparseable by `package:ffigen`. | Compiled cleanly under `-Wall -Wextra -Werror` and inspected by readiness tests. |
| **Generated Dart Protocol Types** | [ravz_protocol_types.dart](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/tools/codegen/generated/dart/ravz_protocol_types.dart) generated from the same contract schemas and `codes.json` as TypeScript, Swift, and Kotlin (`RavzErrorClass`, `RavzRegisteredErrorCode`, `RavzWireUnit`, `RavzSliceFlags`, `RavzRequestKind`, `RavzEventKind`). | Drift-checked by `node tools/codegen/generate.mjs --check` in `make check`. |
| **Isolate Safety & Finalizer Compatibility** | Handles are plain `uint64_t` integers (`HandleId`), not raw pointers (`BND-006`). Dart `NativeFinalizer` can attach to an opaque token invoking `ravz_uniffi_dispose` as a backstop while `Editor.dispose()` remains primary (`ADR-B07`), and `ravz_uniffi_cancel` can be called from background helper isolates (`§12.4`). | Verified via cross-thread `ravz_uniffi_cancel` and 10k-cycle ASan/LSan loop. |

---

## 4. `H-A7` Cross-Platform API-Shape Review (`§15.3`)

We audited every Phase 4 boundary choice against React Native New Architecture (JSI + Fabric) and Flutter (`dart:ffi` + `TextInputClient` + Custom RenderObject / Platform Views):

1. **Offset Unit Negotiation (`offsetUnit`):**
   - JavaScript (Hermes/V8) and Dart `String` both index UTF-16 code units natively (`String.length`, `TextSelection.baseOffset`/`extentOffset`).
   - `CreateConfig.offsetUnit: "utf16"` allows both React Native and Flutter to exchange selection offsets and `text.edit` patches directly in UTF-16 code units without O(n) host-side UTF-8 scanning, while mid-surrogate offsets fail deterministically with `TXT-INVALID-UTF16-OFFSET` (`BND-012`).
2. **64-Bit Integers & `BlockId` Encoding (`ADR-B03`):**
   - JavaScript `Number` loses precision above `2^53 - 1`, and Dart Web compiles `int` to JS IEEE-754 doubles.
   - Encoding `HandleId`, `BlockId`, `epoch`, `seq`, `revision`, and `seed` as **decimal strings** on the JSON wire guarantees lossless round-tripping across Hermes, V8, JSC, Dart VM, and Dart2JS/Wasm without `BigInt` JSON serialization traps.
3. **Island & Custom Block Mounting:**
   - Phase 3's `RenderNodeKind::Island` carries `islandKind`, `blockId`, and canonical JSON `props` in `snapshot`/`patch` events.
   - React Native maps islands to React child components keyed by `blockId`; Flutter maps islands to keyed `Widget` slots or `PlatformViewLink` instances without extra FFI round-trips.
4. **Synchronous Layout Callback vs Async Frame Pipeline:**
   - Flutter's `RenderParagraph.getOffsetForCaret` and React Native's `TextLayoutManager` run synchronously on the UI/layout thread when answering `move_caret_layout`.
   - `RavzHostServicesVTable.on_geometry` executes synchronously during `ravz_uniffi_call` and validates the returned `(epoch, blockId, offset)` against the live document (`BND-011`, `REN-011`), degrading to logical movement on epoch mismatch.
5. **No Blockers Identified for Phase 7 or Phase 9:**
   - Zero breaking changes to `ravz-api` or `contracts/schemas/v1/boundary/*` are required to build `packages/react-native` or `native/flutter`.
