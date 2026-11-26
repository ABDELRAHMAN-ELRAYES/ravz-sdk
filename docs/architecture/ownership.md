# Ravz SDK — Ownership Matrix

Defines the single authoritative owner for every concept across the SDK. No two layers may own the same fact.

| Concept | Single Authoritative Owner | Must Not Be Owned By |
| --- | --- | --- |
| Document content, structure, block IDs, fractional ordering, codec | `crates/ravz-doc` | Any UI framework, binding glue, or contract file |
| Selection, anchors, commands, cached capabilities, grouped history & rebasing, IME state machine, input rules, keymaps, decorations, clipboard slices, `LayoutQuery` trait, external-store seams | `crates/ravz-editor` | Platform adapters, native `TextInput` undo buffers, DOM |
| Concrete `LayoutQuery` typography/line-wrap implementations | Rendering & platform adapters (`packages/react`, `packages/react-native`, Phase 6 native) | `crates/ravz-editor` (owns only the narrow `LayoutQuery` trait per `ADR-E13`) |
| Incremental delta payloads & C-ABI/WASM boundary | `bindings/ffi` | Core domain crates or UI components |
| How to draw text, handle OS IME, and expose accessibility | Platform adapters (`packages/react`, `packages/react-native`, Phase 6 native) | Rust core |
| Meta-schemas, error/invariant codes, tokens, conformance vectors | `contracts/` (Rust authoritative for engine contracts) | Hand-edited generated files |
| Design token values | `contracts/tokens/tokens.json` | Individual components or platform stylesheets |
| Dependency direction & zero-dep rules | `tools/arch-check/` | Reviewer memory |
| Performance baselines and budgets | `tests/perf/baselines/` and ADRs | Informal claims |
| Spike conclusions | `docs/phases/phase-00/spike-results.md` and `docs/adr/S01..S10` | Code comments or chat history |
| Persistence, auth, billing, sync, workspaces | Consuming application | Anywhere inside `ravz-sdk` |
