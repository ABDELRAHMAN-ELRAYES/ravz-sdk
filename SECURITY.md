# Security Policy

## Scope
Ravz SDK parses untrusted document JSON, rich-text payloads, URLs, and cross-FFI extension manifests inside host applications.

## Reporting a Vulnerability
Do **not** open a public GitHub issue for suspected security vulnerabilities.

- Contact: `<SECURITY_CONTACT_PLACEHOLDER>` (replace with monitored security alias before public release; full disclosure SLA completed in Phase 11).
- Include: affected component, reproduction input or conformance vector, and impact assessment.

## Boundary Guarantees
- Iterative bounded JSON parsing (`CodecLimits`, zero call-stack recursion over untrusted depth).
- Strict URL scheme allowlist (`TXT-UNSAFE-URL`).
- Panic fences (`catch_unwind`) at every `extern "C"` FFI boundary.
