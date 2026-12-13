# S06 — Version Vocabulary and Contract Compatibility Rules

- **Status:** Accepted
- **Date Verified:** 2026-11-26

## Context
Multiple independent counters evolve at different rates across an editor SDK. Ambiguous "version" references cause silent wire mismatches.

## Decision
Standardize six distinct terms across `contracts/README.md`, `contracts/versions.json`, code, and docs:
1. **Contract version** (`contracts/`): schema/vector/token/error-registry format version.
2. **Document schema version** (`crates/ravz-doc`): persisted canonical document JSON version.
3. **Protocol version** (`bindings/ffi`): `ffiAbiVersion` / `extensionAbiVersion` wire compatibility version.
4. **SDK version** (release process): semver of published platform packages.
5. **Local revision** (`crates/ravz-editor`): monotonic per-instance edit counter.
6. **Storage version** (host app): backend concurrency token (out of SDK scope).

## Compatibility Rules
- Additive fields, new error codes, new tokens, and new vectors are non-breaking.
- Removing/renaming codes or changing wire semantics requires a major version increment and ADR.

## When to Revisit
- When introducing Document Schema v2 or binary wire protocol v2.
