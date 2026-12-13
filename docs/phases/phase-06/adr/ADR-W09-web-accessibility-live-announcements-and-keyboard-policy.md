# W09 — Web Accessibility Mapping, Polite Live Announcements, and Keyboard Navigation Policy

**Purpose:** Define table-driven WAI-ARIA 1.2 projection of `contracts/a11y/semantics.json`, polite live-region command announcements, `MessageCatalog` internationalization, and keyboard focus loops across surface, toolbar, menus, dialogs, and islands.

- **Status:** Accepted with unproven assumptions (automated `axe-core` WCAG 2.1 AA verified in Chromium `159` and Firefox `159`; manual NVDA, JAWS, and macOS VoiceOver scripts delivered in `tests/a11y/screen-reader-protocols.md`, not executed on headless Linux host)
- **Date Verified:** `2026-12-06`
- **Inputs:** `contracts/a11y/semantics.json` (`ADR-R05`, 23 canonical `A11yRole` entries), WAI-ARIA 1.2 & APG 1.2

---

## 1. Context

Rich-text editors frequently fail accessibility audits due to unlabeled `contenteditable` roots, invalid ARIA attributes on semantic HTML tags (such as `aria-selected` on `<p>`), keyboard traps on `Tab`, toolbar clicks stealing caret position, or hardcoded English status strings.

---

## 2. Decision

1. **Mandatory Accessible Surface Name (`RCT-006`) & First Rule of ARIA:**
   - `createSurface` and `<EditorContent />` require `accessibleName` (`string` -> `aria-label` or `{ labelledBy }` -> `aria-labelledby`), emitting `RCT-006` if empty.
   - `SEMANTICS_ROLE_TABLE` maps all 23 canonical `A11yRole`s (`contracts/a11y/semantics.json`) while omitting redundant `role`/`aria-level` attributes when native HTML elements (`<p>`, `<h1>`–`<h3>`, `<blockquote>`, `<pre>`, `<hr>`, `<figure>`, `<table>`, `<tr>`, `<td>`, `<th scope="col|row">`, `<a>`) already carry implicit semantics.
   - State attributes (`aria-checked`, `aria-expanded`, `aria-selected`, `aria-readonly`) are gated strictly by WAI-ARIA 1.2 role allowlists (`ARIA_CHECKED_ROLES`, `ARIA_EXPANDED_ROLES`, `ARIA_SELECTED_ROLES`, `ARIA_READONLY_ROLES`); non-ARIA-selectable blocks expose `data-ravz-selected` / `data-ravz-expanded`, verified with **zero** `axe-core` violations.
2. **Coalesced Polite Live Region & Parameterized `MessageCatalog`:**
   - Each surface owns one visually hidden `<div data-ravz-announcer="true" role="status" aria-live="polite" aria-atomic="true">` styled exclusively via CSSOM (`FUNCTIONAL_STYLE_CONTRACT.liveAnnouncer`).
   - Announcements fire only on non-obvious state transitions (formatting commands, undo/redo, mode switches), coalesce rapid repeats via microtask, and are suppressed during active IME composition (`isComposing`).
   - Zero hardcoded UI strings exist in logic: all labels and announcements route through `MessageCatalog` (`RavzMessagesProvider` in React, `createPseudoLocaleMessages` in testing).
3. **Configurable `Tab` Policy & Roving Focus Loops:**
   - `Tab` / `Shift+Tab` inside list/indentable contexts executes indent/outdent only when configurable `tabPolicy` (`'indentWhenApplicable'` default vs `'alwaysMoveFocus'`) permits; otherwise focus moves cleanly out of the surface (zero WCAG 2.1.2 keyboard trap).
   - `Alt+F10` jumps from surface to registered `<Toolbar>`; `<Toolbar>` implements single-tab-stop roving `tabindex` (`0` / `-1`) with `ArrowLeft`/`ArrowRight` direction inverted automatically when `dir="rtl"`, `Home`/`End` jumps, disabled-item focus healing when reactive capabilities disable the focused button, and `Escape` / command activation restoring focus directly to the editing surface.

---

## 3. Consequences

- **Positive:** `0` `axe-core` violations across both vanilla `@ravz/web` and full composable `@ravz/react` proof apps; full keyboard operability in LTR and RTL; pseudo-locale verifiable i18n.
- **Trade-offs:** Live screen-reader speech nuances across NVDA/JAWS/VoiceOver require manual protocol sign-off (`tests/a11y/screen-reader-protocols.md`).
