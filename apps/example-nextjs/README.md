# `@ravz/example-nextjs`

Next.js App Router sample demonstrating:
- Server Component (`app/page.ts`) importing a `"use client"` client boundary (`app/editor-client.ts`) backed by `@ravz/react-kit`.
- Pure-CSS `theme="system"` (zero SSR theme flash) and stable `aria-busy` SSR shell.
- Strict Content-Security-Policy header (`next.config.mjs`) with `'wasm-unsafe-eval'` and `style-src 'self'`.

## Verification

```bash
tsc -p apps/example-nextjs/tsconfig.json --noEmit
```
