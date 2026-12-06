# Ravz SDK — Extension System Architecture

## 1. Position in the Layer Stack

```text
Platform Adapters & UI (Phases 6–9)
  └── Bindings & Public Facade (`ravz-api`, `@ravz/core`, `RavzCore`, `dev.ravz.core`)
        └── Extension Host (`crates/ravz-extension`)
              ├── Rendering Engine (`crates/ravz-render`)
              ├── Editor Engine (`crates/ravz-editor`)
              └── Document Engine (`crates/ravz-doc`)
```

`crates/ravz-extension` is pure `std`, `#![forbid(unsafe_code)]`, and deterministic. Extensions never touch internal kernel state directly; every mutation commits atomically through `EditorEngine::dispatch_command`.

## 2. Trust Model & Scope (`ADR-X03`)

- **Not a Security Sandbox:** `ExtensionHost` provides **fault containment** (validating manifests, rejecting malformed proposals, catching host panics/exceptions, enforcing re-entrancy refusal, and quarantining misbehaving extensions), **not** isolation of untrusted code.
- **Capabilities Are Contribution Declarations, Not Security Permissions:** A manifest's `capabilities` list (`schema`, `commands`, `keymaps`, `input_rules`, `ui_items`, `node_views`, `events`, `decorations`, `handlers`) declares which contribution registries the extension intends to populate so the host can enforce undeclared-contribution errors (`EXT-007`) and experimental opt-in (`usesExperimental: true`).

## 3. Lifecycle, Resolution & Conflict Policies (`ADR-X01`)

1. **Registration & Idempotency:** Manifests are parsed under strict `ExtensionLimits` (`LIM-EXT-*`) with canonical SHA-256 `content_hash`. Identical `(id, content_hash, handler_identity)` re-registration is a no-op; mismatched re-registration fails with `EXT-003`.
2. **Order-Independent Resolution:** Topological sort with deterministic tie-breaking `(priority DESC, id_ascii ASC)`. Missing required dependencies fail (`EXT-005`), cycles fail (`EXT-006`).
3. **8-State Lifecycle:** `Registered -> Resolved -> Activating -> Active -> Deactivating -> Inactive -> Disposed` (plus `Faulted` on quarantine, recoverable via explicit `reenable_extension`).
4. **Conflict Policies:**
   - `strict`: any command/schema/keymap collision (`EXT-009`, `EXT-010`) aborts and rolls back staged activation.
   - `lenient`: higher-priority / ASCII-first winner keeps the slot; losing contribution is skipped with a structured diagnostic warning.

## 4. Fault Isolation & Quarantine (`ADR-X06`)

- `T1` declarative templates run inside Rust with zero host callbacks.
- `T2` host handlers execute with **zero editor locks held** (`BND-007`). Attempting to re-enter the same editor handle returns `REENTRANT_CALL` -> `EXT-016` without deadlocking.
- Host exceptions/panics are caught at the FFI/WASM shim (`BND-011`) and never fault the editor.
- A rolling circuit breaker quarantines an extension (`EXT-020`, `state: "faulted"`) after repeated consecutive faults while sibling extensions and core editing remain unaffected.

## 5. Schema Fixation & Persistence Interplay (`ADR-X07`)

Schema-contributing extensions are fixed at editor creation (`EXT-017` on post-create schema registration). Documents stamp `metadata.attributes["ext.usedExtensions"]` and `metadata.attributes["ext.kindVersions"]`; hosts loading documents without those extensions under `preserveUnknownBlocks: true` preserve custom blocks/inlines opaquely, project `ViewClass::Placeholder`, and emit `EXT-019` warnings (`EXT-018` on `kindVersion` mismatch).
