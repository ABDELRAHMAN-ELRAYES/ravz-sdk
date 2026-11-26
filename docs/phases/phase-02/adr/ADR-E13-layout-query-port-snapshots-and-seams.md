# ADR-E13: `LayoutQuery` Port, `EditorSnapshot`, Privacy-Safe `TelemetryPort`, `CommitSink`, & Sync Seams

- **Status:** Accepted
- **Date:** 2026-11-26
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 02 — `crates/ravz-editor/src/state/{ports.rs, snapshot.rs}`, `crates/ravz-editor/src/dispatch/seams.rs`

## Context

A headless Rust editor engine cannot directly measure wrapped visual lines, query BiDi/RTL visual arrow directions, write to host storage, or call external telemetry SDKs without violating pure-`std` isolation (`SYS-ADR-001`) and SDK scope boundaries (`SYS-ADR-002`). Yet platform adapters, background renderers, and future sync layers need clean, testable seams for immutable snapshots, privacy-safe diagnostics, replayable commit streams, optimistic pending-commit reversion, and visual caret navigation.

## Decision

1. **Narrow `LayoutQuery` Trait Owned by `ravz-editor`:** Define `LayoutQuery` (`line_boundary`, `vertical_step` with `GoalColumn`, `visual_step` for BiDi/RTL) inside `ravz-editor` (deliberate narrowing of the file-structure layout boundary: the editor owns only the trait it consumes, while rendering/platform adapters supply implementations). When `LayoutQuery` is absent, dependent commands refuse deterministically with `CMD-LAYOUT-UNAVAILABLE` rather than guessing. Ship `FixedWidthFakeLayout` for headless testing.
2. **Thread-Safe `EditorSnapshot` & `EditorStateDump`:** `EditorSnapshot` (`Arc`-backed, `Send + Sync`, `O(1)` clone) exposes immutable historical state for background diffing/export, while `EditorStateDump` provides a whole-state comparable fingerprint proving dispatch atomicity.
3. **Privacy-Safe `TelemetryPort`:** `TelemetryEvent` carries only IDs, counts, offsets, and static codes—never user document text (verified by sentinel-string tests).
4. **Fire-and-Forget `CommitSink` & Optimistic Sync Seams:** `CommitSink::on_commit` receives serializable `CommitEntry` records (replaying `forward_ops` reproduces byte-identical documents; sink errors emit `CommitSinkError` without rolling back). `apply_remote` provides prefix-atomic remote application, and `acknowledge_pending` / `revert_pending` track and reverse rejected local commits.

## Alternatives Considered

- **Placing `LayoutQuery` in Phase 3 rendering and making `ravz-editor` depend on rendering:** Rejected because it violates strict inward dependency direction (`ravz-editor -> ravz-doc -> std`).
- **Guessing line width (e.g., 80 chars) when no layout is attached:** Rejected because silent heuristic guesses produce broken cursor jumps on mobile screens.
- **Logging free-form diagnostic strings containing text snippets:** Rejected due to end-user PII / document privacy leaks.

## Consequences

- **Positive:** Strict inward dependency graph preserved, 100% deterministic headless testing of RTL/wrapped caret movement via `FixedWidthFakeLayout`, zero PII in telemetry, and replayable commit streams ready for Phase 10 sync/persistence.
- **Negative:** Retaining old `EditorSnapshot`s keeps their underlying `DocumentSnapshot` alive in memory until dropped.
- **Trade-offs:** Keeps all seams synchronous and pure-`std`, delegating async I/O and real typography measurement to host/platform layers.

## When to Revisit

When Phase 3 / Phase 6 platform renderers implement `LayoutQuery` adapters and Phase 10 connects `CommitSink` / `apply_remote` / `revert_pending` to a sync engine.

## Related Decisions & Docs

- [SYS-ADR-001](../../../adr/SYS-ADR-001-pure-rust-std-zero-external-deps.md)
- [SYS-ADR-002](../../../adr/SYS-ADR-002-sdk-scope-excludes-persistence-auth-sync.md)
- [ADR-E04: History Grouping & Foreign-Origin Rebasing](ADR-E04-clock-injected-history-grouping.md)
- [Ownership Matrix](../../../architecture/ownership.md) | [Phase 02 Verification Report](../verification-report.md)
