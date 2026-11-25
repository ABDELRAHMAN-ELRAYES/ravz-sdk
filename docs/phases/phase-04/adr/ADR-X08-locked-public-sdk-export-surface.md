# ADR-X08: Locked Public SDK Entrypoint & Encapsulated Internals

- **Status:** Accepted (Phase 04)
- **Context:** Part 3 temporarily exported internal `EditorStore`, React store hooks (`useBlock*`), `EditorInputAdapter`, `ClipboardController`, and `GeometryRegistry` from `packages/react-native/src/index.ts`. Exposing internal stores and raw adapters couples consuming apps to internal representation details.
- **Decision:** Lock `packages/react-native/src/index.ts` strictly to stabilized public APIs (`API-001`, documented with TSDoc `API-002`), move internal plumbing access onto a non-exported Symbol helper (`src/public/internalAccess.ts`), enable `exactOptionalPropertyTypes: true`, and enforce export-leak prevention automatically inside `./tools/arch-check/verify-architecture.sh`.
- **Consequences:** Consuming apps compile cleanly against a narrow, versioned TypeScript contract (`publicApiVersion = 1`) without visibility into raw JSI handles or internal subscriber buckets.
- **When to Revisit:** Never without a coordinated `publicApiVersion` major bump.
