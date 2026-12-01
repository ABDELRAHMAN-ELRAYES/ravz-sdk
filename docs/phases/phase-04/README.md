# Phase 04 — Bindings, Boundary Protocol & Public Runtime (`ravz-api`)

**Status:** `Implemented` (Rust `ravz-api`, Boundary Protocol `v1.0`, Web WASM + `@ravz/core`, Native `ravz-uniffi` + Swift/Kotlin/Dart modules, Reproducibility & Consumer Suites verified on Linux `x86_64`; iOS Simulator/device & Android NDK/device runtime runs pending macOS/mobile hardware per `§21.4`).

---

## 1. Subsystem Inventory & Status Matrix

| Component | Path | Responsibility | Status |
| --- | --- | --- | --- |
| **Boundary Protocol & Schemas** | [boundary-protocol.md](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/contracts/protocol/boundary-protocol.md), [naming-table.md](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/contracts/protocol/naming-table.md), `contracts/schemas/v1/boundary/*.schema.json` | Language-neutral `v1.0` handshake, config, batch envelope, 14 request kinds, results, `(epoch, seq)` events, and structured error schemas | **Implemented** |
| **Public Runtime Facade** | [crates/ravz-api](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/crates/ravz-api/src/lib.rs) | `#![forbid(unsafe_code)]` facade owning `RavzRuntime`, `O(1)` `HandleRegistry`, `Ready`/`Faulted`/`Disposed` state machine, `EditorCheckpoint` `group` rollback, `EventStreamManager`, `RecoveryCache`, and `EXPORT_MANIFEST` (`0` `Stable` items) | **Implemented** |
| **Single-Source Codegen** | [generate.mjs](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/tools/codegen/generate.mjs) | Generates TypeScript, Swift, Kotlin, and Dart protocol types, constants, and 139 error codes from one contract input hash (`3d22d9bc4577064a`) with `--check` drift gate | **Implemented** |
| **Web WASM Carrier & `@ravz/core`** | [bindings/wasm](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/bindings/wasm/src/lib.rs), [packages/wasm](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/packages/wasm/src/index.ts), [packages/core](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/packages/core/src/index.ts) | Pure-`std` `wasm32-unknown-unknown` (`321.7 KiB` gzip), SSR-safe loader, typed commands/intents, `RavzError`, lone-surrogate guard, and slice-flagged external store | **Implemented** |
| **Native Carrier & Mobile Modules** | [bindings/uniffi](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/bindings/uniffi/src/lib.rs), [Package.swift](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/Package.swift), [RavzCore.swift](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/native/ios/Sources/RavzCore/RavzCore.swift), [RavzEditor.kt](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/native/android/ravz-core/src/main/kotlin/dev/ravz/core/RavzEditor.kt) | Pure-`std` `RavzRustBuffer`/`RavzRustCallStatus` C-ABI, 16 KB ELF page alignment, `PrivacyInfo.xcprivacy`, R8 `consumer-rules.pro`, and RN/Flutter readiness | **Implemented** (Host Linux ASan/UBSan verified; iOS/Android device execution pending) |
| **Build, Reproducibility & CI** | `tools/build/{build-phase4-dist.sh, build-xcframework.sh, build-aar.sh, verify-reproducibility.sh}`, [bindings.yml](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/.github/workflows/bindings.yml) | SHA-256 `dist/manifest.json`, raw/gzip/brotli `size-report.json`, bit-for-bit clean-build reproducibility, isolated tarball consumer tests, and SHA-pinned GitHub Actions | **Implemented** |

---

## 2. Architecture & Dataflow Diagrams

### Diagram 1 — Inward Crate & Binding Dependency Graph (`§3.2`)

```mermaid
flowchart TD
    Consumers["@ravz/core (TS) | RavzCore (Swift) | dev.ravz.core (Kotlin) | Dart Types"]
    WasmBind["bindings/wasm (ravz-wasm)"]
    UniffiBind["bindings/uniffi (ravz-uniffi)"]
    LegacyFfi["bindings/ffi (Legacy Prototype Rewired)"]
    Api["crates/ravz-api (#![forbid(unsafe_code)] Public Facade)"]
    Render["crates/ravz-render (Phase 03)"]
    Editor["crates/ravz-editor (Phase 02)"]
    Doc["crates/ravz-doc (Phase 01)"]

    Consumers --> WasmBind & UniffiBind
    WasmBind --> Api
    UniffiBind --> Api
    LegacyFfi --> Api
    Api --> Render & Editor & Doc
    Render --> Editor --> Doc
```

### Diagram 2 — Single-Crossing Gesture Execution Sequence (`BND-018`)

```mermaid
sequenceDiagram
    participant App as Host (@ravz/core / Swift / Kotlin)
    participant Carrier as Narrow Carrier (ravz-wasm / ravz-uniffi)
    participant Api as RavzRuntime (crates/ravz-api)
    participant Eng as EditorEngine + RenderSession

    App->>Carrier: call(handle, BatchEnvelope JSON)
    Carrier->>Api: catch_panic -> decode_batch_envelope (BND-010, BND-016)
    Api->>Eng: Lock EditorSlot -> dispatch Command/Intent -> RenderSession::update
    Eng-->>Api: ChangeSet + PatchOps + SelectionView + SliceFlags
    Api->>Api: Release Mutex -> Optional on_notify (BND-007)
    Api-->>Carrier: Canonical BatchResult JSON (results + epoch:seq events + slices)
    Carrier-->>App: Apply patches & notify only matching SliceKey selectors
```

### Diagram 3 — Per-Editor Lifecycle & Fault State Machine (`§7.2`, `ADR-B08`)

```mermaid
stateDiagram-v2
    [*] --> Ready: create(CreateConfig) [epoch 1 snapshot]
    Ready --> Ready: call(BatchEnvelope) / drain()
    Ready --> Faulted: Contained unexpected panic (INTERNAL_PANIC, BND-011)
    Faulted --> Faulted: export_document (RecoveryCache) / query_capabilities
    Faulted --> Ready: replace_document (fresh epoch snapshot)
    Ready --> Disposed: dispose() / close()
    Faulted --> Disposed: dispose() / close()
    Disposed --> Disposed: Idempotent repeat dispose() -> OK (all other calls -> DISPOSED)
```

---

## 3. Navigation

- [Normative Specification](specification.md) — Wire protocol rules, request/event semantics, unit conversion, error mapping, and `BND-001`..`BND-020`.
- [Budget Reconciliation](budget-reconciliation.md) — Measured WASM/native sizes, `W1′`–`W5′` & `E1`–`E4` latencies, crossing counts, and mobile unbaselined status.
- [React Native & Flutter Readiness](rn-and-flutter-readiness.md) — `H-A7` cross-platform API-shape review and Phase 7 / Phase 9 consumer seams.
- [Operations & Testing](operations-and-testing.md) — Build commands, failure/recovery playbook, consumer suites, fuzzing, and hostile corpus.
- [Verification Report](verification-report.md) — Honest record of verified checks vs environment-gated mobile targets.
- [Phase 04 ADRs (`ADR-B01`–`ADR-B11`)](adr/README.md) & [Audit Alignment](audit-and-alignment.md).
