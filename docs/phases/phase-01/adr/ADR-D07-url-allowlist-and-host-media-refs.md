# ADR-D07: URL Scheme Allowlist & Host-Owned Media Metadata

- **Status:** Accepted
- **Date:** 2026-11-01
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 01 — `crates/ravz-doc/src/richtext/url.rs`, `crates/ravz-doc/src/model/block.rs`

## Context

`Mark::Link { href, title }` and media blocks (`core.image`, `core.file`) carry external URIs that platform adapters render into DOM `<a>`/`<img>` tags, WebViews, or mobile OS intents. If scriptable or inline-payload schemes (`javascript:`, `vbscript:`, `data:text/html`) or ASCII control characters enter canonical document state, every downstream host product inherits an XSS or intent-injection vulnerability. Meanwhile, Ravz SDK must never embed raw binary blobs or own media storage (`SYS-ADR-002`).

## Decision

1. **Strict URL Scheme Allowlist (`TXT-UNSAFE-URL`):** `validate_url` enforces non-empty strings `<= MAX_URL_BYTES` (`4,096` bytes), forbids ASCII control bytes (`0x00..=0x1F`, `0x7F`), and permits only `https:`, `http:`, `mailto:`, `tel:`, and explicit relative references (`/`, `./`, `../`, `#`, `?`). All other schemes (`javascript:`, `vbscript:`, `data:`, `file:`) are unconditionally rejected at construction and JSON decode.
2. **Host-Owned Media References:** `core.image` and `core.file` require either an opaque host-managed `asset_id` or a validated `uri` (`MediaRef`), storing metadata (`alt`, `width`, `height`, `file_name`, `byte_size`, `mime`) without storing binary file payloads in the document.

## Alternatives Considered

- **Denylist of dangerous schemes (`javascript:`, `data:`):** Rejected because denylists miss obfuscated or platform-specific schemes (`vbscript:`, `blob:`, `file:`, mixed-case/whitespace tricks).
- **Render-time sanitization only (trusting canonical state):** Rejected because every platform adapter (Web, React Native, iOS, Android, Flutter) would have to duplicate security logic and risk drift.
- **Embedding base64 binary assets in document JSON:** Rejected because it violates `SYS-ADR-002` and blows past `CodecLimits::max_payload_bytes`.

## Consequences

- **Positive:** Blocks scriptable URI injection at the single canonical engine boundary across all platforms; keeps document envelopes lightweight and storage-agnostic.
- **Negative:** Host applications needing custom mobile deep-link schemes (e.g., `myapp://`) must opt in explicitly via `validate_url_with_schemes` once exposed in Phase 4 configuration.
- **Trade-offs:** Strict allowlist prioritizes defense-in-depth over permissive URI acceptance.

## When to Revisit

If host applications require configurable custom deep-link URI schemes on `EditorConfig` in Phase 4+.

## Related Decisions & Docs

- [SYS-ADR-002](../../../adr/SYS-ADR-002-sdk-scope-excludes-persistence-auth-sync.md)
- [ADR-D04: BlockRegistry & Built-Ins](ADR-D04-capability-block-registry-and-builtins.md)
- [Phase 01 Specification](../specification.md)
