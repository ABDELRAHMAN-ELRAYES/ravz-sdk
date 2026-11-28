# ADR-R06: Declarative `ViewRegistry`, Capability-Independent Native Islands & Unknown Content Policy

- **Status:** Accepted
- **Date:** 2026-11-28
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 03 — `crates/ravz-render/src/views/{registry.rs,island.rs,unknown.rs}`

## Context

`ravz-render` must project all 14 built-in `ravz-doc` block kinds plus custom extension blocks and native platform islands without hardcoding block-kind names inside tree construction or diffing, while preserving forward-compatible unknown blocks, marks, and inline atoms losslessly.

## Decision

1. **Declarative `ViewRegistryBuilder` -> Frozen `ViewRegistry` (`REN-016`):** All 14 built-in kinds register via declarative `ViewSpec` records alongside custom kinds. `build(&schema)` validates schema presence, uniqueness, `ContentMapping` vs `TextCapability` compatibility, `AttrTransform` bounds, and non-empty `IslandFallback`, then freezes with a deterministic SHA-256 `fingerprint`.
2. **Closed `AttrKey` & Total `AttrTransform` Combinators (`REN-012`, `REN-026`):** Document properties map into 27 closed `AttrKey` variants via pure, bounded transforms (`CopyBool`, `CopyInt`, `ClampInt`, `EnumMap`, `BoundedString`, `MediaAssetRef`, `ClassifiedUrl`, `PositiveAspectRatio`).
3. **Capability-Independent Native Islands (`ViewClass::Island`, `REN-027`):**
   - Islands emit `IslandDescriptor` with bounded `untrusted_props_json` tagged `untrusted: true`.
   - `PlatformCapabilities.supported_islands` NEVER mutates `RenderTree` or `Update` patches; fallback resolution happens strictly in the renderer (`ReferenceRenderer::project`).
4. **Unknown Content Preservation (`REN-009`):** Preserved unknown blocks (`UnknownBlockPolicy::PreserveInert`) project as `ViewClass::Placeholder` (`editable = false`, `A11yRole::Unsupported`) keeping children and text offsets intact; unknown inline atoms keep their `U+FFFC` span (`is_known = false`); unknown marks carry `StyleRef::UnknownMark`.

## Alternatives Considered

- **Trait-object callbacks (`Box<dyn ViewBuilder>`) per block kind:** Rejected because imperative closures cannot cross FFI/WASM declaratively, cannot be SHA-256 fingerprinted, and risk untrusted panics.
- **Rewriting unsupported islands to placeholders inside `build_full`:** Rejected because it breaks capability-independent `RenderTree` determinism across heterogeneous clients.

## Consequences

- **Positive:** Zero hardcoded kind branches in `tree/build.rs` or `patch/diff.rs`; automatic `ResetReason::RegistryChanged` when `ViewRegistry.fingerprint()` changes.
- **Negative:** Custom block authors must express attribute projection within the closed `AttrTransform` combinators rather than arbitrary Rust closures.
- **Trade-offs:** Prioritizes total determinism, FFI portability, and crash isolation over arbitrary Turing-complete view projection hooks.

## When to Revisit

In Phase 05 when wiring cross-FFI extension manifests directly into `ViewRegistryBuilder`.

## Related Decisions & Docs

- [ADR-D04: Capability BlockRegistry & Built-Ins](../../phase-01/adr/ADR-D04-capability-block-registry-and-builtins.md)
- [ADR-R12: Hostile-Input Safety & Limits](ADR-R12-hostile-input-safety-and-limits.md)
- [Phase 03 Specification](../specification.md)
