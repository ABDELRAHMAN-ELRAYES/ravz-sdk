# Ravz SDK — Engineering Documentation

Authoritative engineering documentation for **`ravz-sdk`**—a cross-platform, embeddable block-based document editor SDK built around a pure-Rust (`std`-only, `#![forbid(unsafe_code)]`, zero external dependencies) core.

## 1. Implementation Status Legend

| Status | Meaning |
| --- | --- |
| **Implemented** | Verified in executable source code, contracts/schemas, passing automated tests, conformance vectors, and release benchmarks. |
| **Partially Implemented** | Core primitives exist and pass tests, while a sub-capability (e.g. `window/` via `ADR-R03` or physical device verification) is gated for a downstream phase. |
| **Planned** | Scheduled on the SDK roadmap; not yet implemented in executable code. |
| **Legacy** | Active pre-Phase-0 bridge/package implementation (`bindings/ffi`, `packages/react`, `packages/react-native`) preserved with passing tests until migrated onto the Phase 03–05 facade. |
| **Deprecated** | Superseded contract or API retained strictly for backward compatibility. |

---

## 2. Multi-Phase SDK Roadmap & Status Matrix

| Phase | Phase Name | Status | Concrete Deliverables & Milestones |
| --- | --- | --- | --- |
| **Phase 00** | **Foundations, Contracts, Enforcement & Spikes** | **Implemented** | Pinned workspace, `contracts/` meta-schemas & error registry, `tools/tokens-gen`, `tools/arch-check`, `S01`–`S10` ADRs, spikes `S-1`..`S-8` (`S-5`/`S-6` device runs pending). |
| **Phase 01** | **Block Document Engine (`ravz-doc`)** | **Implemented** | Normalized block store, derived `children_by_parent`, base-62 `PositionKey`, 14 built-ins, UTF-8/UTF-16/grapheme `RichText`, bounded codec, SHA-256 fingerprints, `DocumentStorage` port, `ADR-D01`–`D11`. |
| **Phase 02** | **Headless Editor Engine (`ravz-editor`)** | **Implemented** | `RollbackJournal`, `PositionMap`, 35 `Command`s, `CapabilitiesCache`, IME `CompositionState`, `HistoryStack` rebasing, `DocumentSlice`, `DecorationSet`, `EditorSnapshot` seams, `ADR-E01`–`E13`. |
| **Phase 03** | **Platform-Neutral Rendering Engine (`ravz-render`)** | **Implemented** (`window/` **Planned** via `ADR-R03`) | `RenderTree` (`Arc<BlockNode>`), `ViewRegistry` + islands + unknown placeholders, derived list/table/a11y `Semantics`, 38 style roles, `PatchOp` + `RenderSession` (`4.24 µs` at `100k` blocks), `GeometryPort` (`Q26.6`), `ReferenceRenderer`, 51 `render` vectors, `ADR-R01`–`R12`. |
| **Phase 04** | **Bindings, Boundary Protocol & Public Runtime (`ravz-api`)** | **Implemented** (Mobile device runs pending) | `#![forbid(unsafe_code)]` `ravz-api` facade, `v1.0` boundary schemas + 20 `api` vectors, single-source TS/Swift/Kotlin/Dart codegen, `ravz-wasm` (`321.7 KiB` gzip) + `@ravz/core` store, 16 KB `ravz-uniffi` + Swift/Kotlin modules, `ADR-B01`–`B11`. |
| **Phase 05** | **Extension Host & Public API Freeze Candidate (`ravz-extension`)** | **Implemented** | `#![forbid(unsafe_code)]` `ravz-extension` host, 25 `ext` vectors byte-identical across Rust/WASM/C-ABI, `contracts/api/` tiers & 5-language snapshots, executed deprecation proof, 3 reference extensions + fault pack with zero engine edits, `ADR-X01`–`X07`. |
| **Phase 06** | **Web Headless Primitives & Composable DOM Adapter** | **Legacy / Planned** | Pre-Phase-0 `@ravz-sdk/react` WASM store is **Legacy**; `ravz-render` patch-driven DOM adapter, real browser `GeometryPort`, and Web `ADR-R03` virtualization gate are **Planned**. |
| **Phase 07** | **Design System, Themes & Complete Web Editor Kit** | **Planned** | Production visual tokens (`contracts/tokens/tokens.json` ratification), WCAG AA/AAA themes, accessible toolbars/menus, and Complete Editor built strictly over public composable APIs. |
| **Phase 08** | **Mobile Native & React Native Adapters (iOS, Android, RN)** | **Legacy / Planned** | Pre-Phase-0 `@ravz-sdk/react-native` JSI package is **Legacy**; native TextKit 2 / Android Views / Compose adapters, physical `S-5`/`S-6` IME sign-off, and mobile `ADR-R03` gate are **Planned**. |
| **Phase 09** | **Flutter Cross-Platform Adapter** | **Planned** | `dart:ffi` binding, Flutter `RenderEditable` / `SemanticsProperties` adapter, and full `render` conformance certification. |
| **Phase 10** | **Interchange, Markdown/HTML IO & Sync Seams** | **Planned** | Lossless-or-diagnosed Markdown/HTML import-export, storage adapter reference kits, and collaborative transport adapters over `CommitSink` / `apply_remote`. |
| **Phase 11** | **Production Hardening, Fuzzing Campaigns & 1.0 Release** | **Planned** | Multi-hour `cargo-fuzz` CI, 32-bit targets, signed reproducible multi-registry releases (`npm`, Maven, XCFramework, `pub.dev`), and troubleshooting guides. |

### Diagram 1 — Phase Dependencies Graph

```mermaid
flowchart LR
    P0["Phase 00: Contracts & Tooling (Implemented)"] --> P1["Phase 01: ravz-doc (Implemented)"]
    P1 --> P2["Phase 02: ravz-editor (Implemented)"]
    P2 --> P3["Phase 03: ravz-render (Implemented; window/ Deferred ADR-R03)"]
    P3 --> P4["Phase 04: ravz-api & Platform Bindings (Implemented)"]
    P3 --> P5["Phase 05: Extension Host & API Freeze (Implemented)"]
    P4 --> P6["Phase 06: Web Headless DOM Adapter (Legacy / Planned)"]
    P5 --> P6
    P6 --> P7["Phase 07: Tokens, Themes & Complete Editor (Planned)"]
    P4 --> P8["Phase 08: iOS, Android & React Native (Legacy / Planned)"]
    P5 --> P8
    P4 --> P9["Phase 09: Flutter Adapter (Planned)"]
    P2 --> P10["Phase 10: Markdown/HTML IO & Sync Adapters (Planned)"]
    P7 --> P11["Phase 11: Hardening & Signed 1.0 Release (Planned)"]
    P8 --> P11
    P9 --> P11
    P10 --> P11
```

---

## 3. Complete Documentation Map

### System-Wide Architecture, Contracts & Decisions
- [System Architecture](architecture/overview.md) — Whole-SDK topology, subsystem status table, ownership, dependency/security boundaries, and runtime gates (6 inline Mermaid diagrams).
- [Boundary & Threading Architecture](architecture/boundary-and-threading.md) — Narrow 5-function carrier ABI, per-editor locking, lock-free callbacks, fault state machine, and disposal contract.
- [Extension System Architecture](architecture/extension-model.md) — `ravz-extension` trust model (`ADR-X03`), lifecycle, conflict policies, quarantine, and persistence interplay.
- [Extension Authoring Guide](guides/extensions.md) — Developer guide for `T1` declarative and `T2` experimental extensions.
- [Public API Reference (Generated)](api/README.md) & [Public API Review Log](api-review-log.md) — Frozen `0.1.0` Freeze Candidate across Rust, TypeScript, Swift, Kotlin, and Dart.
- [Ownership Matrix](architecture/ownership.md) — Single authoritative owner for every SDK domain.
- [Rendering Strategy](architecture/rendering-strategy.md) — Confirmed Design B architecture, two-channel patches, and windowing readiness.
- [Platform Support Matrix](architecture/platform-matrix.md) — Verified vs unverified matrix across Rust, Web, RN, iOS, Android, and Flutter.
- [Repository File Structure](file-structure/ravz-sdk-file-structure.md) — Canonical crate, contract, binding, package, and CI layout.
- [System & Phase 00 ADRs (`SYS-ADR-001`..`005`, `S01`..`S10`)](adr/README.md) — Cross-pillar architectural laws and foundation decisions.
- [Contracts & Version Vocabulary](../contracts/README.md) — Schemas, tokens, style roles, a11y semantics, conformance protocol, and platform-renderer contract.
- [Generated Invariant & Error Catalog](invariants.md) — Auto-generated from [`contracts/errors/codes.json`](../contracts/errors/codes.json).
- [Risk Register](risk-register.md) & [Glossary](glossary.md).

### Completed Phase Documentation Packages
- **Phase 00 — Foundations & Spikes (`Implemented`):** [README](phases/phase-00/README.md) · [Specification](phases/phase-00/specification.md) · [Spike Results](phases/phase-00/spike-results.md) · [Operations & Testing](phases/phase-00/operations-and-testing.md) · [Verification Report](phases/phase-00/verification-report.md)
- **Phase 01 — Block Document Engine (`Implemented`):** [README](phases/phase-01/README.md) · [Specification](phases/phase-01/specification.md) · [Operations & Testing](phases/phase-01/operations-and-testing.md) · [Verification Report](phases/phase-01/verification-report.md) · [ADRs (`ADR-D01`–`D11`)](phases/phase-01/adr/README.md)
- **Phase 02 — Headless Editor Engine (`Implemented`):** [README](phases/phase-02/README.md) · [Specification](phases/phase-02/specification.md) · [Operations & Testing](phases/phase-02/operations-and-testing.md) · [Verification Report](phases/phase-02/verification-report.md) · [ADRs (`ADR-E01`–`E13`)](phases/phase-02/adr/README.md)
- **Phase 03 — Rendering Engine (`Implemented`):** [README](phases/phase-03/README.md) · [Specification](phases/phase-03/specification.md) · [Operations & Testing](phases/phase-03/operations-and-testing.md) · [Verification Report](phases/phase-03/verification-report.md) · [ADRs (`ADR-R01`–`R12`)](phases/phase-03/adr/README.md)
- **Phase 04 — Bindings & Public Runtime (`Implemented`):** [README](phases/phase-04/README.md) · [Specification](phases/phase-04/specification.md) · [Budget Reconciliation](phases/phase-04/budget-reconciliation.md) · [RN & Flutter Readiness](phases/phase-04/rn-and-flutter-readiness.md) · [Operations & Testing](phases/phase-04/operations-and-testing.md) · [Verification Report](phases/phase-04/verification-report.md) · [ADRs (`ADR-B01`–`B11`)](phases/phase-04/adr/README.md)
- **Phase 05 — Extension Host & Public API Freeze (`Implemented`):** [README](phases/phase-05/README.md) · [Audit & Alignment](phases/phase-05/audit-and-alignment.md) · [Handler Spike](phases/phase-05/spike-handler-boundary.md) · [Specification](phases/phase-05/specification.md) · [Operations & Testing](phases/phase-05/operations-and-testing.md) · [Verification Report](phases/phase-05/verification-report.md) · [ADRs (`ADR-X01`–`X07`)](phases/phase-05/adr/README.md)

---

## 4. Phase Documentation Standards

Every completed phase `XX` under `docs/phases/phase-XX/` must ship four synchronized artifacts (zero empty placeholder folders for unbuilt future phases):
1. **`README.md`:** Status header, subsystem inventory table, state/dataflow architecture, cross-phase seams, and 5 inline Mermaid diagrams.
2. **`specification.md`:** Normative domain algorithms, state machines, wire/port contracts, error codes linked to `contracts/`, and 5 inline Mermaid diagrams.
3. **`operations-and-testing.md`:** Failure/recovery runbook, provisional/ratified resource ceilings and latency budgets, test/oracle/fuzz/benchmark tables, and 1 inline Mermaid diagram.
4. **`adr/` (+ `verification-report.md`):** Immutable `ADR-<PREFIX>NN-*.md` records indexed by `adr/README.md`, plus an honest host/hardware verification report.
