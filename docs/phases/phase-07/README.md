# Phase 7 — Complete Editor (`<RavzEditor>`) and Styled Kit (`@ravz/react-kit`)

**Purpose:** Index of Complete Editor and Styled Kit deliverables, architecture decisions (`K01`–`K09`), packages, tooling, verification suites, and guides.

## Packages & Contracts Delivered

- `@ravz/tokens` (`packages/tokens/`, `contracts/tokens/tokens.json`, `tools/tokens-gen/`, `tools/contrast-check/`) — Three-layer design tokens, 6 modes (`light`, `dark`, `high-contrast`, `high-contrast-light`, `elegant`, `elegant-dark`) + `system` / `elegant-system` + `forced-colors`, automated WCAG 2.2 AA & 7:1 high-contrast verification (`126/126` pairing×mode checks).
- `@ravz/icons` (`packages/icons/`, `contracts/icons/manifest.json`, `tools/icons-gen/`) — 58 license-audited internal SVGs, hostile-SVG rejection validator, tree-shakeable React components, and neutral geometry intermediate (`packages/icons/geometry/icons-geometry.json`).
- `@ravz/react-kit` (`packages/react-kit/`, `tools/styling-docs/`, `contracts/api/styling-contract.snapshot.json`) — Layered, root-scoped stylesheet (`@layer ravz.tokens, ravz.base, ravz.content, ravz.chrome`, `32` named parts, `134` tokens), pure toolbar resolver (`resolveToolbar`), i18n dictionary + pseudo-locale + Arabic RTL fixture, `ThemeProvider`, `IconProvider`, styled controls, editable `PageTitle`, `SlashMenu`, `BlockHandle` + searchable `BlockMenu`, `KitSelectionToolbar`, `LinkPopover`, `ImageDialog`, `TableInsertDialog`, experimental `OutlinePanel` / `InsertPanel`, and block-first `<RavzEditor>`.
- Samples: runnable Vite end-user editor app (`apps/example-react-complete`) and Next.js SSR sample (`apps/example-nextjs`), plus `.github/workflows/docs-examples.yml`.

## Reading Order

1. [adr/README.md](adr/README.md) — Index of ADRs `K01`–`K09`.
2. [audit-and-alignment.md](audit-and-alignment.md) — Repository audit, Layer 1 gap analysis, and confirmed product decisions.
3. [specification.md](specification.md) — Normative Complete Editor contract, props/handle/lifecycle tables, and Layer 1 additions.
4. [operations-and-testing.md](operations-and-testing.md) — How to run every suite, update baselines, and execute manual AT/device protocols.
5. [verification-report.md](verification-report.md) — Exact executed commands, measured outputs, and honest verification status.
