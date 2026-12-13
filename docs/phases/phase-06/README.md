# Phase 06 — Web DOM Adapter (`@ravz/web`) & Layer 1 Headless React Primitives (`@ravz/react`)

> **Status:** **Implemented** (`Gate G6-B` candidate). Real-browser verified in headless Chromium `159.0.8154.6` and Firefox `159.0` (both normal and strict CSP + enforced Trusted Types) and across React `18.3.1` & `19.2.0`. Playwright WPE WebKit `27.2` on Manjaro host (`libicudata.so.74`), physical mobile soft keyboards, real OS IMEs, and live screen-reader speech remain honestly labeled (`blocked` / `protocol delivered, not executed`).

---

## 1. Deliverables Summary

| Deliverable | Path | Status |
| --- | --- | --- |
| **Pre-Registered Browser Spike** | [spikes/web-editing-surface/](../../spikes/web-editing-surface/README.md) | Executed (`Chromium 159` & `Firefox 159`) |
| **Platform-Neutral Adapter Contract** | [docs/architecture/adapter-contract.md](../architecture/adapter-contract.md) | Implemented |
| **Platform-Neutral Headless Component Contract** | [docs/architecture/headless-components.md](../architecture/headless-components.md) | Implemented |
| **Framework-Free Web DOM Adapter (`@ravz/web`)** | [packages/web/](../../packages/web/README.md) | Implemented (`42` stable, `2` experimental exports; `42.4 KiB` gzipped) |
| **Layer 1 Headless React Package (`@ravz/react`)** | [packages/react/](../../packages/react/README.md) | Implemented (`43` stable, `36` experimental exports; `22.6 KiB` gzipped; `0` CSS) |
| **Private Verification Harness (`@ravz/testing`)** | `packages/testing/` | Implemented (`ResourceLedger`, canonical DOM serializer, XSS scanner, fake storage, composition sim) |
| **Proof Applications** | `apps/example-react-composable/`, `apps/playground-web/` | Implemented & E2E verified (`0` `axe-core` violations) |
| **ADRs `W01`–`W12` & `S07` Update** | [docs/adr/README.md](../adr/README.md) | Completed (`12/12` `W*` ADRs + `S07` promoted to `Accepted`) |
| **Composable Developer Guide** | [docs/guides/composable-editor.md](../guides/composable-editor.md) | Implemented & snippet-verified |

---

## 2. Document Index

- [adr/README.md](adr/README.md) — Index of ADRs `W01`–`W12` in [docs/adr/web/](../adr/web/).
- [audit-and-alignment.md](audit-and-alignment.md) — Sub-phase `6.0` repository audit, findings `M1`–`M8`, and confirmed user decisions `A1`–`A6`.
- [specification.md](specification.md) — Technical specification of `@ravz/web` and `@ravz/react` contracts, error codes, and invariants.
- [operations-and-testing.md](operations-and-testing.md) — Browser matrix, CSP/Trusted Types harness, manual IME & screen-reader protocols, diagnostics runbook, and `ADR-R03` benchmark gate.
- [verification-report.md](verification-report.md) — Executed verification gates, real bugs caught and fixed, bundle/latency tables, and findings handed forward to Phases 7–10.
