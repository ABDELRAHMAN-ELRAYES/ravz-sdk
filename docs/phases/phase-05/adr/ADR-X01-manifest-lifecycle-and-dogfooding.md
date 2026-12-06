# ADR-X01: Extension Manifest Contract, Order-Independent Resolution, Total Lifecycle Machine & Built-In Dogfooding

**Purpose:** Establish a language-neutral, deterministic registration, dependency-resolution, and lifecycle state contract for all Ravz extensions (`§7`, `§8`).

- **Status:** Accepted (`2026-12-06`)
- **Owners:** `crates/ravz-extension::{manifest,resolve,lifecycle,registry}`
- **Related:** `SYS-ADR-001`, `SYS-ADR-005`, `ADR-B01`, `ADR-B02`

## Context
Host applications register extensions from TypeScript, Swift, Kotlin, and Rust. Imperative plugin callbacks registered in arbitrary caller array order lead to platform-divergent command precedence, partial registry corruption when a late plugin fails validation, and untestable schema fingerprints.

## Decision
1. **Strict JSON Manifest (`extension-manifest.schema.json`):** Every extension registers via a Draft 2020-12 JSON manifest (`additionalProperties: false`, integer-only numbers, duplicate keys and NUL bytes rejected, bounded by `ExtensionLimits`) hashed canonically into `content_hash` (SHA-256).
2. **Idempotent Registration (`EXT-003`):** Re-registering an identical `(id, content_hash, handler_identity)` is a deterministic no-op; differing content or handler identity for an existing `id` fails immediately with `EXT-003`.
3. **Order-Independent Topological Resolution:** `resolve_extensions` performs Kahn topological sorting with a deterministic priority heap keyed by `(priority DESC, id_ascii ASC)`. Missing required dependencies fail (`EXT-005`), cycles fail (`EXT-006`), and reversed registration arrays yield byte-identical `resolvedOrder`, `schemaFingerprint`, and `canonicalMarkOrder` (verified against `NaiveResolutionOracle`).
4. **Total 8-State Lifecycle Machine (`lifecycle.rs`):** Every extension moves through `Registered -> Resolved -> Activating -> Active -> Deactivating -> Inactive -> Disposed` plus `Faulted`. Activation stages all contribution registries and swaps them atomically only if validation succeeds. Deactivating an extension required by an active non-optional dependent fails with `EXT-015`.
5. **First-Party Dogfooding (`ravz.builtins`):** `DOGFOOD_BUILTINS_MANIFEST_JSON` exercises built-in capabilities on the exact same `ExtensionHost` pipeline (`ravz.*`, `ravz-*`, `core.*`, `inline.*` reserved via `EXT-002`/`EXT-009`).

## Alternatives Considered
- **Caller-Array Registration Order (TipTap / ProseMirror plugin array style):** Rejected because accidental array reordering silently alters shortcut winners and mark serialization order across platforms.
- **Turing-Complete Manifest Setup Functions:** Rejected because imperative `setup(editor)` functions cannot be serialized across WASM/UniFFI or validated before mutation.

## Consequences
- Identical extension sets produce identical behavior on Rust, WebAssembly, iOS, and Android regardless of registration order.
- Failed activations leave zero partial contributions in live registries.

## When to Revisit
Only if cold-start profiling above `64` extensions on low-end mobile devices justifies an optional pre-validated binary manifest cache alongside canonical JSON.
