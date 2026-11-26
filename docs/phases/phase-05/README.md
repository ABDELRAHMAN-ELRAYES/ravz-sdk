# Phase 05 — Performance Hardening, Stress Testing, Conformance Gates & SDK Release

> **Status:** Implemented (`bindings/ffi/src/wire.rs`, `tests/perf/stress/`, `tools/release/`)

## Context

**What this phase is:** Phase 05 is the **Performance Hardening, Stress Verification & Release Packaging** phase that prepares `ravz-sdk` for real-world production distribution.

**What it does:** It optimizes large-document FFI deltas (`O(touched)` `parentPatches` shrinking 50k-block split deltas from `~1.75 MiB` to `1,550 bytes`), verifies scale and memory stability through 50k-block and 100k-dispatch stress/soak suites, and packages `@ravz/react-native` with prebuilt stripped native binaries, checksums, SBOM, and an isolated standalone consumer verification gate.

## 1. Architecture Overview

Phase 05 hardens `ravz-sdk` from a feature-complete Rust Core + React Native SDK into a benchmarked, stress-tested, independently distributable `@ravz/react-native` package:

1. **`ADR-P07` `O(touched)` `parentPatches` FFI Optimization:**
   - Replaced full `parentChildren` sibling re-serialization on large parents (`> 256` children) with compact `O(log N)` binary-searched `parentPatches` (`remove`, sorted `insert: [{ id, index }]`, `expectedLen`) inside [`bindings/ffi/src/wire.rs`](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/bindings/ffi/src/wire.rs) and [`EditorStore.ts`](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/packages/react-native/src/store/EditorStore.ts), shrinking 50,000-block `SplitBlock` deltas from `~1.75 MiB` to **`1,550 bytes`**.
2. **Adversarial & Scale Stress Suite (`tests/perf/stress/`):**
   - `STRESS-001` (`50,000` mixed blocks + `32`-level maximum nesting + JSON round-trip), `STRESS-002` (`50,000` rapid mixed edit/split/undo/redo soak), `STRESS-003` (`10,000+` char Arabic/BiDi/ZWJ Emoji UTF-16 & grapheme torture), `STRESS-004` (`100,000` C-ABI dispatches + `500` extension lifecycles with `0 KiB` post-destroy RSS growth), and `STRESS-005` (`2 MiB` text block + `5,000`-block paste ceiling + over-deep hostile JSON rejection).
3. **Self-Contained Packaging & Isolated Consumer Verification (`REL-001`..`REL-003`):**
   - [`pack-react-native.sh`](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/tools/release/pack-react-native.sh) compiles ESM `dist/*.js` + `dist/*.d.ts`, stages `cpp/include/ravz_ffi.h`, produces `ravz-react-native-0.1.0.tgz` (`82,082 B`), `SHA256SUMS`, and `sbom.json`.
   - [`verify-standalone-consumer.sh`](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/tools/release/verify-standalone-consumer.sh) installs the packed `.tgz` into an isolated `/tmp` directory with zero monorepo access and verifies unpacked C++17 JSI compilation, strict `tsc --noEmit`, Node ESM runtime execution, custom blocks/inlines, and `FFI-ABI-MISMATCH`.

```mermaid
flowchart LR
    Src["Core Rust + bindings/ffi<br/>(LTO + unwind + remap-path-prefix)"] -->|"build-{host,android,ios}.sh"| Prebuilt["Stripped Native Binaries<br/>libravz_ffi.so (1.35 MB) / XCFramework"]
    TS["packages/react-native/src"] -->|"tsc + ESM specifier fixup"| Dist["dist/*.js + dist/*.d.ts"]
    Prebuilt --> Pkg["npm pack -> .tgz (82 KB host slice) + SHA256SUMS + sbom.json"]
    Dist --> Pkg
    Pkg --> Checks["verify-bundle-size + verify-release-package + verify-zero-deps"]
    Checks --> Iso["verify-standalone-consumer.sh (/tmp isolated Tally sim)"]
```
