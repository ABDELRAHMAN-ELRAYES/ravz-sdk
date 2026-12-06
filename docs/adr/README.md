# Architecture Decision Records (`SYS-ADR` & Phase 0 `S01`–`S10`)

## System ADRs (`SYS-ADR`)
| ADR | Title | Status | Revisit Trigger |
| --- | --- | --- | --- |
| [SYS-ADR-001](SYS-ADR-001-pure-rust-std-zero-external-deps.md) | Pure-Rust `std` Shared Core with Zero External Dependencies | Accepted | Only if a specific cryptographic or OS requirement proves infeasible in `std` |
| [SYS-ADR-002](SYS-ADR-002-sdk-scope-excludes-persistence-auth-sync.md) | SDK Scope Excludes Persistence, Auth, Sync, and v1 Collaboration | Accepted | Only if product charter expands beyond an embeddable editor SDK |
| [SYS-ADR-003](SYS-ADR-003-three-pillar-inward-architecture.md) | Three-Pillar, Four-Layer Inward-Pointing Architecture | Accepted | If pillar package boundaries require separate repository distribution |
| [SYS-ADR-004](SYS-ADR-004-incremental-ffi-deltas.md) | Localized Incremental Deltas Across Platform Boundaries | Accepted | If shared-memory read views supersede serialized delta buffers |
| [SYS-ADR-005](SYS-ADR-005-language-neutral-contracts-and-conformance.md) | Language-Neutral Contracts and Cross-Platform Conformance Vectors | Accepted | When adding binary wire schemas alongside JSON vectors |

## Phase 0 Foundation & Platform Boundary ADRs (`S01`–`S10`)
| ADR | Title | Status |
| --- | --- | --- |
| [S01](S01-platform-binding-technology.md) | Platform Binding Technology per Target | Accepted with unproven assumptions |
| [S02](S02-rendering-strategy-design-b.md) | Rendering Strategy: Design B vs Design A | Accepted with unproven assumptions |
| [S03](S03-tokens-and-styling-strategy.md) | Design Token Format and Styling Strategy | Accepted |
| [S04](S04-icon-strategy.md) | Internal Icon Strategy | Accepted |
| [S05](S05-repository-and-tooling.md) | Repository Layout, Tooling, and Distribution Strategy | Accepted |
| [S06](S06-version-vocabulary.md) | Version Vocabulary and Contract Compatibility Rules | Accepted |
| [S07](S07-platform-support-and-rollout.md) | Platform Support Matrix and Rollout Order | Proposed — awaiting user confirmation |
| [S08](S08-boundary-design-and-panic-strategy.md) | Boundary Design: Encoding, Batching, Threading, and Panic Strategy | Accepted |
| [S09](S09-license-and-distribution.md) | License and Distribution Model (`Apache-2.0 OR MIT`) | Accepted |
| [S10](S10-generated-files-policy.md) | Generated Files Policy and Drift Detection | Accepted |

## Phase-Scoped ADR Packages
- **Phase 01 — Block Document Engine (`ADR-D01`–`D11`):** [docs/phases/phase-01/adr/README.md](../phases/phase-01/adr/README.md)
- **Phase 02 — Headless Editor Engine (`ADR-E01`–`E13`):** [docs/phases/phase-02/adr/README.md](../phases/phase-02/adr/README.md)
- **Phase 03 — Platform-Neutral Rendering Engine (`ADR-R01`–`R12`):** [docs/phases/phase-03/adr/README.md](../phases/phase-03/adr/README.md)
- **Phase 04 — Bindings, Boundary Protocol & Public Runtime (`ADR-B01`–`B11`):** [docs/phases/phase-04/adr/README.md](../phases/phase-04/adr/README.md)
- **Phase 05 — Extension Host & Public API Governance (`ADR-X01`–`X07`):** [docs/phases/phase-05/adr/README.md](../phases/phase-05/adr/README.md)
