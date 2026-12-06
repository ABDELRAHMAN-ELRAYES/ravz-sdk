# ADR-X03: Extension Trust Model, Capability Contract Checks & Hostile-Data Stance

**Purpose:** Define the security and trust boundary for Phase 5 extensions, distinguishing declared capability checks from sandboxing (`§6.1`, `§19`).

- **Status:** Accepted (`2026-12-06`)
- **Owners:** `crates/ravz-extension`, `crates/ravz-api`, `packages/core`
- **Related:** `SYS-ADR-001`, `SYS-ADR-002`, `ADR-S08`, `ADR-B08`

## Context
Developers extending an embeddable editor SDK need custom blocks, commands, shortcuts, and host-computed actions. Building an out-of-process or nested-WASM sandbox in v1 would add multi-frame IPC latency on synchronous editing paths while exceeding SDK scope (`§1.4`). Conversely, even trusted application or third-party extension packages can ship buggy handlers, malformed manifests, prototype-polluting JSON, or pathological input-rule patterns.

## Decision
1. **Trusted In-Process Code (Not a Security Sandbox):** Extensions execute in the same process and trust domain as the host application. `ExtensionHost` provides **fault containment and invariant protection—never OS, memory, or network isolation** against deliberately malicious code. Every architecture document, guide, and rustdoc states this explicitly.
2. **Declared `capabilities` Are Footprint Contracts, Never Security Permissions (`EXT-007`):** Every manifest lists the contribution categories it populates (`schema`, `commands`, `keymaps`, `input_rules`, `ui_items`, `node_views`, `events`, `decorations`, `handlers`). Supplying an undeclared contribution fails validation with `EXT-007` so extension footprints are explicit and auditable.
3. **Hostile-Data Validation at Every Boundary (`§19.2`):**
   - Manifests parse through bounded iterative JSON (`ExtensionLimits`, duplicate keys/floats/NULs rejected, `ravz.*`/`ravz-*`/`core.*`/`inline.*` reserved via `EXT-002`/`EXT-009`).
   - `@ravz/core` (`assertSafeManifestValue`) inspects `Object.getOwnPropertyNames` and rejects `__proto__`, `constructor`, `prototype`, Symbol keys, non-plain prototypes, floats, NULs, and lone UTF-16 surrogates (`EXT-001`).
   - `T2` handler outputs are validated as `ProposedOp`s against `AssembledSchema` before touching `EditorEngine`.

## Alternatives Considered
- **Nested WASM / Worker Sandbox per Extension:** Rejected for v1 due to synchronous editing latency overhead and out-of-scope marketplace requirements.
- **Unvalidated Mutable Transaction Hooks:** Rejected because direct state mutation bypasses kernel invariants and rollback guarantees.

## Consequences
- Buggy extensions cannot corrupt `Document` invariants, crash the host via panics/exceptions, pollute `Object.prototype`, or hang typing via regex backtracking.
- Host applications vet third-party extension packages under the same supply-chain standards as other in-process dependencies.

## When to Revisit
Post-1.0 only if product scope expands to loading untrusted end-user extensions dynamically from external URLs or a marketplace.
