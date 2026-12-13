# Phase 7 Operations and Testing Guide

**Purpose:** Document exact commands to run token, contrast, icon, styling, unit/type, integration (React 18 & 19), real-browser Playwright + `axe-core` + strict CSP, visual baseline, and bundle/tree-shaking verification suites.

## Automated Commands

```bash
# Tokens, contrast (WCAG 2.2 AA & 7:1 HC), icons, and styling contract
node tools/tokens-gen/generate.mjs --check
node tools/tokens-gen/test-tokens-gen.mjs
node tools/contrast-check/verify-contrast.mjs
node tools/icons-gen/generate.mjs --check
node tools/icons-gen/test-icons-gen.mjs
node tools/styling-docs/generate.mjs --check

# Architecture & @ravz/react-kit import-boundary enforcement (+ failing fixtures)
node tools/arch-check/verify-phase0-rules.mjs
node tools/arch-check/test-enforcement.mjs

# Pure resolver, SSR, real-WASM parity (React 19 & React 18), and bundle/tree-shaking
node --import ./tests/conformance/support/register-ts-resolve.mjs --test \
  packages/react-kit/tests/toolbar-resolver.test.mjs \
  packages/react-kit/tests/ravz-editor-integration.test.mjs
RAVZ_TEST_REACT_VERSION=18 node --import ./tests/conformance/support/register-ts-resolve.mjs --test \
  packages/react-kit/tests/ravz-editor-integration.test.mjs
node tests/perf/harness/react-web/bench_react_kit_bundle.mjs

# Real-browser Playwright E2E + strict CSP + Trusted Types + axe-core + visual baselines (Chromium & Firefox)
node tests/e2e/web/run-react-kit-browser.mjs

# Full workspace gate
make check
make bench
```

## Visual Baseline Review Policy (`§18.4`)

Visual baselines under `tests/visual/baselines/` are NEVER auto-accepted during regular test runs. Only pass `--update-baselines` after human visual inspection of the generated PNG diffs, and record the reason in the commit/PR note.
