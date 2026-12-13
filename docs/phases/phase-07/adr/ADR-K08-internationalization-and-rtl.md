# K08 — Internationalization, Refusal-Reason Localization, Pseudo-Locale, and RTL Support

**Purpose:** Document the typed message dictionary, engine refusal-code mapping, minimal formatting strategy, official v1 locale scope, pseudo-locale and Arabic RTL fixtures, and hydration-safe platform shortcut hints.

- **Status:** Accepted
- **Date Verified:** `2026-12-13`
- **Inputs:** `packages/react-kit/src/i18n/{messages,en,format}.ts`, `packages/react/src/hooks/capabilities-and-geometry.ts`

---

## 1. Decision

1. **Zero-Dependency Typed Dictionary:** Every visible string and every engine refusal code (`CMD-READ-ONLY`, `HIS-NOTHING-TO-UNDO`, `HIS-NOTHING-TO-REDO`, `SCH-TEXT-CAPABILITY`, `SCH-CONVERSION-DISALLOWED`, `TXT-UNSAFE-URL`, `SEL-INVALID-BLOCK`, `CMD-CANNOT-EXECUTE`, plus `refusal.default`) is keyed by the closed `MessageKey` union. Messages render strictly as plain text (never HTML).
2. **Minimal Formatting:** Simple `{param}` interpolation and platform `Intl.PluralRules` for slash-menu result counts; zero external i18n runtime dependency.
3. **v1 Locale Scope:** English (`en`, `DEFAULT_KIT_MESSAGES`) is the sole official v1 locale. `createPseudoLocaleMessages()` (`en-XA`, accented + ~40% expanded) and `ARABIC_TEST_MESSAGES` (`ar` RTL fixture) are shipped for automated layout, truncation, and RTL verification.
4. **Hydration-Safe Platform Shortcut Hints:** On SSR and initial hydration pass, platform hint is `'unknown'`, suppressing OS-specific glyph differences (`⌘` vs `Ctrl+`). After mount (or when an explicit `platform` option is passed), formatted shortcut hints appear with zero React hydration warnings.
5. **RTL Mirroring & Logical CSS:** `dir` (`ltr` | `rtl` | `auto`) propagates to `[data-ravz-root]`, `[data-ravz-portal]`, and `<EditorContent>`. Directional icons marked `mirrorInRtl: true` in `contracts/icons/manifest.json` flip horizontally via `[data-dir="rtl"] [data-ravz-mirror-rtl="true"] { transform: scaleX(-1); }`.

---

## 2. Evidence

- `packages/react-kit/tests/toolbar-resolver.test.mjs` — verifies refusal-code lookup, `Intl.PluralRules`, pseudo-locale placeholder preservation, and Arabic overrides.

---

## 3. When to Revisit

- When adding additional official translated locales in v1.x via community or vendor locale packs.
