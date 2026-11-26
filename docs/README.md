# Ravz SDK — Engineering Documentation

Welcome to the authoritative engineering documentation for **`ravz-sdk`**—a standalone, cross-platform, embeddable Notion-like block-based document editor SDK powered by a shared pure-Rust (`std`-only, zero external dependencies) core.

## Status Legend

- **Implemented**: Code, schemas, tests, benchmarks, and CI enforcement exist and pass in this repository.
- **Planned**: Designed seam or downstream pillar scheduled for a future implementation part.

## Six-Part Implementation Roadmap

| Phase | Deliverable | Documentation | Status |
| --- | --- | --- | --- |
| **Phase 01** | **Block Document Engine** (`crates/ravz-doc/src/richtext`, `crates/ravz-doc`, `crates/ravz-conformance`, `contracts/schemas/v1/document`, conformance vectors, benchmarks) | [`docs/phases/phase-01/`](phases/phase-01/README.md) | **Implemented** |
| **Phase 02** | **Headless Editor Engine** (`crates/ravz-doc/src/kernel`, `crates/ravz-editor/src/history`, `crates/ravz-editor/src/plugins`, `crates/ravz-editor`, `contracts/schemas/v1/editor`, conformance vectors, tx latency benchmarks) | [`docs/phases/phase-02/`](phases/phase-02/README.md) | **Implemented** |
| **Phase 03** | **C-ABI FFI & React Native SDK** (`bindings/ffi`, `packages/react-native`, New Architecture C++ JSI, IME/UTF-16 adapter, themes, overlays) | [`docs/phases/phase-03/`](phases/phase-03/README.md) | **Implemented** |
| **Part 4** | **Cross-FFI Extensibility & Public SDK API Stabilization** (custom blocks, inline nodes, commands, shortcuts, custom renderers) | [`docs/phases/phase-04/`](phases/phase-04/README.md) | **Implemented** |
| **Part 5** | **Performance Profiling, Stress Gates & Release Packaging** (device profiling, 10k–50k soak tests, prebuilt native binaries) | [`docs/phases/phase-05/`](phases/phase-05/README.md) | **Implemented** |
| **Part 6** | **Native Android, Native iOS & Flutter Platforms** (`bindings/{kotlin,swift,dart}`, `native/{android,ios,flutter}`) | `docs/phases/phase-06/` | Planned |

### Phase Dependencies Graph

```mermaid
flowchart LR
    P1["Phase 01: Block Document Engine (Implemented)"] --> P2["Phase 02: Headless Editor Engine (Implemented)"]
    P2 --> P3["Phase 03: C-ABI FFI and React Native SDK (Implemented)"]
    P3 --> P4["Phase 04: Cross-FFI Extensibility and Public API (Implemented)"]
    P4 --> P5["Phase 05: Perf, Stress and Release Packaging (Implemented)"]
    P4 -. "planned" .-> P6["Phase 06: Native Android, iOS and Flutter (Planned)"]
```

## Documentation Map

### System-Wide Architecture & Decisions
- [System Architecture](architecture/overview.md) — Four-layer model, three core pillars, ownership matrix, dependency laws, and security boundaries.
- [Ownership Matrix](architecture/ownership.md) — Single authoritative owner for every SDK concept.
- [Platform Support Matrix](architecture/platform-matrix.md) — Verified vs unverified status across Rust, Web, RN, iOS, Android, and Flutter.
- [Risk Register](risk-register.md) — Seeded architectural/platform risks and Phase 6/7 prompt corrections.
- [Glossary](glossary.md) — Standard SDK terminology and version vocabulary.
- [System & Phase 0 ADRs (`SYS-ADR-001`..`005`, `S01`..`S10`)](adr/README.md) — Foundational cross-pillar and Phase 0 decisions.

### Phase 00 — Foundations, Contracts, Enforcement & Platform Spikes (**Implemented — Overlay**)
- [Phase 00 Overview](phases/phase-00/README.md) — Audit overlay note and reading order.
- [Phase 00 Specification](phases/phase-00/specification.md) — Meta-schemas, error registry rules, runner protocol, toy model, measurement method.
- [Phase 00 Spike Results & Provisional Budgets](phases/phase-00/spike-results.md) — Hypothesis verdicts (`H-R`..`H-B`), `S-1`..`S-8` outcomes, and provisional budgets.
- [Phase 00 Operations & Human Protocols](phases/phase-00/operations-and-testing.md) — `make phase0-check` and mobile hardware checklists.
- [Phase 00 Verification Report](phases/phase-00/verification-report.md) — Host inventory, exact gate proofs, and name-reservation action items.

### Phase 01 : Block Document Engine (**Implemented**)
- [Phase 01 Architecture Overview](phases/phase-01/README.md) — Normalized store, derived index, `DocumentSnapshot`, base-62 fractional ordering, rich-text coordinates, codec, and `DocumentStorage` port (5 inline Mermaid diagrams).
- [Phase 01 Normative Specification](phases/phase-01/specification.md) — Wire schemas, 12 built-in block contracts, ordering math, UTF-8 ↔ UTF-16 ↔ grapheme rules, transactions, SHA-256 fingerprints, `LoadMode::Recovering`, and `ID-*`..`SER-*` error catalog (5 inline Mermaid diagrams).
- [Phase 01 Operations, Limits & Testing](phases/phase-01/operations-and-testing.md) — Recovery runbook, resource ceilings, hostile-input corpus, naive tree oracle, PRNG property runner, conformance inventory, and verified release benchmarks (1 inline Mermaid diagram).
- [Phase 01 Verification Report](phases/phase-01/verification-report.md) — Hardening audit and command verification results.
- [Phase 01 ADRs (`ADR-D01`..`D11`)](phases/phase-01/adr/README.md) — Document engine design decisions and revisit criteria.
- [Generated Invariant & Error Catalog](invariants.md) — Auto-generated from `contracts/errors/codes.json`.

### Phase 02 — Headless Editor Engine (**Implemented**)
- [Phase 02 Architecture Overview](phases/phase-02/README.md) — Localized journaled transactions, `EditorSnapshot`, `RecentChangeLog`, `PositionMap`, `AnchorTable`, `CapabilitiesCache`, `HistoryStack` rebasing, IME `CompositionState`, and `EditorEngine` seams (5 inline Mermaid diagrams).
- [Phase 02 Normative Specification](phases/phase-02/specification.md) — `Selection`, `Command`s, key behavior policies, `InputIntent`, `InputRuleSet`, `Keymap`, `DocumentSlice` codec, and `TX-*`..`EDT-*` error catalog (5 inline Mermaid diagrams).
- [Phase 02 Operations, Limits & Testing](phases/phase-02/operations-and-testing.md) — Refusal/rollback runbook, provisional resource limits, `FullCloneTxOracle`, `MarkerPositionOracle`, hostile clipboard corpus, and verified release latency baselines (1 inline Mermaid diagram).
- [Phase 02 Verification Report](phases/phase-02/verification-report.md) — Sub-phase 2.0 audit, hardening summary, and exact verification command results.
- [Phase 02 ADRs (`ADR-E01`..`E13`)](phases/phase-02/adr/README.md) — Editor engine design decisions, unproven assumptions, and revisit criteria.

### Phase 03 — C-ABI FFI & React Native SDK (**Implemented**)
- [Phase 03 Architecture Overview](phases/phase-03/README.md) — Hand-written `extern "C"` C-ABI, C++ JSI `HostObject`, granular `EditorStore`, IME/UTF-16 adapter, and frequency-separated overlays.
- [Phase 03 Normative Specification](phases/phase-03/specification.md) — C-ABI ownership, JSI API, input/IME/RTL/Emoji rules, 12 block specs, accessibility roles, theme tokens, and `FFI-*`..`A11Y-*` catalog.
- [Phase 03 Operations, Limits & Testing](phases/phase-03/operations-and-testing.md) — Honest Linux host vs Android/iOS hardware test matrix, ASan leak verification, `0`-rerender proof, and profiling guide.
- [Phase 03 ADRs (`ADR-F01`..`F03`, `ADR-R01`..`R08`)](phases/phase-03/adr/README.md) — FFI & React Native SDK design decisions and revisit criteria.

### Phase 04 — Cross-FFI Extensibility & Public SDK API Stabilization (**Implemented**)
- [Phase 04 Architecture Overview](phases/phase-04/README.md) — Cross-FFI declarative extension manifests, sealed post-init registries, fault-isolated custom renderers, and locked public API boundary.
- [Phase 04 Normative Specification](phases/phase-04/specification.md) — Declarative extension ABI schema, bounded quotas, `EXT-REG-*` / `THM-*` / `API-*` error catalog, and `API-001`/`API-002` contract.
- [Phase 04 Operations & Testing](phases/phase-04/operations-and-testing.md) — Conformance vectors, N-API extension integration tests, ASan manifest leak checks, and `tallyExtensions` showcase.
- [Phase 04 ADRs (`ADR-X01`..`X08`)](phases/phase-04/adr/README.md) — Extensibility, fault-isolation, theme validation, and public SDK surface decisions.

### Phase 05 — Performance Hardening, Stress Testing & SDK Release (**Implemented**)
- [Phase 05 Architecture Overview](phases/phase-05/README.md) — `ADR-P07` `parentPatches` optimization, self-contained npm/CMake/CocoaPods packaging, and standalone consumer pipeline.
- [Phase 05 Normative Specification](phases/phase-05/specification.md) — Semver/ABI matrix (`REL-002`), ratified `PERF-*`/`STRESS-*`/`REL-*` gates, and binary size ceilings.
- [Phase 05 Operations & Profiling](phases/phase-05/operations-and-testing.md) — Perfetto & Xcode Instruments mobile runbook, measured host/soak baselines, and pre-publish audit checklist.
- [Phase 05 ADRs (`ADR-P01`..`P07`)](phases/phase-05/adr/README.md) — Performance, LTO/stripping, packaging, and delta-encoding design decisions.

### Reference & Planning Artifacts
- [Product & Technical Architecture Idea](architecture/idea-sdk.md)
- [Repository Structure](file-structure/ravz-sdk-file-structure.md)
- [SDK Reference Guide](guides/sdk-reference.md)
