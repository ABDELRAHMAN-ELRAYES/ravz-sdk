# Phase 06 — Operations, Browser Testing & Diagnostics Runbook

---

## 1. Local Verification Commands

```bash
# 1. Full workspace gate (contracts, snapshots, zero-deps, Rust lint/test/ASAN, Node + React 18 & 19 web tests, release checks)
make check

# 2. Phase 3 render conformance vectors executed through live browser DomRenderer (Chromium + Firefox)
PLAYWRIGHT_SKIP_VALIDATE_HOST_REQUIREMENTS=1 node tests/conformance/web/run-render-vectors-dom.mjs

# 3. Real-browser Playwright E2E, ShadowRoot, iframe, fast-check oracle, XSS corpus, SSR hydrateRoot & axe-core (Normal + Strict CSP/Trusted Types)
PLAYWRIGHT_SKIP_VALIDATE_HOST_REQUIREMENTS=1 node --import ./tests/conformance/support/register-ts-resolve.mjs tests/e2e/web/run-browser-suites.mjs

# 4. Core/FFI/RN/WASM benchmarks + real-browser DOM & ADR-R03 virtualization gate baseline
make bench
PLAYWRIGHT_SKIP_VALIDATE_HOST_REQUIREMENTS=1 node tests/perf/harness/react-web/bench_browser_dom_and_gate.mjs
```

---

## 2. Diagnostic Playbook (`onDiagnostic` / `useDiagnostics()`)

| Diagnostic Code | Meaning | Recommended Host Action |
| --- | --- | --- |
| `WEB-003` | Third-party script or browser extension mutated surface DOM; repaired from engine | Inspect browser extensions (grammar/translation injectors); ensure `platformAssist.translate` remains `false` (default). |
| `WEB-013` | Browser emitted an unrecognized `beforeinput.inputType`; canceled safely | Log `detail` in telemetry to evaluate adding explicit intent mapping in a future release. |
| `WEB-014` | `> 12` foreign DOM repairs within `1,000 ms`; `ForeignMutationGuard` tripped circuit breaker | Hostile script or incompatible page observer is fighting the surface; remount surface or isolate inside Shadow DOM / `iframe`. |
| `RCT-003` | `useEditorState(selector)` returned new object references on identical `CoreSnapshot` | Pass `shallowEqual` as second argument to `useEditorState(selector, shallowEqual)` or memoize derived projection. |
| `RCT-004` | `createOptions.extensions` array changed after `<RavzProvider>` mounted | Change `<RavzProvider key={schemaHash}>` when reconfiguring document schema extensions. |
| `RCT-006` | Missing `accessibleName` or custom React island threw during render | Supply non-empty `accessibleName`; inspect `IslandErrorBoundary` stack for the faulting custom island component. |

---

## 3. Manual Protocols Requiring Physical OS / Assistive Tech

- **Real OS Input Methods (Japanese Kotoeri, Chinese Pinyin, Korean Hangul, macOS Dead Keys, iOS QuickType, Android Gboard):** [tests/input-matrix/manual-ime-protocol.md](../../../tests/input-matrix/manual-ime-protocol.md) (`protocol delivered, not executed`).
- **Live Screen Readers (VoiceOver, NVDA, JAWS):** [tests/a11y/screen-reader-protocols.md](../../../tests/a11y/screen-reader-protocols.md) (`protocol delivered, not executed`).
