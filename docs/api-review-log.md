# Ravz SDK — Public API Review Log & Freeze Candidate Ledger

This ledger is the authoritative human-reviewed record required by Phase 5 (`§12.5`, `§13`, `ADR-X04`, `ADR-X05`). Any pull request that adds, alters, deprecates, or removes a `stable` public symbol in `contracts/api/snapshots/` **must** append a reviewed entry here; `tools/api-snapshot/verify-snapshots.mjs` rejects unreviewed `stable` snapshot changes in CI (`MISSING_REVIEW_LOG_ENTRY`).

---

## 1. Stability Promise & Freeze-Candidate Boundary (`[Default-D3]`, `§13.4`)

- **Current SDK Version:** `0.1.0` (`freezeStatus: "freeze-candidate"` in [tiers.json](/contracts/api/tiers.json)).
- **What is Frozen Today (Phase 5 Freeze Candidate):**
  - Every shipped public surface (`ravz-api` Rust, `@ravz/core` TypeScript, `RavzCore` Swift, `dev.ravz.core` Kotlin, and `ravz_protocol_types` Dart) has a committed machine-verified snapshot under `contracts/api/snapshots/<lang>/public-api.snapshot.json`.
  - Every exported symbol is explicitly assigned `stable`, `experimental`, or `internal` in both source annotations and `contracts/api/tiers.json`.
  - Any accidental or unreviewed change to a `stable` symbol fails CI immediately (`API_CHANGE`).
- **When Contractual SemVer 2.0 Lock Begins:**
  - Pre-`1.0` phases (`Phases 6–10`) may still evolve `stable`-candidate symbols **only** through explicit reviewed entries in this log accompanied by updated snapshots and migration notes.
  - Full external contractual SemVer 2.0 lock (`public-beta-semver-locked`) takes effect at **Public Beta (`Phase 11`)**, after which any breaking change to a `stable` symbol requires a major version bump (`2.0.0`) preceded by at least **2 minor releases** of compiler/JSDoc + `contracts/api/deprecations.json` deprecation notice (`§14`).
- **Experimental Tier Rules:**
  - Symbols marked `experimental` (`T2` host handlers, commit event observers, decoration providers, host geometry callbacks, storage port interfaces, and fault-injection hooks) may evolve or be removed in minor releases without a major SemVer bump, and are separated from `stable` APIs in `docs/api/`.
- **Internal Tier Rules:**
  - Symbols marked `internal` (`catch_panic`, `catch_panic_result`, `encode_api_error_json`, `legacy_ffi_seam`, `@ravz/wasm`, `RavzUniffiBridge`) are hidden (`#[doc(hidden)]` / package-internal), omitted from user-facing API docs, and mechanically barred from appearing in any `stable` signature (`INTERNAL_TYPE_IN_STABLE_SIG`).

---

## 2. Surface Inventory Summary (`0.1.0` Freeze Candidate)

| Surface | Package / Module | Stable | Experimental | Internal | Total Exported |
| :--- | :--- | ---: | ---: | ---: | ---: |
| **Rust** | `ravz-api` (`crates/ravz-api/src/lib.rs`) | 51 | 15 | 4 | **70** |
| **TypeScript Core** | `@ravz/core` (`packages/core/src/index.ts`) | 68 | 13 | 0 | **81** |
| **TypeScript Web** | `@ravz/web` (`packages/web/src/index.ts`) | 42 | 2 | 0 | **44** |
| **TypeScript React** | `@ravz/react` (`packages/react/src/index.ts`) | 43 | 36 | 0 | **79** |
| **Swift** | `RavzCore` (`native/ios/Sources/RavzCore/`) | 12 | 0 | 0 | **12** |
| **Kotlin** | `dev.ravz.core` (`native/android/ravz-core/`) | 10 | 0 | 0 | **10** |
| **Dart** | `ravz_protocol_types` (`[Default-D2]`, generated types) | 9 | 0 | 0 | **9** |
| **Total** | **7 Shipped Surfaces** | **235** | **66** | **4** | **305** |

---

## 3. Accidental Exports Removed in Phase 5 Audit (`§13.1`, `§13.2`)

During the Phase 5 public API audit, **30 accidental exports and leaky signature references** were removed before snapshot baseline lock:

1. **Rust `ravz-api` — 10 internal submodules tightened from `pub mod` to `pub(crate) mod`:**
   `ravz_api::batch`, `ravz_api::editor`, `ravz_api::errors`, `ravz_api::events`, `ravz_api::ext_bridge`, `ravz_api::fault`, `ravz_api::handles`, `ravz_api::panic_guard`, `ravz_api::protocol`, and `ravz_api::runtime`.
2. **Rust `ravz-api` — 19 internal implementation types & helper functions removed from root `pub use`:**
   `BatchReplayCache`, `EventStreamManager`, `EditorSlot`, `HandleRegistry`, `RecoveryCache`, `RequestKindTag`, `MonotonicHostClock`, `CancellationRegistry`, `build_id_generator`, `validate_host_caret_answer`, `error_class_to_str`, `lookup_registered_code`, `encode_ext_diag_into`, `encode_query_extensions_canonical`, `encode_ui_items_canonical`, `ext_diag_to_api_error`, `WireExtensionHandlerPort`, `base64_decode`, and `base64_encode`.
3. **TypeScript `@ravz/core` — internal helper & `@ravz/wasm` type leaks removed:**
   - Removed `assertSafeManifestValue` from `@ravz/core` root exports (enforced automatically inside `defineExtension` and `createEditor`).
   - Replaced `@ravz/wasm` (`RavzWasmCarrier`, `WasmHostCallbacks`, `WasmInitOptions`) and `./internal/carrier_registry` (`LeakBackstopHooks`) references in `CreateCoreEditorOptions` / `negotiate` with `@ravz/core`-owned `CoreWasmLoadOptions` (`stable`), `CoreHostCallbacks` (`experimental`), and `CoreLeakDiagnosticsHooks` (`experimental`), resulting in **zero external package imports** in emitted `@ravz/core` `.d.ts` declarations.
4. **Kotlin `dev.ravz.core` — JNA types isolated:**
   Verified `RavzUniffiBridge` (`com.sun.jna.Library`, `Structure`, `Pointer`) is `internal object` and zero JNA types appear in any public Kotlin class or method signature.

---

## 4. Reviewed API Change Entries

### `REV-2026-P5-001` — Initial Phase 5 Freeze-Candidate Baseline & Extension Exposure (`0.1.0`)

- **Date:** 2026-12-06
- **Classification:** `additive` (initial `stable` + `experimental` tier promotion from Phase 4 all-`experimental` surface)
- **ADR References:** `ADR-B01`, `ADR-X01`, `ADR-X04`, `ADR-X05`, `ADR-X06`
- **Checklist Verification (`§13.3`):**
  - Cross-language naming parity verified (`RavzRuntime`, `RavzCoreEditor` / `RavzEditor`, `RavzError` / `RavzException`, `PROTOCOL_VERSION` / `protocolVersion`, `EXTENSION_API_VERSION` / `extensionApiVersion`, `queryExtensions`, `queryUiItems`, `executeExtensionCommand`).
  - Forward-evolvability verified: options/configs use extensible structs/interfaces (`CreateConfig`, `CreateCoreEditorOptions`), wire enums decode unknown error codes to `'unknown'` (`BND-012`), and zero third-party or internal types appear in `stable` signatures.
  - Declarative `T1` extension contracts (`defineExtension`, `ExtensionManifest`, `ConflictPolicy`, `ExtensionStatus`, `ResolvedUiItem`, `queryExtensions`, `queryUiItems`, `resolveKeymap`, `executeExtensionCommand`) promoted to `stable` candidate; `T2` host handler execution (`HandlerPort`, `HostExtensionService`, `ExtensionHandlerPort`, `createExtensionHandlerCallbacks`) retained in `experimental`.

### `REV-2026-W01` — Web DOM Adapter (`@ravz/web`), Headless React Layer (`@ravz/react`) & Additive Core Seams (`0.1.0`)

- **Date:** 2026-12-06
- **Classification:** `additive` (new `typescript_web` and `typescript_react` surfaces; additive `exportSelection()`, `intents.pasteSlice()`, `CoreSnapshot.{decorations,lastEvents}`, and `WEB-*`/`RCT-*`/`LIM-WEB-*` error codes)
- **ADR References:** `ADR-W01` through `ADR-W12`
- **Checklist Verification:**
  - `@ravz/web` (`typescript_web`) promotes proven core contracts (`createSurface`, `DOM_CONTRACT_ATTRIBUTES`, `FUNCTIONAL_STYLE_CONTRACT`, `DEFAULT_ENGLISH_MESSAGES`, `detectWebCapabilities`, `sanitizeLinkUrl`, `sanitizeAssetUrl`, `toFixedPxQ26_6`, `fromFixedPxQ26_6`, `normalizeKeyboardEventToChord`) to `stable` freeze candidate while keeping pluggable codecs/ports/telemetry option types `experimental`. Zero React or `@ravz/wasm` types appear in `.d.ts`.
  - `@ravz/react` (`typescript_react`) promotes `RavzProvider`, `EditorContent`, selector hooks (`useEditor`, `useOptionalEditor`, `useEditorStatus`, `useEditorState`, `useSelection`, `useCommands`, `useCommand`, `useCapabilities`, `useEditorEvent`, `useDiagnostics`, `useUiItems`, `shallowEqual`), `RavzMessagesProvider`, and `Toolbar` primitives (`Toolbar`, `ToolbarGroup`, `ToolbarButton`, `ToolbarToggle`, `ToolbarDropdown`, `ToolbarSeparator`) to `stable` freeze candidate while retaining `ToolbarCustomItem`, `Menu*`, `Dialog*`, `Tooltip*`, `FloatingLayer`, and `SelectionToolbar` in `experimental` (`§14.1.2`). Zero internal wrapper types (`primitives/internal/*`) or `./testing` symbols leak into public `.d.ts`.

### `REV-2026-CORE-002` — Additive Color Mark & Multi-Block Command Builders (`0.1.0`)

- **Date:** 2026-12-14
- **Classification:** `additive` (pre-1.0 freeze-candidate additive methods on `typescript :: commands`: `applyMark`, `applyTextColor`, `applyHighlight`, `moveBlocks`, `transformBlocks`)
- **Checklist Verification:**
  - Exposes existing engine `ApplyMark` (`textColor`, `highlight`), `MoveBlocks`, and `TransformBlocks` commands on `commands` with zero breaking changes to existing method signatures.
