# Web Adapter (`@ravz/web`) & Headless React Layer (`@ravz/react`) Architecture

> **Status:** **Implemented** (`ADR-W01` through `ADR-W12`). Implements the platform-neutral [Adapter Contract](adapter-contract.md) and [Headless Component Contract](headless-components.md) over `@ravz/core` (`wasm32-unknown-unknown`). Ships **zero CSS**.

---

## 1. Layering & Dependency Direction

```mermaid
flowchart TD
    Apps["Consumer Apps (apps/example-react-composable, apps/playground-web)"]
    ReactPkg["@ravz/react (Layer 1 Headless: RavzProvider, EditorContent, Hooks, Toolbar/Menu/Dialog/Tooltip/Floating)"]
    WebPkg["@ravz/web (Framework-Free DOM Adapter: Surface, DomRenderer, Input, Selection, Geometry, A11y, Islands, Guard)"]
    CorePkg["@ravz/core (Typed Protocol Client, Commands/Intents, External Store)"]
    WasmPkg["@ravz/wasm (Pure-std ravz_wasm.wasm Carrier)"]

    Apps --> ReactPkg
    Apps --> WebPkg
    ReactPkg --> WebPkg
    ReactPkg --> CorePkg
    WebPkg --> CorePkg
    CorePkg --> WasmPkg
```

- `@ravz/web` has **zero** dependency on React (`verified` mechanically in `build-web-packages.sh` and `bench_browser_dom_and_gate.mjs`).
- `@ravz/react` orchestrates lifecycle, external-store subscriptions, island React portals, and headless UI controls — **React never renders editable document text or block DOM structure** (`<EditorContent />` renders one empty `<div data-ravz-host="true">`).

---

## 2. `@ravz/web` Subsystem Breakdown

| Module | Path | Responsibility | Key Invariants |
| --- | --- | --- | --- |
| **Editing Surface** | `packages/web/src/surface/surface.ts` | Single `contenteditable` root (`ADR-W01`), mode switching, diagnostics ring buffer, deterministic disposal | `WEB-007`, `WEB-012`, `RCT-006` |
| **DOM Renderer & Index** | `packages/web/src/renderer/{dom-renderer,index-map}.ts` | Atomic `PatchOp`/`DecorationPatchOp` application, fast single-run `Text.data` edits, `O(1)`/`O(depth)` `DomBlockIndex` | `REN-004`, `REN-005`, `REN-014`, `WEB-001` |
| **DOM Styling Contract** | `packages/web/src/contract/attributes.ts` | Frozen `DOM_CONTRACT_ATTRIBUTES` (`data-ravz-*`) + CSSOM `FUNCTIONAL_STYLE_CONTRACT` (`style-src 'none'` safe) | `ADR-W11` |
| **Input Pipeline** | `packages/web/src/input/{beforeinput,composition,keyboard,clipboard,dnd,files}.ts` | Synchronous `beforeinput` `P1` cancellation, `P2` IME composition deferral, shortcut chords, `ClipboardCodecRegistry`, `FileIntake` | `WEB-004`, `WEB-013`, `WEB-015`, `LIM-WEB-CLIPBOARD-BYTES` |
| **Selection Sync** | `packages/web/src/selection/{mapping,sync}.ts` | `1:1` UTF-16 position mapping, naive full-DOM oracle, write-token `selectionchange` guard, `iframe` & open `ShadowRoot` (`getComposedRanges`) | `WEB-002`, `WEB-010`, `WEB-011` |
| **Geometry Port** | `packages/web/src/geometry/port.ts` | `Q26.6` `FixedPx` conversions, `caretRect`, `selectionRects`, `hitTest`, `visualViewport` scroll clamping | `ADR-R04` |
| **Accessibility & i18n** | `packages/web/src/a11y/{semantics,messages}.ts` | 23-role WAI-ARIA 1.2 projection (`contracts/a11y/semantics.json`), polite live-region announcer, `MessageCatalog` | `ADR-W09` |
| **Island Host** | `packages/web/src/islands/host.ts` | Non-editable `[data-ravz-island]` mount/update/unmount lifecycle, event & mutation boundary isolation | `WEB-005` |
| **Security & Guard** | `packages/web/src/security/url-policy.ts`, `guard/mutation-guard.ts` | Closed link/asset URL scheme allowlists, null-prototype cloning, `ForeignMutationGuard` repair & storm circuit breaker | `WEB-003`, `WEB-006`, `WEB-014`, `ADR-W10` |
| **Telemetry** | `packages/web/src/telemetry/marks.ts` | Opt-in zero-overhead-when-disabled `ravz:*` performance spans and custom sink | `ADR-W07` |

---

## 3. `@ravz/react` Subsystem Breakdown

| Module | Path | Responsibility | Key Invariants |
| --- | --- | --- | --- |
| **Provider & Ownership** | `packages/react/src/provider/provider.ts` | Exclusive `editor` vs `createOptions` ownership, Strict-Mode-safe ref-counted microtask disposal, per-revision batched capability/UI-item cache | `RCT-001`, `RCT-004`, `WEB-007` |
| **Surface Host & Portals** | `packages/react/src/content/editor-content.ts` | Empty `<div data-ravz-host="true">` hydration-identical mount, `ReactDOM.createPortal` islands + `IslandErrorBoundary` | `RCT-002`, `RCT-006`, `WEB-005` |
| **Selector Hooks** | `packages/react/src/hooks/hooks.ts` | `useEditor`, `useOptionalEditor`, `useEditorStatus`, `useEditorState` (`RCT-003` stability check), `useSelection`, `useCommands`, `useCommand`, `useCapabilities`, `useEditorEvent`, `useDiagnostics`, `useUiItems`, `shallowEqual` | `RCT-002`, `RCT-003`, `RCT-005` |
| **SSR & RSC Boundary** | `packages/react/src/ssr.ts`, `index.ts` | `"use client"` directive preservation, `SERVER_IDLE_CORE_SNAPSHOT`, `useIsomorphicLayoutEffect` | `ADR-W06` |
| **Headless Primitives** | `packages/react/src/primitives/{toolbar,menu,dialog,tooltip,floating}/` | WAI-ARIA APG 1.2 roving-tabindex `Toolbar` (LTR/RTL + dynamic healing), `Menu` (typeahead), `Dialog` (focus trap + `inert`), `Tooltip`, `FloatingLayer`, `SelectionToolbar` (IME-suppressed) | `ADR-W05`, `ADR-W11` |
