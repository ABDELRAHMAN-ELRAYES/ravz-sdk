# `@ravz/react`

Layer 1 **headless** React integration and accessible composable primitives for the Ravz SDK (`@ravz/web` + `@ravz/core`).

- **Zero CSS shipped:** Exposes state exclusively through `data-*` attributes, ARIA semantics, and `useSyncExternalStore` selector hooks.
- **Orchestrates, never owns:** React never renders editable text or block structure; `<EditorContent />` mounts an empty host element managed by `@ravz/web`, with optional isolated React portals strictly inside `[data-ravz-island]` containers.
- **Lifecycle, Strict Mode & SSR safe:** Explicit ownership (`editor` vs `createOptions`), reference-counted deferred disposal across Strict Mode remounts, `"use client"` preservation, and zero-mismatch server hydration.
