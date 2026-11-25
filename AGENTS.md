# Ravz SDK — Agent & Contributor Engineering Rules

## 1. Core Architectural Laws

1. **Zero External Dependencies (`std` Only):**
   - Every crate in `crates/*` must depend **exclusively** on the Rust standard library (`std`) and inward sibling `crates/*` workspace crates.
   - Adding any external crate (`crates.io`, `git`, or system library) to `Cargo.toml` or `Cargo.lock` is strictly prohibited and blocked by `./tools/arch-check/verify-zero-deps.sh`.
2. **Strict Inward Dependency Direction (Part 1):**
   ```text
   crates/ravz-conformance (dev-only) ──► crates/ravz-editor ──► crates/ravz-doc ──► Rust std
   ```
   - `crates/ravz-doc` (modules: `richtext`, `model`, `schema`, `ordering`, `ops`, `kernel`, `invariants`, `serialize`, `migrate`) depends only on Rust `std`.
   - `crates/ravz-editor` (modules: `state`, `selection`, `commands`, `dispatch`, `input`, `clipboard`, `history`, `plugins`) depends only on `crates/ravz-doc` and Rust `std`.
   - `crates/ravz-conformance` is never a runtime dependency of `crates/ravz-doc` or `crates/ravz-editor`.
3. **Pure Deterministic Core Isolation:**
   - `#![forbid(unsafe_code)]` is mandatory in `crates/ravz-doc` and `crates/ravz-editor`.
   - Neither crate may import `std::time::SystemTime`, `std::time::Instant`, `std::fs`, `std::net`, `std::env`, `std::process`, or any UI/OS framework (`Instant` is permitted only inside `tests/perf/` harnesses and test code).
   - Non-test library code in `crates/ravz-doc` and `crates/ravz-editor` must never `.unwrap()`, `.expect()`, or `panic!()` on untrusted inputs.
4. **SDK Scope Boundary:**
   - Serialization is SDK-owned; persistence, databases, authentication, cloud/offline sync, workspaces, and multi-user collaboration are host-application concerns and strictly excluded.

## 2. Canonical Invariants

- **Single Containment Authority:** Normalized `HashMap<BlockId, Block>` where each child owns `parent_id: ParentId` and `position: PositionKey`; `children_by_parent` is strictly derived and deterministically rebuildable via `rebuild_indexes()`.
- **Stable Non-Reused Identity:** `BlockId(0)` and `DocumentId(0)` are reserved sentinels (`ID-ZERO-RESERVED`). Deleted block IDs are recorded and never reused within a document lifecycle (`ID-DUPLICATE-BLOCK`).
- **Fractional Ordering:** Base-62 ASCII (`0-9A-Za-z`) `PositionKey` (`<= 64` bytes) with `(PositionKey, BlockId)` tie-breaking and localized parent-scoped sibling rebalancing.
- **Unicode Coordinate Safety:** Canonical UTF-8 byte offsets inside Rust (`TXT-INVALID-UTF8-BOUNDARY`), explicit UTF-8 ↔ UTF-16 code-unit mapping (`TXT-INVALID-UTF16-OFFSET`), and pure-`std` extended grapheme cluster boundaries (`TXT-GRAPHEME-BOUNDARY`).
- **Hostile Input Safety:** Bounded JSON codec (`CodecLimits`) with iterative stack-based parsing (zero recursion over untrusted JSON depth) and strict URL scheme allowlisting (`TXT-UNSAFE-URL`).

## 3. Required Verification Gate

Before concluding any change, run:

```bash
make check
make bench
```

All checks (`zero-dep-audit`, `lint`, `architecture`, `test`, `conformance`, and `bench`) must pass with zero warnings.

## 4. Pull Request Descriptions

- Structure every PR description with these four sections:
  - **Summary**: Explain the high-level change in one or two short sentences. Focus on the behavior or feature rather than listing every edited file.
  - **Context**: Link the related issue, ticket, or bug report (if any), and clearly list **all the issues/problems** solved in this PR and the business/engineering goal behind them.
  - **Key Changes**: Use a short bulleted list showing **how each issue was solved and what changed** (major technical updates, new dependencies, or architectural trade-offs).
  - **How to Test**: Give reviewers clear, step-by-step instructions to run and verify the code locally or in a staging environment.
- Focus strictly on the **problems** and the **changes** that solved them.
- Do **not** list file paths, directory names, or commit hashes/messages in PR descriptions.

## 5. Branch naming conventions
      - feature/short-description    → new functionality
      - fix/issue-123-null-pointer   → bug fixes (reference issue number)
      - hotfix/critical-auth-bypass  → urgent production fixes
      - chore/update-dependencies    → maintenance tasks
      - docs/update-readme           → documentation only
      - refactor/extract-auth-module → code restructuring
      - test/add-unit-tests-for-auth → adding tests

## 6. Commit types
      - feat	New feature for the user
      - fix	Bug fix for the user
      - docs	Documentation only
      - style	Formatting, no logic change
      - refactor	Code restructure, no feature/fix
      - test	Adding or fixing tests
      - chore	Build process, dependencies
      - perf	Performance improvement
      - ci	CI/CD configuration
      - revert	Reverts a previous commit