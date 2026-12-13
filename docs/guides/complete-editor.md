# Complete Editor Guide (`<RavzEditor>`)

**Purpose:** Reference for props, defaults, imperative handle, ownership, dynamic vs. reinitializing props, error containment, and gradual migration to the composable API.

## Architecture

`<RavzEditor>` is a pure composition of `@ravz/react` public Layer 1 APIs, `@ravz/tokens`, `@ravz/icons`, and public Layer 2 components (`ThemeProvider`, `IconProvider`, `DefaultToolbar`, `KitSelectionToolbar`, `LinkPopover`, `ImageDialog`, `TableControls`, `SlashMenu`, `BlockHandle`). It owns zero editing logic and never fabricates features absent from the Rust schema (for example, alignment is omitted on the built-in schema; image insertion is omitted unless `assets` is supplied).

## Uncontrolled-Only State (`ADR-W04`, `ADR-K06`)

Pass `defaultDocument` once on mount. Observe commits via `onChange(ChangeInfo)` (summaries only, never document text), serialize on demand via `ref.current.getDocument()`, and swap documents via `ref.current.replaceDocument(source)`.

## Dynamic vs. Reinitializing Props

| Dynamic (applied live, zero state loss) | Reinitializing / Mount-only |
| --- | --- |
| `theme`, `toolbar`, `layout`, `className`, `classNames`, `style`, `icons`, `messages`, `dir`, `locale`, `placeholder`, `readOnly`, `mode`, `shortcuts`, `assets`, `statusSlot`, `fallback`, callbacks | `extensions`, `storage`, `defaultDocument` (ignored after mount with dev warning; change `key` or call `replaceDocument`) |

## Error Containment

Engine ownership lives outside `ShellErrorBoundary` and per-surface `ChromeSurfaceBoundary` wrappers. A chrome failure never destroys the engine, document, or pending edits.

## Moving Gradually to Composable Usage

Every Layer 2 component (`DefaultToolbar`, `KitToolbar`, `resolveToolbar`, `LinkPopover`, `SlashMenu`, `BlockHandle`) is exported publicly from `@ravz/react-kit`, and `ref.current.getEditor()` returns the Layer 1 `RavzCoreEditor`. See [Composable Editor Guide](composable-editor.md).
