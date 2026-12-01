# Phase 04 Sub-Phase 4.0 — Repository, ADR & Environment Audit

Authoritative pre-implementation audit of Phases 0–3 deliverables, system/phase ADRs, host toolchains, executable vs non-executable bindings, section 5.1 planning reconciliations, and section 7.8 engine gaps (`2026-11-28`).

---

## 1. Assessment of Phases 0–3 Deliverables (Actual Repository State)

| Phase / Crate | Verified Public Surface & Capabilities | Safety & Lint Posture | Conformance & Tests | Recorded Deviations vs Master Prompt |
| --- | --- | --- | --- | --- |
| **Phase 0 Foundation** (`contracts/`, `tools/*`, `spikes/*`) | `contracts/manifest.json`, `contracts/versions.json`, `contracts/errors/codes.json`, Draft 2020-12 structural validator (`verify-contracts.mjs`), non-circular provenance verifier (`verify-vectors.mjs`), `tokens-gen`, `arch-check` (`verify-zero-deps.sh`, `verify-architecture.sh`, `verify-phase0-rules.mjs`), `size-report`. | Zero external Rust crates (`SYS-ADR-001`, `AGENTS.md`) and zero external npm deps in SDK packages. | `make phase0-check` passing. | `spikes/toy-engine` still invoked in `Makefile` `phase0-check`; Phase 4.4 re-targets `skeleton` vectors at `ravz-api` and archives the toy engine (`§18.4`). |
| **Phase 1 Document Engine** (`crates/ravz-doc` incl. `ravz_doc::base`) | `BlockId`/`DocumentId`/`TxId`, `IdGenerator`/`SeededIdGenerator`, `Code`/`ErrorClass`/`Diagnostic`, `Limits`/`Meter`/`AtomicCancellationToken`, `Utf8Offset`/`Utf16Offset`/`ScalarOffset` conversions, `Document`, `BlockRegistry`, `LoadMode::{Strict, Recovering}` + `RecoveryReport`, `encode_document_with_limits`, `compute_document_fingerprint`, `MigrationPipeline`, synchronous `DocumentStorage` port (`ADR-D11`). | `#![forbid(unsafe_code)]`, `deny(unwrap_used, expect_used, panic)`, zero OS/time/net/fs imports, zero external crates (`0` Cargo deps). | `doc/*` vectors passing (`richtext-unicode`, `ordering`, `operations`, `serialization`). | `ravz-base` is implemented as `crates/ravz-doc/src/base` rather than a standalone crate so `ravz-doc` maintains `0` Cargo dependencies (`verify-zero-deps.sh`). |
| **Phase 2 Headless Editor Engine** (`crates/ravz-editor`) | `EditorEngine<G, C>`, `EditorState`, `EditorSnapshot`, `EditorStateDump`, `Selection`, `Command` (29 variants), `Capabilities` + `CapabilitiesCache`, `InputIntent` (10 variants incl. IME composition), `DocumentSlice`, `EditorMode`, `CommitSink`, `LayoutQuery`, `apply_remote`, `acknowledge_pending`, `revert_pending`. | `#![forbid(unsafe_code)]`, `deny(unwrap_used, expect_used, panic)`, depends exclusively on `ravz-doc`. | `editor/*` vectors passing (`transactions`, `ime-composition`, `extensions`). | History grouping uses injected `Clock` (`now_millis()`); `ravz-api` supplies a monotonic host-validated clock (`set_host_info`) without ambient time (`§9.4`). |
| **Phase 3 Rendering Engine** (`crates/ravz-render`) | `RenderSession` (`reset`, `update`, `subtree`, `arm_fault_injection_mid_update`), `RenderTree` (`Arc<BlockNode>`), `PatchOp`, `DecorationPatchOp`, `Update`, `ResetUpdate`, `SelectionView`, `ViewRegistry`, `Semantics`, `GeometryPort` (`HitTestQuery`, `HitTestResult`, `CaretRectQuery`, `LogicalRect`, `FixedPx`), `ReferenceRenderer`. | `#![forbid(unsafe_code)]`, `deny(unwrap_used, expect_used, panic)`, depends exclusively on `ravz-doc` + `ravz-editor`. | `51` `render/*` vectors passing; `100k`-block typing p50 `4.24 µs` (`phase3-render-baseline.json`). | Diffing and incremental patch generation happen inside Rust (`RenderSession`, `ADR-R02`); `ravz-api` carries `ResetUpdate` / `Update` directly without re-diffing (`§8.1`). |
| **Pre-Existing Legacy Prototypes** (`bindings/ffi`, `packages/react`, `packages/react-native`) | Earlier C-ABI (`ravz-ffi`) and prototype React / React Native packages built during spikes/prototyping and exercised by `make check`. | `ravz-ffi` uses `#![deny(unsafe_op_in_unsafe_fn)]` + `catch_unwind`. | `make ffi-asan`, `make rn-test`, `make web-test` exist. | Phase 4 builds the canonical `ravz-api` facade, `bindings/wasm` (`ravz-wasm`), `bindings/uniffi` (`ravz-uniffi`), `packages/wasm` (`@ravz/wasm`), and `packages/core` (`@ravz/core`), while rewiring `bindings/ffi` to depend exclusively on `ravz-api` so every crate in `bindings/*` honors `§3.2` Rule 1 without breaking existing CI gates. |

---

## 2. ADR Status Audit (`SYS-ADR`, `S01`–`S10`, `D*`, `E*`, `R*`)

| Series | Status Summary | Impact on Phase 4 |
| --- | --- | --- |
| `SYS-ADR-001`..`005` | **Accepted** | Strict zero-external-dependency rule (`std` + workspace path crates only, enforced by `verify-zero-deps.sh`). Every Phase 4 Rust crate (`ravz-api`, `ravz-wasm`, `ravz-uniffi`) must have zero external Cargo dependencies. |
| `S01` (Binding Tech) | **Accepted with unproven assumptions** | Web uses pure-`std` `wasm32-unknown-unknown` (no `wasm-bindgen`, banned in `verify-phase0-rules.mjs`). Native uses pure-`std` C-ABI (`RustBuffer` / `RustCallStatus` carrier in `ravz-uniffi`) because external MPL-2.0 `uniffi` crates violate `SYS-ADR-001`; `tools/codegen` generates Swift/Kotlin/TS/Dart bindings from one source (`ADR-B06`). |
| `S05` (Repo & Tooling) | **Accepted** | Root `Package.swift` required for SwiftPM binary target consumption; zero external npm dependencies in SDK packages. |
| `S06` (Version Vocabulary) | **Accepted** | Six distinct counters; Phase 4 owns **protocol version** (`protocolVersion: "1.0"`), distinct from `contractVersion`, `documentSchemaVersion`, `sdkVersion`, and `revision`. |
| `S07` (Platform Matrix) | **Proposed — awaiting user confirmation** | Flagged in §6 user questions; proceeding with `S07` defaults (Chrome/Firefox 115+, Safari 16.4+, iOS 16+ / Swift 5.9+, Android API 24+ / Kotlin 1.9+, Flutter 3.19+ / Dart 3.3+). |
| `S08` (Boundary & Panic) | **Accepted** | Coarse-grained JSON wire encoding (`CodecLimits`), `panic = "unwind"` with `std::panic::catch_unwind` converting panics to `INTERNAL_PANIC` (plus JS `WebAssembly.RuntimeError` trap detection + re-instantiation if a WASM trap occurs). Re-verified on real engine in `ADR-B03` & `ADR-B08`. |
| `S10` (Generated Files) | **Accepted** | Generated source files carry `@generated` + `input-sha256` headers and are drift-checked in CI; binary build outputs go to git-ignored `dist/`. |
| `D01`–`D11`, `E01`–`E13`, `R01`–`R12` | **Accepted** (`E05`, `R01` have mobile hardware caveat `R-01`) | `D11` defines synchronous `DocumentStorage` port (host-owned); `E13` defines `LayoutQuery` + `CommitSink`; `R02` places patch generation in Rust `RenderSession`; `R04` defines `GeometryPort` + `Q26.6` `FixedPx(i32)`. |

---

## 3. Host Toolchain Inventory & Executable Matrix (`2026-11-28`)

- **Host OS & CPU:** Linux `7.3.4-3-MANJARO` `x86_64`
- **Rust:** `rustc 1.100.0` (`0ef1bc386 2026-11-09`), `cargo 1.100.0`, host target `x86_64-unknown-linux-gnu` + local `wasm32-unknown-unknown` stdlib sysroot (`.cache/rust-wasm-sysroot`) + `/usr/bin/wasm-ld`.
- **C/C++ & Binary Inspection:** `clang`, `clang++`, `gcc`, `g++`, `ld.lld`, `llvm-nm`, `objdump`, `readelf`, `sha256sum`, `gzip`, `brotli`.
- **Web / JS:** `node v26.13.1`, `npm 12.2.2`, `pnpm`, `firefox` installed; no `wasm-bindgen` or `wasm-opt` installed (not needed for pure-`std` WASM).
- **JVM / Android:** `openjdk 27.0.1.0.3`, `gradle 9.9.0`, `/opt/android-sdk` base dir present, **no `ANDROID_NDK_HOME`, no `kotlinc` CLI, no Android emulator/device**.
- **Apple / iOS:** **Not available** on Linux host (`xcodebuild`, `swift`, `swiftc`, iOS Simulator absent).
- **Flutter / Dart:** **Not available** on Linux host (`flutter`, `dart` absent).

### Bindings Executable vs Not Executed in This Environment (`§2.3`, `§25.3`)

| Binding / Target | Status in This Environment | Verification Executed Here | Delivered for External Execution |
| --- | --- | --- | --- |
| **Rust Facade (`ravz-api`)** | **Executable & Verified** | Unit, property, model-based facade transparency, state matrix, fault injection, concurrency, fuzzing, full `doc`/`editor`/`render`/`api` conformance. | Cargo test & conformance suites (`make check`). |
| **Web Binding (`ravz-wasm` → `@ravz/wasm` → `@ravz/core`)** | **Executable & Verified** | Live `wasm32-unknown-unknown` build, WASM binary section import/export allow-list inspection, full vector conformance in Node ESM, store/selector/Strict-Mode/leak-plateau/trap-recovery tests, SSR & consumer tarball checks. | Multi-browser manual/Playwright verification protocol in `operations-and-testing.md`. |
| **Native Shared Library (`ravz-uniffi` host `x86_64-unknown-linux-gnu` `.so`/`.a`)** | **Executable & Verified (C-ABI layer)** | Host C/C++ runner executing full conformance vectors, 16-thread concurrency + reentrancy + throwing-callback + 10,000-cycle ASan/LSan leak tests, ELF exported-symbol & `DT_NEEDED` linked-library allow-lists, 16 KB ELF `p_align` check. | Cross-compiled Android/iOS slices via `tools/build/`. |
| **iOS Swift (`RavzCore` + `RavzCoreFFI.xcframework` + `Package.swift`)** | **Not executed in this environment** (Linux host lacks macOS/Xcode/Swift) | Generated Swift code golden & drift checks. | Runnable `Package.swift`, `native/ios/Sources/RavzCore`, `tests/conformance/ios`, `tests/consumers/swiftpm`, `tools/build/build-xcframework.sh`, and macOS human verification protocol. |
| **Android Kotlin (`ravz-core` AAR + ProGuard/R8 rules)** | **Not executed in this environment** (no Android NDK / `kotlinc` / emulator on host) | Generated Kotlin code golden & drift checks; host Linux `.so` ABI & 16 KB alignment verified. | Runnable `native/android/ravz-core`, `tests/conformance/android`, `tests/consumers/gradle-android` (with `isMinifyEnabled = true`), `tools/build/build-aar.sh`, and NDK/emulator protocol. |
| **React Native & Flutter Readiness (`§15`)** | **Readiness + Dart Codegen Verified; Native Bridge Deferred to Phase 9** | API-shape readiness review (`H-A7`), generated Dart protocol/error types + golden/drift tests, plus host C-ABI reachability proof. | Recorded deferral of Fabric / Platform View bridges to Phase 9 (`§5.1` Row 1). |

---

## 4. Section 5.1 Planning Document Reconciliations

| # | Planning Document Mismatch | Phase 4 Resolution Applied |
| --- | --- | --- |
| 1 | Phase plan exit criterion mentions all 5 platforms running conformance, while file-structure assigns native/RN/Flutter conformance to Phases 8–9. | Minimal Swift (`tests/conformance/ios`) and Kotlin (`tests/conformance/android`) conformance runners are created in Phase 4 alongside the Rust, WASM, and Linux C-ABI runners; React Native and Flutter bridges remain Phase 9 with API-shape readiness + generated Dart types delivered in §15. |
| 2 | File-structure shows `ravz-api -> ravz-extension -> ravz-render`, whereas `ravz-extension` is Phase 5. | `ravz-api` depends directly on `ravz-doc`, `ravz-editor`, and `ravz-render` (`allowed-edges.json`), reserving an inert `extensions` configuration seam (`UNSUPPORTED_CAPABILITY` / `UNSUPPORTED_VERSION`) for Phase 5. |
| 3 | `native/ios/Sources/RavzCore` and `native/android/ravz-core` sit under `native/` (a Phase 8 tree), while `Package.swift` and AAR are Phase 4. | Only `native/ios/Sources/RavzCore` and `native/android/ravz-core` (generated bindings + thin lifecycle/error/batch wrapper) are created; `verify-architecture.sh` continues to block `native/flutter` and any UI/adapter directories. |
| 4 | File-structure omits `contracts/vectors/api/`. | Created `contracts/vectors/api/` and registered `"api"` in `vector.schema.json`, `contracts/manifest.json`, `verify-contracts.mjs`, and `verify-vectors.mjs`. |
| 5 | File-structure omits fresh-consumer test directory. | Created `tests/consumers/` (`node-esm`, `vite`, `webpack`, `nextjs-ssr`, `swiftpm`, `gradle-android`). |
| 6 | Phase 0 `skeleton` vectors targeted `spikes/toy-engine`. | Re-targeted `contracts/vectors/skeleton/*` to run through `ravz-api` (and WASM/C-ABI runners); `spikes/toy-engine` archived with pointer and decoupled from `Makefile`. |
| 7 | `bindings/uniffi/` is `[P4]` while `bindings/flutter/` is `[P9][cond]`. | Kept: `bindings/uniffi/` created now; `bindings/flutter/` not created. |
| 8 | Existing repo already contains prototype `bindings/ffi`, `packages/react`, and `packages/react-native`. | Preserved intact so existing workspace tests pass; `bindings/ffi` rewired to depend exclusively on `ravz-api` (`§3.2` Rule 1). |

---

## 5. Engine Gap Analysis (`§7.8` Gap Rule)

1. **Gap G-01 — All-or-nothing rollback across multi-step `group` requests in `ravz-api`:**
   - *Observation:* Individual `EditorEngine` commands/intents are atomic via `RollbackJournal` (`ADR-E02`), but a protocol `group` request can bundle multiple commands/intents that must succeed or roll back as one unit (`§6.2`, `BND-009`).
   - *Resolution (Zero Engine Behavior Change):* Add a minimal read/restore checkpoint seam (`EditorCheckpoint` capturing `EditorState`, `AnchorTable`, `RecentChangeLog`, `PendingCommit`s, and `next_tx_id`) on `EditorEngine` in `crates/ravz-editor/src/dispatch/seams.rs`. `RenderSession` is only updated after the `group` commits (or reset/restored on rollback). All existing Phase 1–3 vectors remain untouched and passing.
2. **Gap G-02 — Host-supplied monotonic clock & deterministic ID generator:**
   - *Observation:* `EditorEngine<G, C>` is generic over `G: IdGenerator` and `C: Clock`.
   - *Resolution:* `ravz-api` implements `HostIdGenerator` (wrapping `SeededIdGenerator` seeded from explicit host seed or host-injected entropy bytes, validating any host-supplied IDs via `BlockId::new`) and `MonotonicHostClock` (rejecting non-monotonic `set_host_info.timestamp_ms` with `INVALID_ARGUMENT`). Zero engine changes needed.
3. **Gap G-03 — `LayoutQuery` (`ravz-editor`) ↔ `GeometryPort` (`ravz-render`) across the boundary (`§9.1`):**
   - *Observation:* `EditorEngine` resolves `move_caret_vertical`, `move_caret_line_boundary`, and `move_caret_visual` synchronously through `Option<Box<dyn LayoutQuery>>`, while `ravz-render` defines `GeometryPort` (`HitTestQuery`, `CaretRectQuery`, `LogicalRect`, `FixedPx`).
   - *Resolution (`ADR-B09`):* Support synchronous host-service callbacks (Candidate A, zero extra round trips, 1 host→core call + bounded validated callback) **and** host-supplied layout snapshots / pre-resolved selection intents (Candidate C), with zero internal locks held during callbacks (`BND-007`), reentrancy guard (`REENTRANT_CALL`, `BND-008`), and strict return-value validation (`HOST_CALLBACK_FAILED`, `BND-019`).

---

## 6. Consolidated Questions for User (Proceeding with Labeled Defaults)

1. **Section 5.1 Row 1 Reinterpretation:** Confirm moving minimal Swift/Kotlin conformance harnesses (`tests/conformance/{ios,android}`) into Phase 4 while deferring React Native Fabric and Flutter Platform View conformance runners to Phase 9 (*Default applied: Yes, per §5.1 Row 1*).
2. **Minimum Platform & Browser Floors (`ADR S07`):** Confirm `S07` proposed floors — Chromium 115+, Firefox 115+, Safari 16.4+, iOS 16.0+ (Swift 5.9+), Android API 24+ (Kotlin 1.9+, `arm64-v8a`/`armeabi-v7a`/`x86_64`), Flutter 3.19+ (*Default applied: `S07` proposed floors*).
3. **Physical Mobile Device Availability:** Confirm whether physical mid-range iOS and Android devices are available for running the native conformance and benchmark protocols so mobile budgets can be baselined (*Default applied: Marked **unbaselined** on host; human-runnable protocols provided*).
