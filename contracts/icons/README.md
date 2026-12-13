# Ravz Icon Contract (`contracts/icons/`)

**Purpose:** Define the canonical internal icon manifest (`contracts/icons/manifest.json`), provenance, license (`ISC`, Lucide), RTL mirroring policy, and SVG safety rules consumed by `tools/icons-gen` (`ADR-K03`).

## Visual & Security Rules

- **Grid:** `24×24` (`viewBox="0 0 24 24"`), `stroke-width="2"`, `stroke="currentColor"`, `fill="none"`, `stroke-linecap="round"`, `stroke-linejoin="round"`.
- **Hostile-SVG Rejection:** `tools/icons-gen/generate.mjs` rejects `<script>`, `<style>`, `<foreignObject>`, `<text>`, `<image>`, `<use>`, event-handler attributes (`on*`), `javascript:` / `data:` / `http:` / `https:` URLs, inline `style=`, and hardcoded colors.
- **Generated Outputs:**
  - Tree-shakeable React components (`packages/icons/src/icons/*.ts` + `packages/icons/src/index.ts`).
  - Neutral geometry intermediate (`packages/icons/geometry/icons-geometry.json`) for Phase 8 & 9 native generators.

## Verification

```bash
node tools/icons-gen/generate.mjs
node tools/icons-gen/generate.mjs --check
node tools/icons-gen/test-icons-gen.mjs
```
