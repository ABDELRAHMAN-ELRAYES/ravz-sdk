# S09 — License and Distribution Model

- **Status:** Accepted (confirmed by user on 2026-11-26)
- **Date Verified:** 2026-11-26

## Context
An embeddable SDK requires a clear, enterprise-compatible license aligned with Rust ecosystem norms (`Cargo.toml` and `packages/*/package.json`).

## Decision
Dual-license Ravz SDK under **`Apache-2.0 OR MIT`** (`LICENSE` at repository root).

## Alternatives Considered
- Apache-2.0 only: omits MIT compatibility for some JS/Rust downstream consumers.
- MIT only: lacks explicit patent grant from Apache-2.0.
- Source-available / commercial: increases adoption friction for v1 open SDK distribution.

## Consequences
- Permissive embedding in both open-source and closed-source commercial host apps.
- No copyleft (GPL/LGPL/AGPL) dependencies permitted in core crates (`tools/arch-check/verify-zero-deps.sh`).

## When to Revisit
- Only if commercial licensing tiers are introduced for optional enterprise extensions outside the core SDK.
