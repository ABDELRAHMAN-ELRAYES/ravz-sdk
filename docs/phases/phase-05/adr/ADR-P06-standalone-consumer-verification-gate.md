# ADR-P06: Mandatory Isolated `.tgz` Standalone Consumer Verification Gate

- **Status:** Accepted (Phase 05)
- **Context:** Monorepo integration tests resolve TypeScript sources and build outputs directly inside the repo tree (`../../packages/react-native`), masking broken `files` whitelists, missing `.js` ESM extensions, leaked `workspace:*` references, and missing packaged C headers.
- **Decision:** Require `tools/release/verify-standalone-consumer.sh` (`make release-dry-run` and `.github/workflows/release.yml`) to pack the tarball via `npm pack`, install it offline into a temporary directory outside the repo (`/tmp/ravz-standalone-consumer-*`), audit zero monorepo path escapes, compile C++17 JSI directly against `node_modules/@ravz/react-native/cpp`, typecheck a strict consumer TS file, and run Node ESM end-to-end execution.
- **Consequences:** Packaging regressions are caught prior to npm publish rather than by external consumers like Tally.
- **When to Revisit:** Never; standalone consumer verification is a permanent release gate.
