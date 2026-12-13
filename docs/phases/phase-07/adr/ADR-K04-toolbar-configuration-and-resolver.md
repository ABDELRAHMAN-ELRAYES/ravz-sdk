# K04 — Declarative Toolbar Configuration, Pure Resolver, and Disabled-Control Accessibility

**Purpose:** Finalize the typed toolbar configuration schema, closed built-in identifier union, pure resolver invariants, disabled-control focus policy, custom-item public context, extension-item merging, and JSON-serializable subset.

- **Status:** Accepted
- **Date Verified:** `2026-12-13`
- **Inputs:** `packages/react-kit/src/toolbar/{items,config,presets,resolve}.ts`, `packages/react-kit/tests/toolbar-resolver.test.mjs`, `packages/react-kit/tests/type-checks.ts`

---

## 1. Decision

1. **Closed `BuiltInItemId` Union:** All 24 built-in controls are enumerated in a closed union (`undo`, `redo`, `block-type`, `bold`, `italic`, `underline`, `strikethrough`, `code`, `link`, `clear-formatting`, `bulleted-list`, `numbered-list`, `todo-list`, `quote`, `callout`, `code-block`, `divider`, `image`, `table`, `align-left`, `align-center`, `align-right`, `indent`, `outdent`). Unknown identifiers fail TypeScript compilation.
2. **Unsupported vs. Unavailable:**
   - **Unsupported (omitted):** Items whose schema feature or host adapter is absent (e.g., alignment on the built-in schema, `image` without `AssetAdapter`, or a block kind removed from schema) are omitted completely.
   - **Unavailable (disabled with reason):** Supported items whose command cannot currently run remain rendered with `aria-disabled="true"` and remain keyboard-focusable inside the toolbar's roving tabindex (`ADR-W11`) so keyboard and screen-reader users can discover them and hear the localized engine refusal reason.
3. **Pure, Deterministic, Referentially Stable Resolver:** `resolveToolbar(config, input, prev)` performs zero DOM reads, collapses leading/trailing/doubled separators, drops empty groups, and reuses prior object identities for unchanged items so React controls re-render only when their own state changes.
4. **Custom Item Isolation:** `CustomButtonItem` and `CustomRenderItem` receive a public-only `CustomItemContext` (`run`, `canRun`, `capabilities`, `selection`, `mode`) with no access to raw engine internals. Throwing predicates hide the item and report via `onError`; throwing renderers are contained by per-item error boundaries.
5. **JSON-Serializable Subset:** `SerializableToolbarConfig` excludes functions and React nodes so host applications can store and transmit toolbar layouts as JSON.

---

## 2. Evidence

- `packages/react-kit/tests/toolbar-resolver.test.mjs` — verifies unsupported omission, unavailable refusal reasons, `mixed` toggle states, separator collapse, referential stability, overflow monotonicity, extension collision handling, and custom-item error isolation.
- `packages/react-kit/tests/type-checks.ts` — verifies compile-time failures via `@ts-expect-error`.

---

## 3. When to Revisit

- When the Rust schema adds a new built-in block kind or property (such as `alignment`), extend `BuiltInItemId` and `BUILTIN_TOOLBAR_ITEMS`.
