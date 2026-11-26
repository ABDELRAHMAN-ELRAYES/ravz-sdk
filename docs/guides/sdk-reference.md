# Ravz SDK — Public Developer Documentation

> **Pure-Rust Document Engine (`std` only) • WebAssembly (`@ravz/react`) • React Native JSI (`@ravz/react-native`)**

Ravz SDK is a cross-platform, block-based rich-text document editor SDK designed around a single canonical Rust document engine (`core/*`) and zero-external-dependency platform adapters.

---

## Table of Contents

1. [Architecture & Ownership Boundary](#1-architecture--ownership-boundary)
2. [Installation](#2-installation)
3. [Quick Start (React Web — WASM)](#3-quick-start-react-web--wasm)
4. [Quick Start (React Native — New Architecture JSI)](#4-quick-start-react-native--new-architecture-jsi)
5. [Public API Reference](#5-public-api-reference)
6. [Built-in Block & Inline Types](#6-built-in-block--inline-types)
7. [Custom Extensions (Blocks, Inline Nodes, Commands)](#7-custom-extensions-blocks-inline-nodes-commands)
8. [Theming & Dark Mode](#8-theming--dark-mode)
9. [Host-Owned Persistence Integration](#9-host-owned-persistence-integration)
10. [Keyboard Shortcuts & Markdown Triggers](#10-keyboard-shortcuts--markdown-triggers)
11. [Error Codes Reference](#11-error-codes-reference)
12. [Versioning & Compatibility Guarantees](#12-versioning--compatibility-guarantees)
13. [Platform Support Matrix](#13-platform-support-matrix)

---

## 1. Architecture & Ownership Boundary

```text
┌────────────────────────────────────────────────────────────────────────────┐
│                        Host Application (Your App)                         │
│   Database • Autosave Debounce • Backend APIs • Auth • Permissions         │
└────────────────────────────────────┬───────────────────────────────────────┘
                                     │ serialized JSON + onDocumentChange
┌────────────────────────────────────▼───────────────────────────────────────┐
│              Platform UI Layer (@ravz/react | react-native)        │
│   Unified EditorSurface • DOM/TextInput IME • Selection • Floating Toolbar │
│   Slash (/) & Mention (@) Menus • Block Handles & Drag-Drop • Builtins     │
└────────────────────────────────────┬───────────────────────────────────────┘
                                     │ Delta JSON + Commands + Intents
┌────────────────────────────────────▼───────────────────────────────────────┐
│              Native / WASM Binding (ravz_ffi — C-ABI / JSI / WASM)         │
│   ravz_ffi.wasm (zero host imports) • C++17 JSI HostObject • UTF-16 Sync   │
└────────────────────────────────────┬───────────────────────────────────────┘
                                     │
┌────────────────────────────────────▼───────────────────────────────────────┐
│                    Pure Rust Shared Core (zero external crates)            │
│   rich-text • document-model • transactions • history • extensions • engine│
└────────────────────────────────────────────────────────────────────────────┘
```

**Strict Boundary:**
- **Ravz SDK owns:** Canonical document tree, rich-text marks & UTF-8/UTF-16/grapheme coordinates, transactional execution, undo/redo coalescing, schema validation, sanitized HTML/slice clipboard, and unified editing/read-only UI surfaces.
- **Your host application owns:** Databases, storage engines, autosave timers, networking, auth, permissions, and collaboration transport.

---

## 2. Installation

### React Web (`@ravz/react`)

```bash
npm install @ravz/react
```

- Peer dependencies: `react >= 18.2.0`, `react-dom >= 18.2.0`.
- Runtime dependencies: **0**.
- Bundled WASM binary: `wasm/ravz_ffi.wasm` (~1.0 MiB, pure Rust `std`, zero host imports).

Serve `wasm/ravz_ffi.wasm` statically or pass its URL to `initRavzWasm(url)` / `useEditor({ wasmUrl })`.

### React Native (`@ravz/react-native`)

```bash
npm install @ravz/react-native
```

- Peer dependencies: `react >= 18.2.0`, `react-native >= 0.74.0`.
- Runtime dependencies: **0**.
- Requires a native dev client build (Android CMake / iOS CocoaPods via `RavzSdk.podspec`), not stock Expo Go.

---

## 3. Quick Start (React Web — WASM)

```tsx
import { EditorSurface, lightTheme, useEditor } from '@ravz/react';

export function DocumentPage({ initialDocument, onSave }: {
  initialDocument?: string;
  onSave: (serializedJson: string, revision: number) => void;
}) {
  const editor = useEditor({
    wasmUrl: '/ravz_ffi.wasm',
    initialDocument,
    onDocumentChange(event) {
      // Host decides when and how to persist (selection/focus moves do NOT trigger this)
      onSave(event.exportSerialized(), event.revision);
    },
  });

  if (!editor) return <div>Initializing editor engine...</div>;

  return (
    <EditorSurface
      editor={editor}
      theme={lightTheme}
      showDocumentTitle={true}
    />
  );
}
```

For headless / SSR pre-initialization without React hooks:

```ts
import { initRavzWasm, createEditor } from '@ravz/react';

await initRavzWasm('/ravz_ffi.wasm');
const editor = createEditor({ initialDocumentJson });
editor.dispatchIntent({ type: 'InsertText', text: 'Hello Ravz' });
const exported = editor.exportSerialized();
editor.destroy();
```

---

## 4. Quick Start (React Native — New Architecture JSI)

```tsx
import { EditorSurface, lightTheme, useEditor } from '@ravz/react-native';

export function MobileDocumentScreen({ initialDocumentJson }: { initialDocumentJson?: string }) {
  const editor = useEditor({ initialDocumentJson });
  if (!editor) return null;

  return <EditorSurface editor={editor} theme={lightTheme} showDocumentTitle={true} />;
}
```

> **Unified Editing (`readOnly` capability):** To present a read-only view, pass `readOnly={true}` to `<EditorSurface />` or use `<DocumentView />`, both of which execute the exact same Rust engine, block registry, and rendering tree.

---

## 5. Public API Reference

### Top-Level Functions & Hooks

| Symbol | Platform | Description |
| :--- | :--- | :--- |
| `initRavzWasm(source?)` | Web | Asynchronously fetches & instantiates `ravz_ffi.wasm` once per tab. |
| `initRavzWasmSync(bytes)` | Web / Node | Synchronously instantiates `ravz_ffi.wasm` from `ArrayBuffer` / `WebAssembly.Module`. |
| `createEditor(options)` | Web & RN | Creates a sealed `RavzEditor` instance owning a Rust `EditorEngine` handle. |
| `useEditor(options, deps)` | Web & RN | React hook that initializes WASM (Web), constructs `RavzEditor`, and destroys on unmount. |
| `EditorSurface` | Web & RN | Primary interactive block editor component (optional `readOnly`, `showDocumentTitle`, themes, custom menus). |
| `DocumentView` | Web & RN | Convenience read-only wrapper rendering through the unified `EditorSurface` pipeline. |

### `CreateEditorOptions`

- `initialDocument` / `initialDocumentJson`: Canonical v1 JSON string or serialized object.
- `readOnly?: boolean`: Starts editor in read-only mode (`false` by default).
- `extensions?: EditorExtensionsInput`: Custom blocks, inline nodes, and declarative commands sealed before load.
- `keymap?: readonly KeyBinding[]`: Highest-precedence keyboard shortcut overrides.
- `strictSchema?: boolean`: When `true`, rejects unknown `vendor.*` blocks (`SCH-UNKNOWN-BLOCK-TYPE`); default `false` preserves unknown blocks losslessly.
- `onTransaction?: (event: EditorTransactionEvent) => void`: Fires on every committed transaction (including selection/mode updates).
- `onDocumentChange?: (event: DocumentChangeEvent) => void`: Fires **only** when canonical document content, structure, or metadata changes (`docChanged === true`).

### `RavzEditor` Methods

- **State Queries:** `getSnapshot()`, `getDocument()`, `getDocumentMetadata()`, `getRevision()`, `getRootIds()`, `getBlock(id)`, `getSelection()`, `getToolbarState()`, `getConvertibleTargets(blockType)`, `canUndo()`, `canRedo()`.
- **Mutations (Two-Phase Validated):** `dispatchCommand(cmd)`, `dispatchIntent(intent)`, `canExecute(cmd)`, `setSelection(sel)`, `setMode(mode)`, `setReadOnly(bool)`, `undo()`, `redo()`.
- **Serialization & Validation:** `exportSerialized()`, `exportDocument()`, `loadSerialized(json)`, `replaceDocument(doc)`, `validateDocument(doc)`, `extractSlice()`.
- **Subscriptions & Lifecycle:** `subscribe(fn)`, `subscribeDocumentChange(fn)`, `destroy()`, `isDestroyed()`.

---

## 6. Built-in Block & Inline Types

All **14** canonical built-in block types + **1** built-in inline node are validated in Rust (`crates/ravz-doc`) and rendered natively:

| Type ID | Category | Editable Content | Key Properties / Notes |
| :--- | :--- | :--- | :--- |
| `core.paragraph` | Text | `RichText` | Default prose block; supports Markdown prefix triggers. |
| `core.heading` | Heading | `RichText` | `level`: `1 \| 2 \| 3` (defaults `1`). |
| `core.bullet_list_item` | List | `RichText` + children | Nestable via `Tab` / `Shift+Tab`. |
| `core.numbered_list_item` | List | `RichText` + children | Contiguous sibling auto-numbering + optional `start` (`>= 1`). |
| `core.todo_item` | Checklist | `RichText` + children | `checked`: `boolean`. |
| `core.quote` | Quote | `RichText` + children | Logical start-border (`borderInlineStart`) for LTR & RTL. |
| `core.callout` | Container | `RichText` + children | `icon`: emoji/string (cycleable interactively on Web). |
| `core.toggle` | Container | `RichText` + children | `collapsed_default`: `boolean`. |
| `core.divider` | Void | `None` | Horizontal separator. |
| `core.code` | Code | `PlainText` | `language`, `caption`; preserves newlines on `Enter`. |
| `core.image` | Media | `None` | `asset_id`, `uri` (`https:`/`http:` allowlisted), `alt`, `caption`, `width`, `height`, `aspect_ratio`. |
| `core.file` | Attachment | `None` | `asset_id`, `file_name`, `mime`, `byte_size`, `uri`, `caption`. |
| `core.bookmark` | Embed | `None` | `url` (safe URL validated), `title`, `description`, `site_name`. |
| `core.table` | Grid | `None` | `columns` (`1..=32`), `has_header_row`, `rows` (`1..=512` 2D cell matrix). |
| `inline.mention` | Inline Node | Atomic (1 UTF-16 unit) | `id`, `label`, `entity_type`. |

**Rich-Text Marks:** `bold`, `italic`, `underline`, `strikethrough`, `code`, `link` (`https:`/`http:`/`mailto:`/`tel:` allowlisted), `textColor`, and `highlight`.

---

## 7. Custom Extensions (Blocks, Inline Nodes, Commands)

Define extensions once using type-safe builders. Their schemas are validated and sealed inside Rust before any document loads (`EXT-REG-SEALED`):

```tsx
import {
  defineBlockExtension,
  defineInlineExtension,
  defineCommand,
  type CustomBlockRendererProps,
} from '@ravz/react';

function MetricCard({ block, readOnly, actions }: CustomBlockRendererProps) {
  const score = Number(block.properties.score ?? 0);
  return (
    <div>
      <strong>{String(block.properties.label ?? 'Metric')}: {score}%</strong>
      {!readOnly && (
        <button onClick={() => actions.updateProperties({ score: score + 1 })}>
          Increment
        </button>
      )}
    </div>
  );
}

export const extensions = {
  blocks: [
    defineBlockExtension({
      typeId: 'acme.metric_card',
      textCapability: 'PlainText',
      childConstraint: { mode: 'Disallowed' },
      properties: [
        { name: 'score', kind: 'float', required: true, min: 0 },
        { name: 'label', kind: 'string', default: 'Activation Rate' },
      ],
      renderer: MetricCard,
    }),
  ],
  inlines: [
    defineInlineExtension({
      kind: 'acme.tag',
      attributes: [{ name: 'label', kind: 'string', required: true }],
    }),
  ],
  commands: [
    defineCommand({
      id: 'acme.insert_metric',
      action: { type: 'InsertBlockAfter', blockType: 'acme.metric_card', properties: { score: 95 } },
      shortcut: { key: 'm', mod: true, shift: true },
    }),
  ],
};
```

Extension renderers are wrapped in `BlockErrorBoundary`: a throwing third-party component isolates strictly to that block (`RND-CUSTOM-RENDER-FAILED`) without losing document state or breaking siblings.

---

## 8. Theming & Dark Mode

```ts
import { createTheme, lightTheme, darkTheme } from '@ravz/react';

const brandTheme = createTheme(darkTheme, {
  colors: { accent: '#2DD4BF' },
  radii: { md: 10 },
});
```

---

## 9. Host-Owned Persistence Integration

Ravz guarantees that `onDocumentChange` **never** fires on cursor/selection moves, hover state, or menu interactions (`revision` remains unchanged and `docChanged === false`).

```ts
let saveTimer: ReturnType<typeof setTimeout> | null = null;

const editor = createEditor({
  initialDocumentJson: await myApi.loadDoc(docId),
  onDocumentChange(event) {
    if (saveTimer) clearTimeout(saveTimer);
    saveTimer = setTimeout(() => {
      const json = event.exportSerialized();
      void myApi.saveDoc(docId, { revision: event.revision, payload: json });
    }, 400);
  },
});
```

To replace a document cleanly inside an existing editor (e.g., reloading from server):

```ts
const check = editor.validateDocument(incomingJson);
if (check.valid) {
  editor.replaceDocument(incomingJson);
}
```

---

## 10. Keyboard Shortcuts & Markdown Triggers

- **Inline Formatting:** `⌘/Ctrl+B` (Bold), `⌘/Ctrl+I` (Italic), `⌘/Ctrl+U` (Underline), `⌘/Ctrl+Shift+X` (Strikethrough), `⌘/Ctrl+E` (Inline Code).
- **History:** `⌘/Ctrl+Z` (Undo), `⌘/Ctrl+Shift+Z` / `⌘/Ctrl+Y` (Redo).
- **Hierarchy & Structure:** `Tab` / `Shift+Tab` (Indent / Outdent list/nested blocks), `Enter` (Split/continue block), `Shift+Enter` (Hard break `<br>`), `Backspace`/`Delete` (Grapheme-aware & cross-block merge), `Escape` (Select enclosing block).
- **Block Selection Mode:** `Shift+Click` `⋮⋮` handle (contiguous multi-block select), `⌘/Ctrl+Click` handle (toggle), `⌘/Ctrl+D` (Duplicate selected blocks), `Backspace`/`Delete` (Delete selected blocks).
- **Autoformat Prefix Triggers (paragraph start):** `# `, `## `, `### `, `- `, `* `, `+ `, `1. `, `[] `, `[x] `, `> `, `>>> `, `---`, ```` ``` ````, `/` (Slash menu), `@` (Mention menu).

---

## 11. Error Codes Reference

All SDK errors throw `RavzSdkError` with a stable `code`:

- **Core / Text:** `TXT-INVALID-UTF8-BOUNDARY`, `TXT-INVALID-UTF16-OFFSET`, `TXT-GRAPHEME-BOUNDARY`, `TXT-INVALID-MARK`, `TXT-UNSAFE-URL`.
- **Schema / Document:** `DOC-INVALID-PARENT`, `SCH-UNKNOWN-BLOCK-TYPE`, `SCH-INVALID-PROPERTY`, `SCH-DISALLOWED-CHILD`.
- **Serialization:** `SER-MALFORMED-JSON`, `SER-DEPTH-EXCEEDED`, `SER-UNSUPPORTED-VERSION`.
- **Extensions & Public API:** `EXT-ABI-VERSION-MISMATCH`, `EXT-REG-RESERVED-PREFIX`, `EXT-REG-DUPLICATE`, `API-REGISTRY-SEALED`, `API-REENTRANT-DISPATCH`, `API-EDITOR-DESTROYED`, `RND-CUSTOM-RENDER-FAILED`, `THM-INVALID-TOKEN`.
- **FFI / WASM:** `FFI-ABI-MISMATCH`, `FFI-HOST-UNAVAILABLE`, `FFI-WASM-LOAD-FAILED`, `FFI-PAYLOAD-TOO-LARGE`.

---

## 12. Versioning & Compatibility Guarantees

Each published tarball declares `ravzCompatibility` in `package.json`, audited on every release build against `contracts/versions.json`:

- `ffiAbiVersion`: `1`
- `extensionAbiVersion`: `1`
- `publicApiVersion`: `1`
- `documentSchemaVersion`: `1`

---

## 13. Platform Support Matrix

| Target | Package | Execution Engine | Status |
| :--- | :--- | :--- | :--- |
| React Web (Modern Browsers + SSR) | `@ravz/react` | Pure-Rust `wasm32-unknown-unknown` WASM + React DOM `contentEditable` | Production-ready |
| React Native Android (`arm64-v8a`, `armeabi-v7a`, `x86_64`) | `@ravz/react-native` | Native C++17 JSI + `libravz_ffi.so` | Production-ready |
| React Native iOS (XCFramework) | `@ravz/react-native` | Native C++17 JSI + `RavzFfi.xcframework` | Production-ready |
| Kotlin Android / Swift iOS / Flutter | Planned future bindings | Will link C-ABI `ravz_ffi.h` directly | Architecture preserved |
