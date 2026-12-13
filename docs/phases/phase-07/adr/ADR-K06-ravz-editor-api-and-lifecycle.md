# K06 — `<RavzEditor>` Public API, Ownership, Lifecycle, Error Boundaries, and Packaging

**Purpose:** Finalize `<RavzEditor>` props, imperative handle, ownership model, dynamic vs. reinitializing props, outer-owner error boundary architecture, SSR shell, supported React range, ESM format, and `"use client"` boundary directive.

- **Status:** Accepted
- **Date Verified:** `2026-12-13`
- **Inputs:** `ADR-W03` (external store & provider ownership), `ADR-W04` (rejection of controlled value mode), `ADR-W06` (SSR & RSC `"use client"`), `packages/react-kit/src/{RavzEditor,handle,index}.ts`, `packages/react-kit/src/shell/boundaries.ts`

---

## 1. Decision

1. **Uncontrolled-Only in v1 (Confirming `ADR-W04`):**
   - `<RavzEditor>` accepts `defaultDocument` (initial only; subsequent changes warn in dev) and emits `onChange(ChangeInfo)` summaries without document text.
   - Whole-document read and replacement use `ref.current.getDocument()` and `ref.current.replaceDocument(source)`. No controlled `value` / `onValueChange` props exist in v1.
2. **Explicit Ownership:**
   - Self-owned mode (default): `<RavzEditor>` delegates creation and Strict-Mode-safe deferred disposal to `<RavzProvider createOptions={...}>`.
   - External mode (`editor` prop): `<RavzEditor>` binds to the caller's `RavzCoreEditor` and never disposes it.
3. **Outer-Owner Error Boundary Architecture:**
   - Hierarchy: `ThemeProvider → IconProvider → RavzProvider (Owner) → [data-ravz-root] → ShellErrorBoundary → [ChromeSurfaceBoundary(toolbar), Content + ChromeSurfaceBoundary(block-handle, table-controls), ChromeSurfaceBoundary(selection-toolbar, slash-menu, link-popover, image-dialog, table-dialog)]`.
   - A rendering exception in any chrome surface never unmounts `<RavzProvider>`, never discards the document, and keeps `RavzEditorHandle` valid.
4. **Portal Default (`portal: 'root'`):**
   - Floating surfaces render inside a `[data-ravz-portal]` child of `[data-ravz-root]` by default so host modal focus traps contain menus/dialogs and tokens/direction inherit automatically. `'body'` and explicit `HTMLElement` targets are also supported.
5. **Packaging & Peer Dependencies:**
   - Pure ESM (`"type": "module"`), strict `exports` map (`"."`, `"./styles.css"`, `"./package.json"`), `"sideEffects": ["./dist/styles.css", "./src/styles/ravz.css"]`.
   - `"use client";` preserved at line 1 of `src/index.ts` and `src/RavzEditor.ts` for Next.js App Router compatibility while remaining SSR-safe in Pages Router.
   - Peer dependencies: `react: "^18.2.0 || ^19.0.0"`, `react-dom: "^18.2.0 || ^19.0.0"`, `@ravz/react: "0.1.0"`, with runtime duplicate-copy detection via `assertSingleReactCopy()`.

---

## 2. When to Revisit

- If a future major SDK version introduces an opt-in binary diff controlled binding or if CommonJS host bundlers require a dual CJS build.
