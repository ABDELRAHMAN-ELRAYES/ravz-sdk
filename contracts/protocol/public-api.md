# Platform Contract: React Native Public TypeScript API (`@ravz/react-native`)

**Contract Version:** `publicApiVersion: 1` (`contracts/versions.json`)  
**Entrypoint:** `packages/react-native/src/index.ts`

---

## 1. Public Surface Boundaries

1. **Zero Raw FFI or Internal State Exposure (`API-001`):** Public consumers interact exclusively with `createEditor()`, `RavzEditor`, `<EditorSurface />`, `<DocumentView />`, typed commands/intents, `defineBlockExtension` / `defineInlineExtension` / `defineCommand`, `createTheme` / `EditorTheme`, `BlockRendererRegistry`, and `InlineRendererRegistry` exported from `packages/react-native/src/index.ts`. Raw opaque handle pointers (`RavzEditorHandle*`), C-ABI buffers (`RavzOwnedBuffer`), internal store hooks (`EditorStore`, `useBlock`), `EditorInputAdapter`, `ClipboardController`, `GeometryRegistry`, and `cpp/` / `src/bridge/` internals are strictly encapsulated and absent from public exports.
2. **Package `exports` Isolation:** `packages/react-native/package.json` exposes ONLY `"."` (`./src/index.ts`), with `"dependencies": {}` and `"peerDependencies"` limited strictly to `"react"` and `"react-native"`.
3. **Version Negotiation (`API-VERSION-MISMATCH`):** SDK exposes `PUBLIC_API_VERSION = 1` and `EXTENSION_ABI_VERSION = 1`, verifying native `abiVersion()` and `extensionAbiVersion()` parity at creation when attached to a live host.

---

## 2. Exported API Contract

- `createEditor(options?: CreateEditorOptions): RavzEditor`
  - `options`: `{ seed?, initialDocumentJson?, mode?, strictSchema?, historyMaxEntries?, historyMaxBytes?, coalesceWindowMs?, manualClockMs?, nativeHost?, extensions?: { blockExtensions?, inlineExtensions?, commands? }, blockRenderers?: BlockRendererRegistry, inlineRenderers?: InlineRendererRegistry }`
  - `RavzEditor` methods (public SDK surface only):
    - `dispatchCommand(cmd: CommandInput): ChangeSetSnapshot`
    - `dispatchIntent(intent: InputIntentInput): ChangeSetSnapshot`
    - `canExecute(cmd: CommandInput): boolean`
    - `setSelection(selection: SelectionInput): ChangeSetSnapshot`
    - `setMode(mode: 'editable' | 'readOnly'): ChangeSetSnapshot`
    - `undo(): ChangeSetSnapshot`
    - `redo(): ChangeSetSnapshot`
    - `loadSerialized(docJson: string): void`
    - `exportSerialized(): string`
    - `extractSlice(): DocumentSliceWire`
    - `getSnapshot(): EditorSnapshot`
    - `subscribeChange(listener: (delta: DeltaPayload) => void): () => void`
    - `destroy(): void` (releases underlying C-ABI/JSI handle deterministically)
- Extension Builders: `defineBlockExtension(spec)`, `defineInlineExtension(spec)`, `defineCommand(spec)`, `buildExtensionManifest(...)`
- Registries & Fault Isolation: `BlockRendererRegistry`, `InlineRendererRegistry`, `BlockErrorBoundary`, `UnknownBlockFallback`
- `<EditorSurface editor={editor} theme={...} virtualization="tier1" | "layout-index" renderers={...} inlineRenderers={...} toolbarItems={...} slashCommands={...} keymap={...} renderBlockActions={...} onLinkPress={...} />`
- `<DocumentView documentJson={...} theme={...} renderers={...} inlineRenderers={...} strictSchema={...} onLinkPress={...} />` (read-only projection)
- Themes: `lightTheme`, `darkTheme`, `createTheme(base, overrides)`, `scaleTypographyForDynamicType(theme, fontScale)`
