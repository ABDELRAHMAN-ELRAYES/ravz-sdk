# Manual OS Input Method & Soft Keyboard Test Protocol

> **Honest Execution Status:** `protocol delivered, not executed` in CI/container runs. Automated Playwright tests in `tests/e2e/web/suite-core-surface.mjs` cover `simulated` `CompositionEvent` / `InputEvent` sequences only; real OS IME preedit popup placement, candidate conversion, dead keys, and mobile autocorrect must be executed manually against `apps/playground-web` before promotion out of pre-release.

---

## Pre-Flight Setup

1. Build `@ravz/{wasm,core,web,react}` (`./tools/build/build-web-packages.sh`) and open both `apps/playground-web` (vanilla surface) and `apps/example-react-composable` in a non-headless desktop/device browser.
2. Enable performance/diagnostic overlay (`onDiagnostic` + `TelemetryRecorder`) to verify zero `WEB-001`, `WEB-003`, `WEB-004`, or `WEB-014` errors during composition.

---

## Protocol 1 — macOS Japanese IME (`Kotoeri` / Safari & Chrome & Firefox)

1. Place caret at end of a paragraph containing `"Hello "` and switch input source to **Hiragana**.
2. Type `nihongo` (preedit underline appears: `にほんご`).
3. **Verify:**
   - Candidate popup anchors immediately below the composing text (`WebGeometryPort.caretRect` / browser native caret matches visual preedit).
   - `data-ravz-composing="true"` is present on `[data-ravz-surface]`.
   - `SelectionToolbar` remains suppressed while `data-ravz-composing="true"`.
4. Press `Space` to convert (`日本語`) and `Return` to commit.
5. **Verify:**
   - Exactly `'Hello 日本語'` exists in the paragraph (zero duplicated preedit syllables, zero lost spaces).
   - `Ctrl/Cmd+Z` undoes the committed composition atomically.

## Protocol 2 — macOS Dead Keys (`Option+E`, `e` -> `é`) & Dictation

1. Switch to **ABC** layout; press `Option+E` then `e` in middle of `"rsumé"`.
2. Verify `'résumé'` without deleting adjacent characters or splitting bold mark runs.

## Protocol 3 — Windows Microsoft Pinyin & Korean Hangul (Edge / Chrome / Firefox)

1. Switch to **Chinese (Simplified) Microsoft Pinyin** and type `zhongwen`, select candidate `1` (`中文`), then immediately press `Backspace` once.
2. **Verify:** Only `'文'` is removed, leaving `'中'`; caret remains right after `'中'`.
3. Switch to **Korean 2-Set** and compose `한글` followed by `Enter` while composition is active on the final Jamo syllable.
4. **Verify:** Last syllable commits into block 1 and new paragraph opens cleanly with caret at offset `0`.

## Protocol 4 — iOS Safari & Android Chrome Soft Keyboard (Best-Effort v1)

1. Open on real device over LAN or tunnel.
2. Type a misspelled word and accept Gboard / iOS QuickType replacement suggestion (`insertReplacementText`).
3. Verify replacement uses `InputEvent.getTargetRanges()` mapping cleanly via `mapDomPointToEnginePosition`, without corrupting surrounding marks.
4. Verify page scroll does not leave floating/selection toolbars overlapping the software keyboard (`visualViewport` clamping).
