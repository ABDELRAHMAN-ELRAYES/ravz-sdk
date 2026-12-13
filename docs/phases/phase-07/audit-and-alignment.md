# Phase 7.0 — Audit, Layer 1 Gap Analysis, and Alignment Assessment

**Purpose:** Record the verified repository state from Phases 0–6, engine capability and schema facts, required additive Layer 1 (`@ravz/react` / `@ravz/web` / `@ravz/core` / `ravz-api`) public-API seams (`§22.4`), environment inventory, and working assumptions prior to building `@ravz/tokens`, `@ravz/icons`, and `@ravz/react-kit`.

---

## 1. Verified Repository Inventory (`§2.3`)

| Artifact / Layer | Verified Location | Status & Findings |
| --- | --- | --- |
| `@ravz/react` (Layer 1 headless) | `packages/react/src/index.ts` | Present (`79` snapshotted public symbols). Includes `RavzProvider`, `EditorContent`, selector hooks (`useEditor`, `useOptionalEditor`, `useEditorStatus`, `useEditorState`, `useSelection`, `useCommands`, `useCommand`, `useCapabilities`, `useEditorEvent`, `useDiagnostics`, `useUiItems`, `shallowEqual`), `RavzMessagesProvider`, headless `Toolbar` (roving focus + RTL arrow mirroring + `aria-disabled` focusability + `Alt+F10`), `Menu`, `Dialog`, `Tooltip`, `FloatingLayer`, `SelectionToolbar`, and SSR helpers (`"use client"` preserved). |
| `@ravz/web` (DOM adapter) | `packages/web/src/index.ts` | Present (`44` snapshotted public symbols). Exposes `DOM_CONTRACT_ATTRIBUTES`, `FUNCTIONAL_STYLE_CONTRACT`, `createSurface`, `WebGeometryPort`, `AssetResolver`, `sanitizeLinkUrl`, `sanitizeAssetUrl`, clipboard codecs, keyboard chord normalization, and island host bridge. |
| `@ravz/core` (typed facade & store) | `packages/core/src/index.ts` | Present (`81` snapshotted public symbols). Exposes `createEditor`, `RavzCoreEditor`, `commands`, `intents`, `RavzError`, `defineExtension`, external store, and generated wire protocol types. |
| Rust schema (`ravz-doc`) | `crates/ravz-doc/src/schema/{builtins,validators}.rs` | Defines **14** built-in block kinds: `core.paragraph`, `core.heading` (`level: 1..=3`), `core.bullet_list_item`, `core.numbered_list_item` (`start?`), `core.todo_item` (`checked`), `core.quote`, `core.callout` (`tone`, `icon?`), `core.toggle` (`collapsed_default`), `core.divider`, `core.image` (`asset_id`, `uri`, `alt`, `caption?`, `width?`, `height?`, `aspect_ratio?`), `core.file`, `core.code` (`language`, `caption?`), `core.bookmark` (`url`, ...), and `core.table` (`columns: 1..=32`, `has_header_row: bool`, `rows: string[][]` up to `512` rows). **Built-in blocks do not define an `alignment` property** — therefore alignment controls must resolve as **unsupported (absent)** under the built-in schema and appear only when a schema/extension defines `alignment` (`§9.4 Rule 1`, `§10.2`). |
| Rust commands & capabilities (`ravz-editor`, `ravz-api`) | `crates/ravz-editor/src/commands/{mod,capabilities}.rs`, `crates/ravz-api/src/editor.rs` | `ravz_editor::Capabilities` computes `active_marks`, `partial_marks`, `active_block_type`, `heading_level`, `todo_checked`, `can_undo`, `can_redo`, `can_indent`, `can_outdent`, `can_split`, `can_merge_backward`, `is_composing`, and `is_read_only`. `Command::ExecuteSlashCommand` exists in `ravz-editor` (single-transaction `/query` removal + transform/custom execution with `TransactionOrigin::SlashCommand`) and needs wire decoding added in `ravz-api`. `encode_capabilities_json` needs additive fields for `partialMarks`, `activeBlockType`, `headingLevel`, `activeLink`, `tableContext`, `schemaFeatures`, and per-command `refusalReasons`. |
| Token contract & generator | `contracts/tokens/tokens.json`, `tools/tokens-gen/generate.mjs` | Present (Phase 0 seed tokens + schema + `tokens_generated.rs` for `ravz-render`). Currently emits `:root` in `tools/tokens-gen/generated/tokens.css`; Phase 7 extends `tokens.json` to three layers (`primitives`, `semantics`, `components` + `pairings`) and scopes `@ravz/tokens` / `@ravz/react-kit/styles.css` strictly to `[data-ravz-root]` and `[data-ravz-portal]` (never `:root`), while preserving `crates/ravz-render` compatibility. |
| Foundational & Web ADRs | `docs/adr/S01..S10`, `docs/adr/W01..W12` | All present and `Accepted`. Notably: `ADR-S03` (CSS custom properties + cascade layers, no Tailwind/CSS-in-JS), `ADR-S04` (internal SVG icon set, Lucide ISC candidate), `ADR-S06` (strict 6-term version vocabulary), `ADR-S07` (Desktop Chromium 115+, Firefox 115+, Safari 16.4+; React >= 18.2), `ADR-W04` (**rejects** controlled `value` mode due to `>225 ms` per-keystroke cost at `10k` blocks and IME preedit destruction), `ADR-W05` (wrapped accessible primitives), `ADR-W06` (`"use client"` + SSR shell). |
| Architecture enforcement | `tools/arch-check/verify-phase0-rules.mjs`, `verify-zero-deps.sh` | Active. Enforces zero external Rust crates and zero external npm `dependencies`/`devDependencies` across `packages/*`. Will be extended with `checkReactKitBoundaries` + a failing negative fixture proving `@ravz/react-kit` imports **only** `@ravz/react`, `@ravz/tokens`, `@ravz/icons`, `react`, and `react-dom`. |

---

## 2. Layer 1 Public-API Gap Analysis (`§3.2 Rule 1`, `§22.4`)

Because `@ravz/react-kit` is strictly forbidden from importing `@ravz/core` or `@ravz/web` directly (`§3.2 Rule 1`), every engine, command, geometry, drag, and preload capability required by Layers 2 and 3 must be exposed cleanly on `@ravz/react`'s public entrypoint first, with unit tests and updated API snapshots:

| Gap ID | Needed By | Layer 1 / Facade Addition |
| --- | --- | --- |
| `L1-G01` | Toolbar resolver, toggles (`mixed`), block-type menu, disabled reasons, link popover, table controls | Additive fields in `ravz-api` `encode_capabilities_json` & `@ravz/core` / `@ravz/react` (`useCapabilityDetails`, `useSchemaFeatures`): `partialMarks`, `activeBlockId`, `activeBlockType`, `headingLevel`, `todoChecked`, `activeLink` (`{ href, title } \| null`), `tableContext` (`{ blockId, columns, rows, hasHeaderRow } \| null`), `schemaFeatures` (`blockKinds`, `headingLevels`, `hasAlignment`, `marks`), and typed `refusalReasons` (`Record<string, ErrorCode>`). |
| `L1-G02` | Slash menu single-transaction execution (`§10.8`) | Wire decode for existing `Command::ExecuteSlashCommand` in `crates/ravz-api/src/protocol/codec.rs`, `BuiltinCommandPayload` in `@ravz/core`, and `commands.executeSlashCommand(...)` re-exported from `@ravz/react`. |
| `L1-G03` | `@ravz/react-kit` import-boundary purity (`§3.2 Rule 1`) | Re-export public command builders (`commands` including `changeBlockType`, `insertBlockBefore`, `insertBlockAfterTarget`, `deleteBlocks`, `duplicateBlocks`, `moveBlock`, `moveBlockUp`, `moveBlockDown`, `updateBlockProperties`, `executeSlashCommand`), error helpers (`RavzError`, `isRavzError`), version constants (`PROTOCOL_VERSION`, `SDK_VERSION`, `CONTRACT_BUILD_HASH`), `DOM_CONTRACT_ATTRIBUTES`, `preloadRavz()`, and public wire/config types from `@ravz/react`. |
| `L1-G04` | Floating `SelectionToolbar`, `SlashMenu`, and single-instance `BlockHandle` (`§10.4`, `§10.8`, `§10.9`) | Public geometry hooks on `@ravz/react` (`useSelectionGeometry`, `useSurfaceGeometry`) reading `surface.geometry` (`selectionRects`, `caretRect`, block bounding rect by `blockId`, hit-tested `blockId` at pointer coordinates) + pointer-drag state flag so `SelectionToolbar` stays hidden during active drag selection and when scrolled out of view. |
| `L1-G05` | `BlockHandle` drag-to-reorder delegation (`§10.9`) | `RAVZ_BLOCK_DRAG_MIME` block-move handling in `@ravz/web` `dnd.ts` + `useBlockDragHandle()` helper in `@ravz/react` delegating drop resolution to `MoveBlock` in the engine. |
| `L1-G06` | Effective shortcut hints & `shortcuts` overrides (`§10.1 Rule 6`, `§10.13`) | `shortcuts` keymap-override option on `RavzProvider` / `EditorContent` + `useEffectiveShortcuts()` hook on `@ravz/react` returning effective bindings per command without duplicating bindings in the kit. |
| `L1-G07` | Duplicate peer-dependency detection (`§3.2 Rule 3`, `§17.2`) | Global singleton registration (`Symbol.for('ravz.react.moduleRegistry')`) in `@ravz/react` checked in development mode with a clear diagnostic when multiple copies of `@ravz/react` load. |

---

## 3. Environment Inventory (`§18.3`, `§21`)

- **Host OS & Toolchains:** Linux `x86_64` (Manjaro), Node `v26.13.1`, TypeScript `4.9.5`, Rust `rustc` + `wasm32-unknown-unknown`. Zero external npm dependencies allowed inside `packages/*` (`verify-zero-deps.sh`).
- **Real Browsers Automated:** Playwright in `.cache/web-test-deps` runs headless **Chromium `159.0.8154.6`** and **Firefox `159.0`** (plus mobile Android Chromium and iOS viewport/coarse-pointer touch emulation). Playwright WPE WebKit `27.2` is blocked by missing Ubuntu `libicudata.so.74` on Manjaro Linux and will be recorded honestly as blocked by host OS in the browser matrix.
- **React Versions Tested:** **React `19.2.0`** (`.cache/web-test-deps`) and **React `18.3.1`** (`.cache/react18-test-deps`).
- **Accessibility & Assistive Technology:** `axe-core` automated WCAG 2.2 AA rules engine available in real browsers; NVDA, JAWS, VoiceOver, TalkBack, and physical iOS/Android devices are not attached in this headless Linux environment (manual protocols will be authored and every unexecuted cell marked `"Not tested in this environment"`).

---

## 4. Confirmed Product Decisions (`2026-12-07`)

1. **Default Visual Direction & Accent:** Neutral slate Notion-like editorial aesthetic with **WCAG 2.2 AA royal purple** accent (`#6D28D9` light, `#A78BFA` dark, `#5B21B6` / `#DDD6FE` high-contrast — verified by `tools/contrast-check`).
2. **Browser & React Support Range:** Desktop Chromium `115+`, Firefox `115+`, Safari `16.4+` (`@layer` and CSS container queries supported natively across all supported browsers; layered CSS only, plus measured `data-size` fallback) and React `^18.2.0 || ^19.0.0`.
3. **First-Release Official Locale:** English (`en`) as the sole official v1 locale, accompanied by a generated accented/expanded pseudo-locale (`en-XA`) and an Arabic (`ar`) RTL test fixture.
4. **Controlled Mode:** Uncontrolled-only in v1 (`defaultDocument` + `onChange` summary + imperative `getDocument` / `replaceDocument`), matching `ADR-W04`.
5. **Host `AssetAdapter` Shape for Images:** `{ pick(options?): Promise<PickedImageAsset | null>; resolve?: AssetResolver }`; image insertion UI is omitted completely when `assets` is not supplied.
6. **Next.js Router Target:** App Router primary (`"use client"` boundary + strict CSP sample in `apps/example-nextjs`), with Pages Router SSR compatibility preserved via standard ESM + side-effect CSS import.
7. **Icon Source Set:** Lucide (`ISC` license, `24x24` grid, `2px` `currentColor` stroke) per `ADR-S04`, ~40 validated SVGs with provenance in `contracts/icons/manifest.json` and attribution in `NOTICE`.
