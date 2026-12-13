# Ravz SDK Contracts

Single source of truth for language-neutral schemas, error/invariant codes, design tokens, and cross-platform conformance vectors.

## Authority Rule
- **Rust core (`crates/ravz-doc`, `crates/ravz-editor`, `crates/ravz-render`, `bindings/ffi`) is authoritative** for all runtime engine structures, invariants, and wire payloads.
- **Phase 0 meta-schemas (`contracts/schemas/v1/*.schema.json`) and Phase 3 render schemas (`contracts/schemas/v1/render/*.schema.json`)** specify contract file formats and are validated in CI (`tools/contracts-check/verify-contracts.mjs`).
- **Generated files (`@generated` header with SHA-256 input hash)** are never edited by hand. CI regenerates all targets and fails on any diff.

## Version Vocabulary (ADR S06 + Phase 3 Amendment)
Never write an unqualified "version". Use these exact terms:

| Term | Meaning | Owner |
| --- | --- | --- |
| **Contract version** | Version of a contract set (schemas, vectors, tokens, error codes, style roles, a11y semantics) | `contracts/` |
| **Document schema version** | Version of persisted canonical document format | `crates/ravz-doc` |
| **Protocol version** | Version of FFI/WASM host-core wire protocol (`ffiAbiVersion`) | `bindings/ffi` |
| **SDK version** | Semver of released SDK packages (`@ravz-sdk/*`) | Release process |
| **Local revision** | Monotonic change counter within one editor instance | `crates/ravz-editor` |
| **Render epoch** | Strictly monotonic `u64` synchronization counter per `RenderSession` (`1` on initial reset, `+1` per emitted `Update` or `ResetUpdate`) | `crates/ravz-render` |
| **Storage version** | Host storage concurrency token (out of SDK scope) | Host application |

## Platform-Renderer Contract (`area: "render"`)
Every platform renderer (Web DOM, React Native, native iOS, native Android, Flutter) consuming `ravz-render` must satisfy:
1. **Strict Epoch Continuity (`REN-014`):** Apply an `Update` only when `renderer.epoch == update.from_epoch`; reject any mismatch with `RESYNC_REQUIRED` and recover via `ResetUpdate`.
2. **Atomic Patch Application (`REN-004`):** Validate and apply `contentOps` and `decorationOps` atomically; on `PATCH_INVALID`, retain prior rendered state intact and request reset.
3. **Canonical Projection Parity (`REN-005`):** Implement a test-mode `extractProjection()` emitting `contracts/schemas/v1/render/projection.schema.json` matching `ReferenceRenderer` across all applicable `contracts/vectors/render/` vectors (subject only to the 5 permitted platform differences in [`ADR-R01`](../docs/phases/phase-03/adr/ADR-R01-confirm-design-b-view-model-rendering.md)).
4. **Float-Free Integer Coordinates (`ADR R04`, `ADR R11`):** Report geometry and block metrics in `Q26.6` `FixedPx(i32)` (`1/64` logical px) tagged with the active `RenderEpoch` and declared `OffsetUnit`.
5. **Security & Fallbacks (`REN-009`, `REN-015`):** Render `Unknown`/`Unsafe` links as inert, render `Placeholder` and unsupported `Island` blocks via their declared fallback without executing untrusted island payloads, and expose complete `Semantics` to native assistive technology (`REN-006`).

## Platform Adapter & Headless UI Areas (`WEB-*`, `RCT-*`, `LIM-WEB-*`)
- **`WEB-*` (`web-adapter`):** Invariant and diagnostic codes for `@ravz/web` covering projection consistency (`WEB-001`), selection sync (`WEB-002`), foreign-mutation repair (`WEB-003`, `WEB-014`), composition lock (`WEB-004`), island isolation (`WEB-005`), sink & host-global hygiene (`WEB-006`, `WEB-009`), resource disposal (`WEB-007`), synchronous default-action decisions (`WEB-008`), capability/mapping/attach/input/payload handling (`WEB-010..015`), and adapter limits (`LIM-WEB-*`).
- **`RCT-*` (`react-headless`):** Provider ownership (`RCT-001`), missing context (`RCT-002`), selector stability (`RCT-003`), fixed-at-create extension prop diagnostics (`RCT-004`), disposed-editor access (`RCT-005`), and required accessible naming (`RCT-006`).

## Platform-Adapter & Headless Diagnostic Areas (`WEB-*`, `RCT-*`, `LIM-WEB-*`)
- **`web-adapter` (`WEB-001`..`WEB-015`, `LIM-WEB-*`):** Invariant and diagnostic codes for DOM projection parity, selection synchronization, foreign-mutation repair, composition lock, island isolation, forbidden sinks, resource ledger hygiene, synchronous default-action rules, `ownerDocument` scoping, and hostile clipboard/drop limits.
- **`react-headless` (`RCT-001`..`RCT-006`):** Provider ownership, context scoping, selector stability, fixed post-create extension set, disposed-handle guards, and accessible-name requirements.

## Compatibility Rules
- **Additive (non-breaking):** adding new optional fields, new error codes, new tokens, or new conformance vectors.
- **Breaking:** renaming/removing error codes, changing existing error semantics, removing required schema fields, or changing canonical wire encoding. Requires major contract version bump + ADR.

## Conformance Runner Protocol
1. Discover vector JSON files under `contracts/vectors/`.
2. Validate every vector against `contracts/schemas/v1/vector.schema.json` and check every `covers`/`expected_error` code exists in `contracts/errors/codes.json`.
3. Filter by declared target `requires` capabilities; any skipped vector must emit an explicit `reason`. Unexpected skips fail the suite.
4. Execute `(area, input)` against the real target (never a mock) and compare `actual` canonically (key-order-independent objects, ordered arrays, exact Unicode scalar strings; large integers > `2^53 - 1` encoded as strings).
5. Emit JSON report (`runner`, `target`, `environment`, `summary`, `results[]`) and exit non-zero on any failure.
