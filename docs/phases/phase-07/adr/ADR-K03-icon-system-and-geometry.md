# K03 — Internal SVG Icon System, Hostile-SVG Validation, and Neutral Geometry Intermediate

**Purpose:** Finalize the internal icon source set, license audit, visual grid rules, generator pipeline, tree-shakeable React output, replacement slot contract, RTL mirroring rules, and neutral geometry intermediate for native phases.

- **Status:** Accepted
- **Date Verified:** `2026-12-13`
- **Inputs:** `ADR-S04` (internal SVG icon strategy), `contracts/icons/manifest.json`, `tools/icons-gen/generate.mjs`, `tools/icons-gen/test-icons-gen.mjs`, `NOTICE`

---

## 1. Context

`@ravz/react-kit` needs roughly forty consistent UI icons covering formatting marks, block types, lists, history, alignment (when enabled by schema), structure, menus, block handles, dialogs, and feedback without pulling in an external runtime icon package or leaking React dependencies into future native iOS/Android/Flutter phases.

---

## 2. Decision

1. **Source Set & License Audit:**
   - **Lucide Icons (`ISC` License, verified `2026-12-13`):** Permissive MIT-compatible license allowing commercial and closed-source embedding with attribution retained in `NOTICE`. Per-icon provenance (`source`, `originalName`, `url`, `license`, `labelKey`, `mirrorInRtl`) is tracked in `contracts/icons/manifest.json`.
   - **Final Icon List (42 icons):** `bold`, `italic`, `underline`, `strikethrough`, `code`, `link`, `unlink`, `remove-formatting`, `text`, `heading-1`, `heading-2`, `heading-3`, `bulleted-list`, `numbered-list`, `todo-list`, `toggle`, `quote`, `callout`, `code-block`, `divider`, `image`, `table`, `undo`, `redo`, `align-left`, `align-center`, `align-right`, `indent`, `outdent`, `more-horizontal`, `plus`, `grip-vertical`, `chevron-down`, `chevron-right`, `check`, `close`, `trash`, `duplicate`, `move-up`, `move-down`, `external-link`, `warning`. Every icon is consumed by at least one built-in control or surface.
2. **Visual & Security Rules:**
   - Uniform `24×24` grid (`viewBox="0 0 24 24"`), `strokeWidth="2"`, `stroke="currentColor"`, `fill="none"`, `strokeLinecap="round"`, `strokeLinejoin="round"`.
   - `tools/icons-gen/generate.mjs` rejects any SVG containing `<script>`, `<style>`, `<foreignObject>`, `<text>`, `<image>`, `<use>`, event-handler attributes (`on*`), `href`/`xlink:href`, inline `style=`, URI schemes, hardcoded colors, or invalid path syntax.
3. **Tree-Shakeable React Output (`@ravz/icons`):**
   - One file per icon (`packages/icons/src/icons/<name>.ts`) with `/*#__PURE__*/`, `"sideEffects": false`, `forwardRef<SVGSVGElement, RavzIconProps>`, `aria-hidden="true"` by default (switching to `role="img"` + `<title>` when `title` is supplied), and `data-ravz-mirror-rtl="true"` for directional icons.
   - Extension-contributed icons accept only validated `SafeIconPathSpec` (`validateSafeIconPathData`), never raw SVG/HTML markup.
4. **Neutral Geometry Intermediate & Deferral of Native Assets:**
   - `tools/icons-gen/generate.mjs` emits `packages/icons/geometry/icons-geometry.json` containing normalized `viewBox` and geometry primitives (`path`, `line`, `polyline`, `rect`, `circle`).
   - Native SwiftUI/Android VectorDrawable/Flutter icon generation is explicitly deferred to Phases 8 and 9 where those targets are built and tested.

---

## 3. Evidence

- `node tools/icons-gen/generate.mjs --check` — 42 icons + neutral geometry intermediate verified with 0 drift.
- `node tools/icons-gen/test-icons-gen.mjs` — determinism verified; 11 hostile SVG payloads rejected (`<script>`, `onload=`, `<foreignObject>`, `<style>`, inline `style=`, `<use>`, `<image>`, `<text>`, hardcoded color, bad `viewBox`, bad path syntax).
- `tsc -p packages/icons/tsconfig.json --noEmit` — passes with strict TypeScript flags.

---

## 4. When to Revisit

- When adding new built-in block kinds or surfaces that require additional icons, or when Phase 8 begins consuming `packages/icons/geometry/icons-geometry.json`.
