# W10 — Browser Security Model: Strict CSP, Enforced Trusted Types, URL Allowlisting, and Foreign-Mutation Defense

**Purpose:** Define XSS sink elimination, Content-Security-Policy (`style-src 'none'`, `script-src 'self' 'wasm-unsafe-eval'`) and Trusted Types (`require-trusted-types-for 'script'`) compatibility, URL scheme allowlisting, prototype-pollution immunity, and third-party DOM mutation recovery.

- **Status:** Accepted
- **Date Verified:** `2026-12-06`
- **Inputs:** `tests/security/xss-corpus/corpus.json`, Playwright strict-CSP E2E runs (`strictCsp=true` in Chromium `159` and Firefox `159`), `ADR-S08` / Phase 1 `TXT-UNSAFE-URL`

---

## 1. Context

Web editors process untrusted user text, pasted clipboard payloads, external document JSON, extension-contributed labels, custom island properties, and link/image URLs inside host applications that frequently enforce strict Content Security Policies (no `'unsafe-inline'` scripts or styles) and W3C Trusted Types (`require-trusted-types-for 'script'`).

---

## 2. Decision

1. **Zero HTML Parser or Script Sinks (`Trusted Types` Native Compliance Without Policy Creation):**
   - `@ravz/web` and `@ravz/react` never call `innerHTML`, `outerHTML`, `insertAdjacentHTML`, `document.write`, `DOMParser`, `Range.createContextualFragment`, `eval`, or `new Function`.
   - Every DOM node is constructed through `document.createElement`, `document.createTextNode`, and `Text.data` assignment. Consequently, both packages execute with **zero** violations under `require-trusted-types-for 'script'` without requiring consumers to register a permissive Trusted Types policy (`verified (automated)` in Chromium `159`).
2. **Strict `style-src 'none'` Compatibility via CSSOM:**
   - Zero `<style>` tags or `element.setAttribute('style', ...)` calls exist anywhere in `@ravz/web` or `@ravz/react`.
   - Functional editing and positioning styles (`whiteSpace: 'pre-wrap'`, live-announcer clipping, floating `transform`) are applied exclusively through CSSOM property assignments (`element.style.*`), verified with **zero** `securitypolicyviolation` events under `style-src 'none'` in Chromium `159` and Firefox `159`.
3. **Closed URL Scheme Allowlist & Safe Link Activation:**
   - `sanitizeLinkUrl` permits only `https:`, `http:`, `mailto:`, `tel:`, and explicit relative paths (`/path`, `#hash`), stripping ASCII control characters and whitespace before scheme inspection to defeat `java\tscript:` / `vbscript:` / `data:text/html` obfuscation (`corpus.json`).
   - Rendered `<a>` elements always carry `rel="noopener noreferrer"`; in `editable` mode, plain clicks place the caret rather than navigating, requiring `Ctrl`/`Meta`+click (or `readOnly` mode) to activate links.
   - `sanitizeAssetUrl` permits `https:`, `http:`, `blob:`, relative paths, and strictly validated raster `data:image/{png,jpeg,jpg,gif,webp,avif};base64,...` — rejecting `data:image/svg+xml` (which can embed `<script>`).
4. **Null-Prototype Option/Prop Cloning & Resource Ceilings:**
   - Untrusted dictionaries (clipboard MIME maps, island `props`, extension manifests) are copied into `Object.create(null)` records stripping `__proto__`, `constructor`, and `prototype`.
   - Bounded ceilings protect browser memory: `DEFAULT_MAX_CLIPBOARD_BYTES` (`4 MiB`, `LIM-WEB-CLIPBOARD-BYTES`), `MAX_QUEUED_COMPOSITION_UPDATES` (`64`, `LIM-WEB-COMPOSITION-QUEUE`), `MAX_OBSERVER_BACKLOG_RECORDS` (`256`, `LIM-WEB-OBSERVER-BACKLOG`), and `MAX_SURFACE_DIAGNOSTICS` (`128`, `LIM-WEB-DIAGNOSTICS`).
5. **`ForeignMutationGuard` & Storm Circuit Breaker (`WEB-003`, `WEB-014`):**
   - Unexpected DOM mutations injected by browser extensions or page scripts outside adapter writes and `[data-ravz-island]` boundaries emit content-free `WEB-003` diagnostics and repair affected blocks from the engine `RenderTree` (never importing rogue DOM into the document). If a hostile script mutates in a loop (`> 12` repairs within `1,000 ms`), the circuit breaker trips (`WEB-014`) to prevent main-thread lockup.

---

## 3. Consequences

- **Positive:** Works out-of-the-box in high-assurance enterprise apps enforcing `style-src 'none'` and `require-trusted-types-for 'script'`; 100% of `tests/security/xss-corpus/corpus.json` neutralized with `0` unexpected DOM sinks.
- **Trade-offs:** Rich `text/html` clipboard paste is intentionally deferred to Phase 10 (`ravz-interchange` hostile-safe Rust parser, user decision `A2`) rather than invoking browser `DOMParser` on untrusted clipboard HTML.
