# Accessibility Guide & Assistive-Technology Matrix (`@ravz/react-kit`)

**Purpose:** Document verified automated WCAG 2.2 AA compliance, keyboard paths, known limitations, and the honest manual assistive-technology matrix (`§13.4`, `ADR-K04`, `ADR-K07`).

## Automated Verification (`2026-12-13`)

- **Contrast (`tools/contrast-check/verify-contrast.mjs`):** `80/80` pairing×mode checks passed (`light`, `dark`, `high-contrast`, `high-contrast-light`; min normal text `5.21:1 >= 4.5:1`, min high-contrast text `7.66:1 >= 7.0:1`, min UI/focus `4.76:1 >= 3.0:1`).
- **`axe-core` WCAG 2.2 AA (`tests/e2e/web/run-react-kit-browser.mjs`):** **0 violations** in headless **Chromium `159.0.8154.6`** and **Firefox `159.0`** across `light`, `dark`, `high-contrast`, `high-contrast-light`, `rtl-arabic`, `pseudo-locale`, `compact` (`420px`), and unstyled (`noCss=1`) modes.

## Keyboard Paths

- `Alt+F10`: focus primary formatting toolbar (roving tabindex, RTL-aware ArrowLeft/ArrowRight, Home/End, Escape returns focus to editor).
- `Alt+Shift+T`: focus floating selection toolbar; `Escape` dismisses and preserves selection.
- `Alt+Shift+B`: open Block Menu for active block (Turn into, Duplicate, Move Up, Move Down, Delete — WCAG 2.5.7 alternative to drag).
- `/`: open Slash Menu outside code blocks and outside IME composition (`ArrowDown`/`ArrowUp`/`Enter`/`Tab`/`Escape`).

## Manual Assistive-Technology & Real-Device Matrix (Honest Status)

No desktop screen reader or physical mobile device is attached in this headless Linux CI environment. Every manual cell below is recorded honestly as **Not tested in this environment**:

| Environment | Toolbar (pressed/mixed/disabled reason) | Block-Type & Link Popover | Slash Menu | Block Menu & Dialogs | Read-only & RTL |
| --- | --- | --- | --- | --- | --- |
| Windows — NVDA + Firefox/Chrome | Not tested in this environment | Not tested in this environment | Not tested in this environment | Not tested in this environment | Not tested in this environment |
| Windows — JAWS + Chrome | Not tested in this environment | Not tested in this environment | Not tested in this environment | Not tested in this environment | Not tested in this environment |
| macOS — VoiceOver + Safari | Not tested in this environment | Not tested in this environment | Not tested in this environment | Not tested in this environment | Not tested in this environment |
| iOS — VoiceOver + Safari | Not tested in this environment | Not tested in this environment | Not tested in this environment | Not tested in this environment | Not tested in this environment |
| Android — TalkBack + Chrome | Not tested in this environment | Not tested in this environment | Not tested in this environment | Not tested in this environment | Not tested in this environment |
