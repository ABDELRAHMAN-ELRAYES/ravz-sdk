# Phase 04 — Normative Specification

**Versions (`contracts/versions.json`):** `publicApiVersion: 1`, `extensionAbiVersion: 1`, `ffiAbiVersion: 1`, `documentSchemaVersion: 1`

## 1. Cross-FFI Declarative Extension Manifest (`contracts/schemas/v1/editor/extensions.schema.json`)

- Top-level keys: `extensionAbiVersion` (must equal `1`), `blocks`, `inlines`, `commands`.
- Bounded ABI Limits (`crates/ravz-editor/src/plugins/src/constraints.rs`):
  - `EXTENSION_ABI_VERSION = 1`
  - `MAX_MANIFEST_BYTES = 524,288` (`512 KiB`)
  - `MAX_CUSTOM_BLOCKS = 128`
  - `MAX_CUSTOM_INLINES = 64`
  - `MAX_CUSTOM_COMMANDS = 128`
  - `MAX_PROPS_PER_SPEC = 32`
  - `MAX_ENUM_VARIANTS = 64`
- Supported Property & Inline Attribute Constraints (`PropertyConstraint`):
  - `boolean` (`default`)
  - `integer` (`min?`, `max?`, `default`)
  - `float` (`FiniteF64`, non-NaN/non-Inf, `min?`, `max?`, `default`)
  - `string` (`maxBytes?`, `default`)
  - `enum` (`allowed[]`, required `default` present in `allowed`)
  - `safe_url` (`required?`, `default?`, validated against `validate_safe_url`)
- Supported Declarative Commands:
  - `InsertBlockAfter { blockType, properties? }` — seeds undeclared block property defaults first, then overlays command `properties`, then invocation `args`.
  - `InsertInlineNode { kind, attrs? }` — inserts a `1`-UTF-16-unit (`U+FFFC`) `InlineSegment::InlineNode` validated by the inline attribute schema.
- Generic Property Patching:
  - `Command::UpdateBlockProperties { blockId, patch }` merges property keys on an existing block atomically through `Operation::UpdateProperties`, validating the post-patch property map against `BlockRegistry` and recording exact inverse state on `HistoryStack`.

## 2. Error Taxonomy Additions (`contracts/errors/codes.json`)

| Code | Domain | Trigger |
| --- | --- | --- |
| `EXT-REG-RESERVED-PREFIX` | `extensions` | Any extension block, inline node, or command ID starting with `core.` |
| `EXT-REG-DUPLICATE` | `extensions` | Duplicate extension block `typeId`, inline `kind`, or command `id` |
| `EXT-REG-SEALED` | `extensions` | Runtime extension or schema mutation attempted after engine initialization |
| `EXT-REG-INVALID-SCHEMA` | `extensions` | Malformed declarative schema field, missing required metadata, or invalid bounds |
| `EXT-ABI-BOUNDED` | `extensions` | Manifest exceeds byte, block, inline, command, property, or enum quota |
| `EXT-ABI-VERSION-MISMATCH` | `extensions` | Manifest `extensionAbiVersion != 1` |
| `RND-CUSTOM-RENDER-FAILED` | `rendering` | Thrown exception captured inside `BlockErrorBoundary` / `renderWithFaultIsolation` |
| `THM-INVALID-TOKEN` | `theme` | Invalid color, font, spacing, radius, or mode token passed to `createTheme()` |
| `API-REGISTRY-SEALED` | `public-api` | `BlockRendererRegistry` / `InlineRendererRegistry` mutation after `seal()` |
| `API-VERSION-MISMATCH` | `public-api` | Host native `abiVersion` or `extensionAbiVersion` mismatch during `createEditor()` |

## 3. Public React Native SDK Contract (`API-001`, `API-002`)

- Entrypoint `packages/react-native/src/index.ts` exports strictly public builders, components, registries, theme helpers, keymap resolver, and TypeScript types.
- `RavzEditor` hides internal store/adapter/clipboard/geometry instances behind a non-exported Symbol accessor (`src/public/internalAccess.ts`) and exposes read-only query helpers (`getSnapshot()`, `getBlock()`, `getRootIds()`, `getSelection()`, `getToolbarState()`) plus mutation/lifecycle methods (`dispatchCommand`, `dispatchIntent`, `canExecute`, `setSelection`, `setMode`, `undo`, `redo`, `loadSerialized`, `exportSerialized`, `extractSlice`, `subscribeChange`, `destroy`).
- `exactOptionalPropertyTypes: true` and full TSDoc annotations are enforced across `packages/react-native/tsconfig.json` and `apps/example-react-native-bare/tsconfig.json`.
