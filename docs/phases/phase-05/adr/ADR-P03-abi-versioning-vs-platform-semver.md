# ADR-P03: Core `ffiAbiVersion` vs. Platform Package Semver Compatibility Guard

- **Status:** Accepted (Phase 05)
- **Context:** Native shared/static binaries (`libravz_ffi`) and TypeScript SDK layers (`dist/`) can become mismatched in host app native caches or partial updates.
- **Decision:** Separate `ffiAbiVersion` (`1`), `extensionAbiVersion` (`1`), `publicApiVersion` (`1`), and npm package semver (`0.1.0`) inside `package.json#ravzCompatibility`, verify all four in `verify-release-package.sh`, and assert `host.abiVersion() === 1` (`FFI-ABI-MISMATCH`) plus `host.extensionAbiVersion() === 1` (`API-VERSION-MISMATCH`) at `NativeBridgeClient` startup.
- **Consequences:** Stale native binaries fail loudly with explicit diagnostic error codes rather than corrupting memory or misparsing JSON deltas.
- **When to Revisit:** On coordinated `ffiAbiVersion = 2` breaking C-ABI upgrades.
