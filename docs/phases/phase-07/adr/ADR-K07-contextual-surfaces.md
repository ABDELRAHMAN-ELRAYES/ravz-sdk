# K07 — Contextual Surfaces: Selection Toolbar, Slash Menu, Block Handle/Menu, Link, Image, and Table Controls

**Purpose:** Finalize triggers, keyboard paths, IME interplay, coarse-pointer touch policies, accessibility semantics, and portal behavior for every contextual surface in `@ravz/react-kit`.

- **Status:** Accepted with unproven assumptions (screen-reader announcements on live rich-text editables and real iOS/Android physical-device testing remain pending manual execution per `docs/guides/accessibility.md`)
- **Date Verified:** `2026-12-13`
- **Inputs:** `packages/react-kit/src/surfaces/{selection-toolbar,link-popover,image-dialog,table-controls,slash-menu,block-handle}.ts`, `ADR-W08` (IME composition policy)

---

## 1. Decision

1. **Floating Selection Toolbar (`KitSelectionToolbar`):**
   - Shown for non-collapsed range selections while editable; hidden during IME composition, during pointer drag (`pointerdown` → `pointerup`), on collapse, on blur outside the editor/toolbar, and when the selection scrolls out of viewport.
   - Off by default on coarse pointers (`(pointer: coarse)`) to avoid colliding with native OS selection menus (`showOnTouch: true` opts in).
   - Keyboard path: `Alt+Shift+T` moves focus into the selection toolbar; `Escape` dismisses and returns focus to the editor with selection intact.
2. **Slash Menu (`SlashMenu`):**
   - Triggers on `/` at offset 0 of a text block or immediately after whitespace; never inside `core.code` and never while `capabilities.isComposing` is true.
   - Uses `commands.executeSlashCommand` so `/query` removal and block transformation/extension command execute in **one atomic engine transaction** with a single undo step.
   - Focus stays inside the editable surface; menu exposes `role="listbox"` + polite `aria-live="polite"` result count via `Intl.PluralRules`. `Escape` closes and leaves typed text untouched.
3. **Single-Instance Block Handle & Block Menu (`BlockHandle`, `BlockMenu`):**
   - Strictly one handle instance mounted per editor (`O(1)` at 10,000+ blocks).
   - Drag-to-reorder sets `RAVZ_BLOCK_DRAG_MIME` and delegates drop handling (`MoveBlock`) to `@ravz/web`.
   - Keyboard path: `Alt+Shift+B` opens `BlockMenu` for the active block (Turn into, Duplicate, Move Up, Move Down, Delete, extension items), satisfying WCAG 2.5.7 Dragging Movements.
   - Touch devices skip hover tracking and show the handle for the caret-focused block only, favoring Move Up / Move Down menu items.
4. **Link Popover (`LinkPopover`):**
   - Engine `ApplyLink` is authoritative; `TXT-UNSAFE-URL` renders as a localized inline alert. Read-only mode renders only a safe `rel="noopener noreferrer"` link open action.
5. **Image Dialog (`ImageDialog`):**
   - Omitted entirely from toolbar and slash menu unless the host supplies `AssetAdapter` (`{ pick, resolve? }`). Includes mandatory accessible alt-text field, busy indicator, and error alert.
6. **Table Controls (`TableInsertDialog`, `TableControls`):**
   - Numeric row (`1..=512`) and column (`1..=32`) insertion dialog (accessible without custom mouse-grid widgets) + contextual strip when `capabilities.tableContext !== null`, preserving rectangularity through engine `TablePropertyValidator`.

---

## 2. When to Revisit

- After executing manual NVDA/JAWS/VoiceOver/TalkBack protocols and physical iOS Safari / Android Chrome tests.
