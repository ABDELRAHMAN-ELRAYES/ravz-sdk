# Phase 0 — Foundations and Platform Boundary

Establishes governance, contract meta-schemas, deterministic multi-platform token generation, skeleton conformance vectors, proven-to-fail architecture enforcement fixtures, pre-registered spikes with measured WASM baselines, and ADRs `S01`–`S10`.

## Overlay Note (Sub-phase 0.0 Audit)
This repository already implemented Parts 1–5 (`crates/ravz-doc`, `crates/ravz-editor`, `crates/ravz-conformance`, `bindings/ffi`, `packages/react`, `packages/react-native`) under `AGENTS.md` (`SYS-ADR-001`: pure-`std` zero external dependencies). Per user decision on `2026-11-26`, Phase 0 was overlaid on top of this repository without deleting existing engine crates or relaxing the zero-external-dependency rule.

## Reading Order
1. [specification.md](specification.md) — Contract meta-schemas, version vocabulary, runner protocol, toy engine spec, measurement method.
2. [spike-results.md](spike-results.md) — Hypothesis verdicts (`H-R`..`H-B`), spike outcomes (`S-1`..`S-8`), and provisional budgets.
3. [operations-and-testing.md](operations-and-testing.md) — Local verification commands and human-runnable mobile spike protocols.
4. [verification-report.md](verification-report.md) — Environment inventory, exact executed verification commands, and unverified gaps.
