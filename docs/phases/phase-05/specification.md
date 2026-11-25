# Phase 05 — Normative Specification

## 1. Compatibility & Semantic Versioning Contract (`REL-002`, `ADR-P03`)

`packages/react-native/package.json` embeds a `ravzCompatibility` block synchronized 1:1 with [`contracts/versions.json`](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/contracts/versions.json) and enforced by [`tools/release/verify-release-package.sh`](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/tools/release/verify-release-package.sh):

| Dimension | Authoritative Field | Current Version | Startup Enforcement |
| --- | --- | --- | --- |
| Document JSON Schema | `documentSchemaVersion` | `1` | `SER-UNSUPPORTED-VERSION` in `crates/ravz-doc` |
| C-ABI Wire & Handles | `ffiAbiVersion` | `1` | `NativeBridgeClient` asserts `abiVersion() === 1`, throwing `FFI-ABI-MISMATCH` |
| Extension Manifest ABI | `extensionAbiVersion` | `1` | `NativeBridgeClient` asserts `extensionAbiVersion() === 1`, throwing `API-VERSION-MISMATCH` |
| React Native Public API | `publicApiVersion` | `1` | Exported as `PUBLIC_API_VERSION = 1`; surface locked by `API-001` |
| Platform npm Package | `package.json#version` & `RavzSdk.podspec#version` | `0.1.0` | Verified identical across npm & CocoaPods metadata |

## 2. Ratified Performance & Footprint Gates (`PERF-*`, `REL-001`)

| Code | Target | Enforcement Point | Observed Baseline (Host Linux Release) |
| --- | --- | --- | --- |
| `PERF-001` | Local tx (`core` + FFI + `EditorStore`) `p95 < 10 ms` on 10k-block doc (`InsertText` up to 50k) + localized delta `< 4 KiB` | `make bench` (`ravz-core-bench`, `ravz-ffi-bench`, `bench_store_and_bridge.mjs`) | 10k Split: `1.20 ms` (FFI), `2.87 ms` (JS+Store); 50k `InsertText`: `7.66 µs` (Core), `25.6 µs` (FFI); Delta: `1,122 B` (Text) / `1,550 B` (Split) |
| `PERF-002` | Typing-to-visible-render latency `p95 < 50 ms` on lower-end Android & supported iOS | `MobilePerfProfiler` + `tools/release/record-device-profile.mjs` | **Pending Physical Device Run** (trace harness & validator implemented) |
| `PERF-003` | `0` unaffected block re-renders per localized edit | `bench_store_and_bridge.mjs`, `react_native_sdk.test.mjs`, `MobilePerfProfiler` | **`0` / `49,999`** unaffected notifications verified |
| `PERF-004` | Scroll smoothness `>= 55–60 FPS` (`16.67 ms` frame deadline, 120 FPS capable) | Perfetto / Xcode Instruments + `record-device-profile.mjs` | **Pending Physical Device Run** |
| `REL-001` | Stripped `.so <= 1.5 MiB` (`1,572,864 B`) per ABI; host `.tgz <= 512 KiB`; full multi-ABI `.tgz <= 6 MiB`; zero leaked workstation paths | `tools/size-report/verify-bundle-size.sh` | Stripped `libravz_ffi.so`: `1,351,240 B`; host `.tgz`: `82,082 B`; `0` leaked paths |

## 3. Stress & Conformance Gates (`STRESS-*`, `CONF-001`, `REL-003`)

- **`STRESS-001` (`tests/perf/stress/core_stress.rs`):** 50,000 blocks + 32-level nesting depth (`MAX_NESTING_DEPTH`), subtree moves, and JSON round-trip with `Document::validate()`.
- **`STRESS-002` (`tests/perf/stress/core_stress.rs`):** 50,000 mixed typing/split/mark/delete/insert/undo/redo ops with bounded `HistoryStack`.
- **`STRESS-003` (`tests/perf/stress/unicode_bidi_stress.rs`):** 10,000 random UTF-16 & grapheme edits over `10,000+` char Arabic/RTL + BiDi + ZWJ Emoji text.
- **`STRESS-004` (`tests/perf/stress/ffi_soak.rs`):** 100,000 C-ABI dispatches + 500 extension create/destroy cycles asserting flat `VmRSS`.
- **`STRESS-005` (`tests/perf/stress/core_stress.rs`):** 2 MiB code block, `MAX_PASTE_BLOCKS` cap (`TX-LIMIT-EXCEEDED`), and 128-deep hostile JSON (`SER-LIMIT-EXCEEDED`).
- **`CONF-001` (`tests/conformance/`):** Full JSON conformance vectors executed in Rust & JS/N-API (`ci-conformance.yml`).
- **`REL-003` (`tools/release/verify-standalone-consumer.sh`):** Isolated `/tmp` consumer installation & verification of `.tgz` with zero repo access.
