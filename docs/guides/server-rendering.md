# Server Rendering & Content-Security-Policy Guide

**Purpose:** Document SSR shell behavior, hydration guarantees, `"use client"` boundaries, preloading, and strict CSP configuration (`ADR-W06`, `ADR-K02`, `ADR-K06`).

## SSR Shell & Content Limitation

Because the Rust/WASM engine executes on the client, server rendering `<RavzEditor>` outputs a stable, accessible shell (`data-ravz-root="true"`, `data-ravz-theme`, `data-dir`, `aria-busy="true"`, loading fallback, and root portal container) without rendering document body HTML on the server. Search engine crawlers that do not execute client JavaScript will not index live editor content.

## Hydration Safety

Platform-dependent shortcut hints (`⌘` vs `Ctrl+`) resolve only after client mount (unless an explicit `platform` prop is passed), guaranteeing zero React hydration mismatch warnings.

## Strict Content-Security-Policy (`§16.2`)

Verified in Chromium `159.0.8154.6` and Firefox `159.0` with zero violations under:

```text
default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self' data: blob: https:; connect-src 'self'; object-src 'none'; base-uri 'none'; require-trusted-types-for 'script'
```
