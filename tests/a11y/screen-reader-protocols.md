# Manual Screen Reader & Assistive Technology Test Protocol

> **Honest Execution Status:** Automated ARIA role/attribute verification (`contracts/a11y/semantics.json` vector tests + `axe-core` WCAG 2.1 AA scans across Chromium & Firefox) is **verified (automated)**. Live speech output and virtual-cursor navigation in **NVDA**, **JAWS**, and **macOS VoiceOver** are **`protocol delivered, not executed`** in this headless Linux environment and must be executed before marking screen-reader AT support verified.

---

## Target Matrix

| Screen Reader | Browser | OS | Target Status |
|---|---|---|---|
| **VoiceOver** | Safari 16.4+ | macOS | Protocol delivered, not executed |
| **NVDA (latest)** | Firefox ESR / Chrome | Windows 11 | Protocol delivered, not executed |
| **JAWS (latest)** | Edge / Chrome | Windows 11 | Protocol delivered, not executed |

---

## Protocol 1 — Surface Discovery, Modes, and Headings

1. Navigate into `apps/example-react-composable` via `Tab`.
2. **Verify AT Announcement:**
   - Focus lands on `[data-ravz-surface]` (`role="textbox"`, `aria-multiline="true"`, accessible label `"Composable document body"`).
3. Enter heading block (`level: 1`, `level: 2`), bullet list item, checkbox todo item (`checked: true`), blockquote, image (`alt="Ravz Logo"`), and divider (`<hr>`).
4. Press AT heading navigation shortcut (`H` in NVDA browse mode / `VO+Cmd+H` in VoiceOver).
5. **Verify:** AT announces heading level (`"heading level 2"`), checkbox state (`"checked"` / `"not checked"`), image alt text, and list item positions cleanly without duplicate role announcements.

## Protocol 2 — Live Region Command Announcements (`ADR-W09`)

1. Press `Mod+B` (Toggle Bold), `Mod+Z` (Undo), and toggle Read-Only mode.
2. **Verify:** `[data-ravz-announcer]` (`aria-live="polite"`) speaks a single concise announcement (`"Applied Bold"`, `"Undid last change"`, `"Editor switched to read-only"`) and NEVER speaks on ordinary character typing or active IME composition.

## Protocol 3 — Keyboard-Only Toolbar, Menu, and Modal Dialog Loops

1. While focused inside surface, press `Alt+F10` (Windows/Linux) or configured toolbar shortcut to jump to `[role="toolbar"]`.
2. Move across groups with `ArrowRight`/`ArrowLeft` (`Home`/`End`), switch document direction to RTL and verify `ArrowLeft` advances visually forward.
3. Press `Escape` on toolbar -> focus returns directly to exact saved caret offset inside `[data-ravz-surface]`.
4. Open `Menu` (`ArrowDown` + first-letter typeahead skipping disabled items) and open `Dialog` (confirm `Tab`/`Shift+Tab` stays trapped inside modal dialog; background receives `inert`; `Escape` restores trigger focus).

## Protocol 4 — Isolated React Island Keyboard Escape

1. Move selection onto `Callout Card` island block (`demo.callout.card`).
2. Press `Tab` / `Enter` to activate inner toggle control inside `[data-ravz-island]`.
3. **Verify:** Inner button activates cleanly and `Escape` returns navigation control to surface without losing position.
