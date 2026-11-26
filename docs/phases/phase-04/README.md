# Phase 04 — Cross-FFI Extension System, Customization & Public SDK API Stabilization

> **Status:** Implemented (`crates/ravz-editor/src/plugins`, `bindings/ffi`, `packages/react-native/src/{render,ui,theme,adapter,public}`)

## Context

**What this phase is:** Phase 04 is the **Extensibility & Public SDK Surface Stabilization** phase that turns Ravz from a fixed 12-block editor into an open, developer-extensible SDK with a locked public contract (`API-001`, `API-002`).

**What it does:** It lets host applications register custom block schemas, custom inline nodes, custom commands, keymap overrides, custom renderers, and validated themes across the FFI boundary via a declarative manifest—sealing registries after initialization, preserving unknown custom blocks inertly instead of dropping data, and isolating custom renderer crashes inside per-block error boundaries.

## 1. Architecture Overview

Phase 04 elevates `ravz-sdk` from a fixed 12-block editor into a clean, extensible, embeddable SDK while locking down its public TypeScript surface (`API-001`, `API-002`):

1. **Cross-FFI Declarative Extension System (`crates/ravz-editor/src/plugins`, `crates/ravz-doc`, `crates/ravz-editor`, `bindings/ffi`)**:
   - External host applications define custom block schemas, custom inline nodes (`\u{FFFC}`, `1` UTF-16 code unit), declarative property/attribute constraints (`boolean`, `integer`, `float`, `string`, `enum`, `safe_url`), and custom commands in typed TypeScript builders (`defineBlockExtension`, `defineInlineExtension`, `defineCommand`) serialized across `ravz_editor_create_with_extensions`.
   - Registries are validated against strict FFI quotas (`MAX_MANIFEST_BYTES`, `MAX_CUSTOM_BLOCKS`, `MAX_CUSTOM_INLINES`, `MAX_CUSTOM_COMMANDS`, `MAX_PROPS_PER_SPEC`, `MAX_ENUM_VARIANTS`) and **sealed immediately after initialization** (`EXT-REG-SEALED`).
   - Built-in identifiers remain protected under the reserved `core.*` namespace (`EXT-REG-RESERVED-PREFIX`).
2. **Inert Unknown-Block Preservation (`UnknownBlockPolicy::PreserveInert`)**:
   - While low-level `decode_document` keeps `Reject` as its strict default, `RavzEditor` defaults to `PreserveInert` (configurable via `strictSchema: true`), preserving unregistered non-`core.*` custom blocks through load/edit/export round-trips and rendering them safely via `UnknownBlockFallback`.
3. **Platform Customization & Fault Isolation (`packages/react-native/src/{render,ui,theme,adapter,public}`)**:
   - Custom block renderers (`CustomBlockRendererProps` with scoped `actions`), custom inline node renderers (`InlineRendererRegistry`), customizable overlays (`toolbarItems`, `slashCommands`, `blockActions`), 3-layer keymap resolution (`userOverride > customExtension > builtinDefault`), validated theme creation (`createTheme` with `THM-INVALID-TOKEN`), and isolated per-renderer failure handling (`RND-CUSTOM-RENDER-FAILED`).
4. **Locked Public API (`packages/react-native/src/index.ts`)**:
   - Encapsulates `EditorStore`, hooks, `EditorInputAdapter`, `ClipboardController`, `GeometryRegistry`, and `NativeBridgeClient`, exposing only stabilized public APIs (`publicApiVersion = 1`, `extensionAbiVersion = 1`).

```mermaid
flowchart LR
    Consumer["Host App (e.g. Tally)"] --> Builders["defineBlockExtension / defineInlineExtension / defineCommand / createTheme"]
    Builders --> PublicApi["createEditor() + EditorSurface + DocumentView (API-001)"]
    PublicApi -->|"manifestJson (extensionAbiVersion=1)"| FFI["ravz_editor_create_with_extensions()"]
    FFI -->|"parse_extension_manifest + register_manifest"| CoreReg["BlockRegistry + ExtensionRegistry (Sealed)"]
    PublicApi -->|"clone + seal()"| RenderReg["BlockRendererRegistry + InlineRendererRegistry (Sealed)"]
    RenderReg -->|"Per-Node Boundary"| ErrBoundary["BlockErrorBoundary (RND-CUSTOM-RENDER-FAILED)"]
```
