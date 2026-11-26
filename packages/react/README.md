# `@ravz/react`

Pure-Rust WebAssembly block-based rich-text document editor SDK for React Web.

- **Zero runtime npm dependencies** (`dependencies: {}`).
- **Pure Rust `std` core** compiled to zero-import `wasm/ravz_ffi.wasm`.
- **Unified rich-text DOM surface** with floating formatting toolbar, `/` slash menu, `@` mention menu, pointer drag-and-drop block reordering, multi-block selection, sanitized HTML clipboard, RTL/BiDi support, dark/light themes, and automatic virtualization (`LayoutIndex`) up to 10,000+ blocks.

See [docs/guides/sdk-reference.md](../../docs/guides/sdk-reference.md) for the complete SDK guide and API reference.

## Quick Example

```tsx
import { EditorSurface, useEditor } from '@ravz/react';

export function App({ initialDocument }: { initialDocument?: string }) {
  const editor = useEditor({
    wasmUrl: '/ravz_ffi.wasm',
    initialDocument,
    onDocumentChange(ev) {
      console.log('Save to host DB rev=', ev.revision, ev.exportSerialized());
    },
  });

  if (!editor) return null;
  return <EditorSurface editor={editor} showDocumentTitle />;
}
```
