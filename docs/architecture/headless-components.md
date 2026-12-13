# Platform-Neutral Headless Composable Component & State Contract

**Purpose:** Define the platform-neutral state vocabulary, hook/subscription concepts, accessibility semantics, and complete pointer-to-keyboard equivalence matrix for Ravz SDK Layer 1 composable integrations (`@ravz/react` on Web, React Native & SwiftUI/Compose in Phase 8, Flutter widgets in Phase 9).

---

## 1. Core Law: Orchestration Without Document Ownership

1. **Zero Document Ownership in UI Tree:** The composable UI layer owns editor lifecycle orchestration, state selectors, and chrome primitives (toolbars, menus, dialogs, tooltips, floating popovers). It **never** stores document content in UI state and **never** renders editable text runs.
2. **Headless State Projection:** Primitives emit zero visual stylesheets; visual state (`on`/`off`, `open`/`closed`, `disabled`, `active`, `orientation`, `focus-visible`) is exposed exclusively through semantic state attributes and platform accessibility properties.
3. **Every Pointer Action Has a Keyboard Path (`§3.3.6`):** No command or UI affordance may rely exclusively on pointer hover, drag, or click.

---

## 2. Subscription & Selector Vocabulary

| Concept | Responsibility | Lifecycle / Concurrency Guarantee |
| --- | --- | --- |
| **`Provider` (`RavzProvider`)** | Owns or borrows one `RavzCoreEditor`; exposes `status` (`idle -> initializing -> ready \| error -> disposing -> disposed`). | Misuse (`editor` + `createOptions` both or neither) fails immediately (`RCT-001`); Strict Mode / rapid remounts end with `0` leaked handles (`WEB-007`). |
| **`EditorStatus` (`useEditorStatus`)** | Reports `{ status, isReady, error }` synchronously on server and client. | Safe in SSR (`status === 'idle'`). |
| **`EditorState` (`useEditorState`)** | Projects a pure selector over `CoreSnapshot` with `isEqual` memoization. | Tear-free across concurrent renders; warns in dev on unstable selector output (`RCT-003`). |
| **`Selection` (`useSelection`)** | Subscribes strictly to normalized `WireSelection`. | Unchanged selection never triggers re-renders on metadata/capability updates. |
| **`Command` / `Capabilities` (`useCommand`, `useCapabilities`)** | Exposes `{ run, enabled, active }` or availability map. | Aggregates all subscribed command IDs into **at most one** engine `query_capabilities` call per revision (`§9.3.4`). |
| **`UiItems` (`useUiItems`)** | Returns Phase 5 resolved extension UI items (`id`, `label`, `accessibleName`, `enabled`, `active`, `shortcutHint`). | Plain text data only; hides quarantined/missing commands automatically. |
| **`Diagnostics` (`useDiagnostics`)** | Streams structured `EXT-*`, `WEB-*`, and `RCT-*` diagnostics. | Content-free; bounded ring buffer. |
| **`EditorContent`** | Renders an empty host container mounting the platform surface + isolated island portals. | Zero hydration mismatch; second mount on same editor fails (`WEB-012`). |

---

## 3. Headless Primitive Specifications & State Vocabulary

| Primitive | Required Consumer Input | State Vocabulary (`data-*` / Accessibility) | Keyboard & Focus Contract |
| --- | --- | --- | --- |
| **`Toolbar` / `ToolbarGroup` / `ToolbarSeparator`** | Accessible name (`aria-label` or `aria-labelledby`; missing emits `RCT-006`). | `role="toolbar"`, `aria-orientation`, `data-orientation="horizontal\|vertical"`. | Single tab stop (**roving `tabIndex`**); `ArrowLeft`/`ArrowRight` (mirrored in `RTL`), `Home`/`End`; `Alt+F10` jumps from surface to toolbar; `Escape` returns focus to surface; heals roving stop when dynamic items unmount. |
| **`ToolbarButton` / `ToolbarToggle` / `ToolbarCustomItem`** | Accessible name (visible text or `aria-label`). | `data-state="on\|off"`, `data-active`, `data-disabled`, `data-focus-visible`, `aria-disabled="true"`, `aria-pressed="true\|false"` (on Toggle). | Disabled items stay focusable via `aria-disabled="true"` by default for screen-reader discoverability (`ADR-W11`); activation preserves editor selection and returns focus to surface by default. |
| **`Menu` (`Trigger`, `Content`, `Item`, `Separator`) & `ToolbarDropdown`** | Trigger accessible name. | `aria-haspopup="menu"`, `aria-expanded`, `role="menu"`, `role="menuitem"`, `data-state="open\|closed"`, `data-disabled`. | `Enter`/`Space`/`ArrowDown` opens & focuses first enabled item; `ArrowDown`/`ArrowUp` cycles; `Home`/`End` jumps; printable character typeahead; `Escape` closes & restores trigger focus. |
| **`Dialog` (`Trigger`, `Content`, `Title`, `Description`, `Close`)** | `DialogTitle` (or `aria-label`). | `role="dialog"`, `aria-modal="true"`, `aria-labelledby`, `aria-describedby`, `data-state="open\|closed"`. | Traps `Tab`/`Shift+Tab` inside dialog; marks sibling regions `inert`/`aria-hidden`; preserves editor selection while open; `Escape` or `DialogClose` closes & restores focus. |
| **`Tooltip` (`Trigger`, `Content`)** | Trigger must carry its own accessible name independent of tooltip. | `role="tooltip"`, `aria-describedby` on trigger when open, `data-state="open\|closed"`. | Opens on keyboard focus and pointer hover; dismisses on `Escape` or blur without stealing focus. |
| **`FloatingLayer` / `SelectionToolbar`** | Accessible name on inner toolbar; every exposed command must also have a shortcut or main-toolbar item. | `data-state="open"`, `data-placement`. | Positioned from `GeometryPort` selection rectangles; **suspended during IME composition**; never traps focus; hides on `Escape` or blur. |

---

## 4. Complete Pointer-to-Keyboard Equivalence Table (`§3.3.6`, `§11.3`)

| Pointer Interaction | Keyboard Equivalent | Scenario / Suite |
| --- | --- | --- |
| Click inside surface to place caret | `Tab` into surface (restores last selection); arrow keys, `Home`/`End` | `SCN-SEL-001`, `SCN-SEL-003` |
| Drag across blocks to select range | `Shift+Arrow*`, `Mod+A` (Select All) | `SCN-SEL-002`, `SCN-KEY-001` |
| Drag-and-drop selected text to move | `Mod+X` (Cut) -> arrow to destination -> `Mod+V` (Paste) | `SCN-CLIP-002`, `SCN-CLIP-004` |
| Click toolbar button / toggle | `Alt+F10` to focus toolbar -> `ArrowLeft`/`ArrowRight` -> `Enter`/`Space` (`Escape` returns to surface) | `SCN-A11Y-002` |
| Click selection-anchored floating toolbar | Direct keyboard shortcut (`Mod+B`/`I`/`U`/`E`) or `Alt+F10` main toolbar | `SCN-INPUT-006`, `SCN-A11Y-002` |
| Click menu / dropdown item | `Enter`/`ArrowDown` on trigger -> `ArrowDown`/`ArrowUp`/typeahead -> `Enter` | `SCN-A11Y-003` |
| Open / dismiss modal dialog | Activate trigger via `Enter` -> `Tab` within trap -> `Escape` to dismiss & restore focus | `SCN-A11Y-004` |
| Click island frame to select / delete / enter | Arrow into island from adjacent block -> `Enter` to focus inner control, `Escape` to exit to island selection, `Backspace`/`Delete` to remove | `SCN-ISL-001`, `SCN-ISL-002` |
| Hover trigger to view tooltip | Focus trigger via `Tab` / roving arrow (`Escape` dismisses tooltip) | `SCN-A11Y-005` |
| `Ctrl`/`Cmd`+Click link in editable surface |Read-only link `Tab` + `Enter`, or link command / dialog action | `SCN-SEC-003` |
