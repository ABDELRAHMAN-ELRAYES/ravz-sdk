# `@ravz/icons`

Internal, license-audited (`ISC`, Lucide), tree-shakeable React icon components and neutral SVG geometry intermediate for Ravz SDK (`ADR-K03`).

- `svg/` — validated `24×24` `currentColor` source SVGs.
- `src/` — generated React icon components (`sideEffects: false`, `/*#__PURE__*/`, per-icon subpath exports `./icons/*`).
- `geometry/icons-geometry.json` — neutral path-data intermediate consumed by future native generators (Phases 8–9).
