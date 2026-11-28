# ADR-R12: Hostile-Input Safety, `REN-019`..`REN-028` Resource Ceilings, `LinkPolicy` & Session Atomicity

- **Status:** Accepted
- **Date:** 2026-11-28
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 03 — `crates/ravz-render/src/{config.rs,session/driver.rs,views/island.rs}`, `tests/security/hostile-inputs/render-corpus.json`, `crates/ravz-render/fuzz/`

## Context

`ravz-render` ingests untrusted documents, third-party extension properties, arbitrary URLs, and adversarial decoration/patch streams. Any panic, stack overflow, unbounded allocation, or `javascript:` URL pass-through compromises every embedding application.

## Decision

1. **Compiler-Enforced Memory & Panic Safety:** `#![forbid(unsafe_code)]` and `#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic))]` across `crates/ravz-render`.
2. **Iterative Traversals & Drop:** Zero recursion over tree depth in build, diff, apply, projection, or `BlockNode::drop` (verified on `3,000`-deep chain on a `256 KiB` stack).
3. **Hard-Capped `RenderLimits` (`REN-019`..`REN-028`):** Every resource dimension (`max_nodes`, `max_depth`, `max_runs_per_block`, `max_decorations_per_set`, `max_decorations_per_block`, `max_segments_per_block`, `max_ops_per_update`, `max_update_bytes`, `max_attr_bytes`, `max_island_prop_bytes`, `max_diagnostics`, `max_fragments`) enforces both configurable defaults and immutable `hard_ceilings()`, plus cooperative `CancellationHook` (`SER-CANCELLED`).
4. **Explicit `LinkPolicy` Classification (`REN-015`):** Classifies URLs into `Safe` (`https`, `http`, `mailto`, `tel`, explicit relative `/`, `./`, `../`, `#`, `?`), `Unsafe` (`javascript:`, `vbscript:`, `data:`, `file:`, `blob:`, `//`, control chars, `> 4096 B`), and `Unknown` (other valid schemes unless allowlisted). Non-`Safe` links are inert and emit `REN-015`.
5. **Untrusted Island Tagging & Unwind Atomicity:** Island JSON snapshots carry `untrusted: true`; `RenderSession::update` commits state only after all fallible checks pass, verified via `catch_unwind` + `arm_fault_injection_mid_update`.

## Alternatives Considered

- **Silently deleting unsafe links from `Run`s:** Rejected because silent deletion obscures hostile content diagnostics and prevents host UIs from showing inert-link warnings.
- **Relying on `max_depth = 32` instead of iterative `Drop`:** Rejected because programmatic/fuzz construction of deeper trees could still overflow small mobile worker stacks.

## Consequences

- **Positive:** 100% deterministic rejection on all 10 limit codes (`render-limit-019`..`028`), hostile corpus, and 784 structured fuzz runs (`fuzz_update` caught and fixed seed=1 stale self-reuse bug).
- **Negative:** Multi-hour coverage-guided `cargo-fuzz` libFuzzer runs require a nightly CI runner (`R-15`).
- **Trade-offs:** Bounded canonical update byte-length verification (`REN-025`) adds `~1 µs` per localized update in exchange for strict payload caps.

## When to Revisit

When provisioning nightly `cargo-fuzz` CI jobs and when Phase 05 introduces sandboxed extension host quotas.

## Related Decisions & Docs

- [ADR-D07: URL Allowlist & Host Media Refs](../../phase-01/adr/ADR-D07-url-allowlist-and-host-media-refs.md)
- [S08: Boundary Design & Panic Strategy](../../../adr/S08-boundary-design-and-panic-strategy.md)
- [Phase 03 Operations & Testing](../operations-and-testing.md)
