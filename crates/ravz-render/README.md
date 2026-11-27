# `ravz-render` — Platform-Neutral Rendering Engine (Phase 3)

Pure-Rust (`std` only, `#![forbid(unsafe_code)]`) rendering engine that projects `ravz-editor` state into inert, deterministic, diffable render trees, incremental epoch-governed patches, accessibility semantics, and geometry port contracts.

## Core Principles

1. **Derived & Disposable:** `RenderTree` is never an authority. Incremental updates (`RenderSession::update` + `patch::apply`) are guaranteed byte-identical to a fresh `build_full` (`REN-005`).
2. **Describe What to Show, Never How to Draw (`Design B`, `ADR R01`):** Emits closed style-role/token references (`ADR R08`), derived list markers and table coordinates (`ADR R10`), accessibility semantics (`ADR R05`), and selection/decoration channels (`ADR R09`), with zero UI, DOM, font, shaping, or graphics dependencies.
3. **Hostile-Input Safe & Total (`ADR R12`):** Iterative stack-based traversals and iterative `Drop`, bounded `RenderLimits` (`REN-019`..`REN-028`), URL scheme classification (`REN-015`), and opaque island snapshots (`untrusted: true`).

## Stability Tiering

All public items in `ravz-render` are **internal / experimental** engine contracts consumed by `ravz-conformance`, `ravz-api` (Phase 4), and `ravz-extension` (Phase 5) prior to the Phase 5 extension freeze.
