# Phase 06 — Technical Specification (`@ravz/web` & `@ravz/react`)

---

## 1. Core Architectural Invariants (`WEB-*`, `RCT-*`, `LIM-WEB-*`)

| Code | Class | Specification |
| --- | --- | --- |
| `WEB-001` | `internal` | Outside active IME composition, canonical DOM serialized from a live `Surface` matches a fresh `DomRenderer.applyReset(renderTree)` byte-for-byte. |
| `WEB-002` | `internal` | `mapDomPointToEnginePosition` (`O(depth + runs_in_block)`) agrees with `mapDomPointNaiveOracle` across UTF-16 astral surrogates, RTL runs, inline atoms, and nested marks, and never spins `selectionchange` echo loops. |
| `WEB-003` | `security` | Unexpected third-party DOM mutations outside `[data-ravz-island]` and active composition are repaired from the engine `RenderTree` without importing rogue DOM into the document. |
| `WEB-004` | `internal` | While `composingBlockId !== null`, `DomRenderer` and `SelectionSynchronizer` never overwrite the composing block's DOM or selection; external updates touching that block queue FIFO until `compositionend`. |
| `WEB-005` | `semantic` | Events and DOM mutations inside `[data-ravz-island]` stay isolated from surface input translation and `ForeignMutationGuard`. |
| `WEB-006` | `security` | Zero HTML parser/script sinks (`innerHTML`, `DOMParser`, `eval`); link and asset URLs pass closed allowlists (`sanitizeLinkUrl`, `sanitizeAssetUrl`). |
| `WEB-007` | `internal` | `surface.dispose()` and `<RavzProvider>` unmount release 100% of registered listeners, observers, timers, animation frames, portals, announcers, and owned editors (`ResourceLedger.assertZero()`). |
| `WEB-010`–`WEB-015` | `unsupported` / `semantic` / `limit` | Missing browser capabilities (`WEB-010`), unmappable external selection (`WEB-011`), duplicate surface attach on one editor (`WEB-012`), unknown `beforeinput.inputType` (`WEB-013`), foreign-mutation repair storm circuit breaker (`WEB-014`), and clipboard codec failure (`WEB-015`). |
| `RCT-001`–`RCT-006` | `semantic` | Exclusive `RavzProvider` ownership (`RCT-001`), missing provider context (`RCT-002`), unstable `useEditorState` selector (`RCT-003`), post-mount `extensions` prop mutation (`RCT-004`), disposed editor access (`RCT-005`), missing `accessibleName` or caught `IslandErrorBoundary` fault (`RCT-006`). |
| `LIM-WEB-*` | `limit` | Bounded clipboard payload (`4 MiB`), composition external queue (`64`), `MutationObserver` batch (`256`), and surface diagnostics ring buffer (`128`). |

---

## 2. Additive Core & Rust Seams (`M3`, `M5`, `M7`, `M8`)

Zero lines of `crates/ravz-doc`, `crates/ravz-editor`, or `crates/ravz-render` were modified (`verified` mechanically by `test-reference-extensions.mjs`). Four narrow additive boundary improvements were landed in `crates/ravz-api` and `packages/core`:

1. **`selectionSlice` Query (`crates/ravz-api/src/editor.rs`, `packages/core/src/editor.ts`):** `editor.exportSelection()` exports `{ isEmpty, plainText, sliceJson }` synchronously in one boundary crossing, paired with `intents.pasteSlice(sliceJson)` for lossless copy/cut/paste.
2. **Lazy `RecoveryCache` Materialization (`crates/ravz-api/src/fault.rs`, `editor.rs`):** Marks revisions committed in `O(1)` during normal editing and materializes canonical JSON only on fault transition (`PanicInRequest`, `PanicMidRenderUpdate`, `ForceInternalError`), reducing `10,000`-block WASM `InsertText` p50 from `11.02 ms` to **`0.12 ms`**.
3. **Complete JS Mirror Patch Coverage (`packages/core/src/events.ts`):** Added `block.move`, `text.restyle`, `decorations`, `lastEvents`, and `WeakMap`-indexed `O(1)` single-block root splicing.
4. **Keymap & UI Query Wire Fix (`packages/core/src/editor.ts`):** Fixed `resolveKeymap` to serialize `strokes: [{ key, ctrl, meta, alt, shift }]` and `queryUiItems` to pass `{}` matching `crates/ravz-api/src/protocol/codec.rs`.
