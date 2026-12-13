# SYS-ADR-003: Three-Pillar, Four-Layer Inward-Pointing Architecture

- **Status:** Accepted
- **Scope:** System-Wide

## Context

Coupling document schemas to editing selection/history or coupling editing commands to React Native / UIKit views causes semantic drift across platforms and makes headless verification impossible.

## Decision

Organize `ravz-sdk` into **three pillars** across **four inward-pointing layers**:
1. **Pillar 1 — Block Document Engine (`crates/ravz-doc/src/richtext`, `crates/ravz-doc`):** Canonical block structure, ordering, rich text, invariants, and serialization.
2. **Pillar 2 — Headless Editor Engine (`crates/ravz-doc/src/kernel`, `crates/ravz-editor/src/history`, `crates/ravz-editor/src/plugins`, `crates/ravz-editor`):** Selection, commands, invertible operations, atomic rollback journals, IME composition, and undo/redo.
3. **Pillar 3 — Platform Integration & Rendering (`bindings/*`, `packages/*`):** C-ABI boundary, native input/IME adapters, granular per-block stores, and native views.

Dependencies point strictly inward (`platforms -> bindings -> Pillar 2 -> Pillar 1 -> Rust std`), enforced by `tools/arch-check/verify-architecture.sh`.

## Consequences

- **Positive:** Pillar 1 and Pillar 2 are 100% testable headlessly in milliseconds without emulators; every target platform inherits identical editing behavior.
- **Negative:** Requires explicit coordinate/intent translation at the Pillar 2 ↔ Pillar 3 boundary.

## When to Revisit

Only if pillar packages need to be published as separate standalone Rust crates.
