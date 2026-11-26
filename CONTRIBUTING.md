# Contributing to Ravz SDK

## Architectural Rules
- Follow [AGENTS.md](AGENTS.md): core crates depend exclusively on Rust `std` and inward workspace crates (`#![forbid(unsafe_code)]`).
- Never hand-edit generated files (marked with `@generated`); regenerate via the owning tool and commit the regenerated output.
- Spike code under `spikes/` is throwaway evidence and must never be imported by `crates/`, `bindings/`, or `packages/`.

## Branch & Commit Conventions
- Branches: `feature/<desc>`, `fix/issue-<n>-<desc>`, `docs/<desc>`, `chore/<desc>`, `refactor/<desc>`, `test/<desc>`.
- Commits: Conventional Commits (`feat`, `fix`, `docs`, `style`, `refactor`, `test`, `chore`, `perf`, `ci`, `revert`).

## Required Local Verification
```bash
make phase0-check
make check
make bench
```
