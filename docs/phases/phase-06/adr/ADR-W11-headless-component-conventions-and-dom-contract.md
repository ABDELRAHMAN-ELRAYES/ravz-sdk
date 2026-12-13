# W11 — Headless Component Conventions, Slot Polymorphism, and Public DOM Styling Contract

**Purpose:** Establish consistent prop conventions, ref forwarding, `asChild` slot composition, `data-*` state attributes, and the documented `DOM_CONTRACT_ATTRIBUTES` contract connecting Phase 6 headless layers to Phase 7 (`@ravz/react-kit`) and custom consumer stylesheets.

- **Status:** Accepted
- **Date Verified:** `2026-12-06`
- **Inputs:** `docs/architecture/headless-components.md`, `packages/web/src/contract/attributes.ts`, `packages/react/src/primitives/`

---

## 1. Context

Phase 6 ships zero CSS (`ADR-S03`), while Phase 7 (`@ravz/react-kit`) and third-party design systems must style both the `@ravz/web` editing surface and `@ravz/react` composable controls purely through stable selectors, refs, and polymorphic composition without monkey-patching DOM internals or coupling to private class names.

---

## 2. Decision

1. **Frozen Surface DOM Attribute Contract (`DOM_CONTRACT_ATTRIBUTES`):**
   - `@ravz/web` exports `DOM_CONTRACT_ATTRIBUTES` (`stable` tier) defining all `27` canonical `data-ravz-*` selectors (`data-ravz-surface`, `data-ravz-mode`, `data-ravz-composing`, `data-ravz-placeholder`, `data-ravz-empty`, `data-ravz-block-id`, `data-ravz-block-kind`, `data-ravz-block-role`, `data-ravz-block-class`, `data-ravz-content`, `data-ravz-children`, `data-ravz-depth`, `data-ravz-level`, `data-ravz-list-marker`, `data-ravz-list-style`, `data-ravz-selected`, `data-ravz-mark`, `data-ravz-inline-role`, `data-ravz-atom`, `data-ravz-filler`, `data-ravz-hard-break`, `data-ravz-decoration`, `data-ravz-island`, `data-ravz-island-supported`, `data-ravz-announcer`, `data-ravz-text-color`, `data-ravz-highlight`).
   - Styling layers target `[data-ravz-*]` and semantic tags (`p`, `h1`–`h3`, `blockquote`, `pre > code`, `strong`, `em`, `u`, `s`, `code`, `mark`, `a`); `serializeCanonicalDom` (`@ravz/testing`) locks attribute stability in tests.
2. **Headless Primitive State & Polymorphism Conventions:**
   - Interactive primitives forward `React.Ref` (`forwardRef`), accept standard HTML attributes (`className`, `id`, event handlers), and support `asChild?: boolean` (`mergeSlotProps` composing consumer `onClick`/`onKeyDown`/`onMouseDown`, `className`, and `ref` without swallowing `event.defaultPrevented`).
   - Headless controls expose uniform styling hooks matching `docs/architecture/headless-components.md`:
     - `data-state`: `'on' | 'off'` (toggles/active buttons) or `'open' | 'closed'` (menus, dialogs, tooltips, floating layers).
     - `data-disabled`: `''` when disabled (`undefined` when enabled).
     - `data-active`: `''` when active/highlighted (`undefined` otherwise).
     - `data-orientation`: `'horizontal' | 'vertical'`.
   - Toolbar/menu buttons call `ev.preventDefault()` on `mousedown` by default (`preventFocusSteal`) so pointer clicks execute formatting commands without blurring the editing surface's native selection.

---

## 3. Consequences

- **Positive:** Phase 7 `@ravz/react-kit` and Tailwind/CSS-Modules/vanilla-CSS consumers can theme every block, mark, island, placeholder, and toolbar state with zero JS changes and zero CSS specificity wars.
- **Trade-offs:** Any future removal or rename of a `DOM_CONTRACT_ATTRIBUTES` entry is a breaking API change governed by `contracts/api/snapshots/typescript_web/public-api.snapshot.json`.
