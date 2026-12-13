# Getting Started with Ravz for React

**Purpose:** Install and mount `<RavzEditor>` in Vite and Next.js App Router applications.

## Installation

Install `@ravz/react-kit` alongside its peer dependencies (`@ravz/react`, `react`, `react-dom`) and import the prebuilt layered stylesheet once at your app entry:

```ts
import '@ravz/react-kit/styles.css';
import { RavzEditor, preloadRavz } from '@ravz/react-kit';
```

## Vite Quick Start

See the compiling sample in `apps/example-react-complete/src/main.ts`. Call `preloadRavz()` early to start WASM compilation before `<RavzEditor>` mounts.

## Next.js App Router

See `apps/example-nextjs/app/page.ts`, `apps/example-nextjs/app/editor-client.ts`, and `apps/example-nextjs/next.config.mjs`. `@ravz/react-kit` preserves `"use client"` on its entry point, renders a hydration-safe SSR shell, and works under a strict Content-Security-Policy with `style-src 'self'` and `script-src 'self' 'wasm-unsafe-eval'`.
