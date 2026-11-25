# System Architecture Decision Records (`SYS-ADR`)

| ADR | Title | Status | Revisit Trigger |
| --- | --- | --- | --- |
| [SYS-ADR-001](SYS-ADR-001-pure-rust-std-zero-external-deps.md) | Pure-Rust `std` Shared Core with Zero External Dependencies | Accepted | Only if a specific cryptographic or OS requirement proves infeasible in `std` |
| [SYS-ADR-002](SYS-ADR-002-sdk-scope-excludes-persistence-auth-sync.md) | SDK Scope Excludes Persistence, Auth, Sync, and v1 Collaboration | Accepted | Only if product charter expands beyond an embeddable editor SDK |
| [SYS-ADR-003](SYS-ADR-003-three-pillar-inward-architecture.md) | Three-Pillar, Four-Layer Inward-Pointing Architecture | Accepted | If pillar package boundaries require separate repository distribution |
| [SYS-ADR-004](SYS-ADR-004-incremental-ffi-deltas.md) | Localized Incremental Deltas Across Platform Boundaries | Accepted | If shared-memory read views supersede serialized delta buffers |
| [SYS-ADR-005](SYS-ADR-005-language-neutral-contracts-and-conformance.md) | Language-Neutral Contracts and Cross-Platform Conformance Vectors | Accepted | When adding binary wire schemas alongside JSON vectors |
