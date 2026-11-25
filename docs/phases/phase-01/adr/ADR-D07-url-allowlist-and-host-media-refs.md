# ADR-D07: URL Scheme Allowlist & Host-Owned Media Metadata

- **Status:** Accepted
- **Phase:** Phase 01 (`crates/ravz-doc/src/richtext/src/url.rs`, `crates/ravz-doc/src/block.rs`)

## Context

Links and media blocks (`core.image`, `core.file`) accept external URIs that platform renderers may open in native browsers, WebViews, or intents—creating XSS/injection vectors if schemes like `javascript:`, `vbscript:`, or `data:text/html` enter canonical state.

## Decision

Validate all link `href`s and `MediaRef.uri`s against a strict allowlist (`https`, `http`, `mailto`, `tel`, plus explicit relative paths `/`, `./`, `../`, `#`, `?`), rejecting control bytes and scriptable/data schemes with `TXT-UNSAFE-URL`. Host-managed binary assets are referenced via opaque `asset_id` strings.

## Consequences

- **Positive:** Blocks scriptable URI injection before data can enter `RichText` or `Document` state.
- **Negative:** Host apps with custom deep-link schemes must use `validate_url_with_schemes` when custom scheme configuration is exposed in Part 4.

## When to Revisit

In Part 4 if host applications require registering custom deep-link URI schemes on `EditorConfig`.
