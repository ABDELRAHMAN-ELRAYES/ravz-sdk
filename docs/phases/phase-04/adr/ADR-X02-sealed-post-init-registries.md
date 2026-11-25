# ADR-X02: Sealed Post-Initialization Schema & Renderer Registries

- **Status:** Accepted (Phase 04)
- **Context:** Mutating `BlockRegistry`, `ExtensionRegistry`, `BlockRendererRegistry`, or `InlineRendererRegistry` mid-session invalidates cached transactions, undo inverse entries, and mounted React component assumptions.
- **Decision:** `EditorEngine::new`, `new_with_extensions`, and `new_with_manifest` seal both `BlockRegistry` and `ExtensionRegistry` before returning; subsequent `register_extension` calls fail deterministically with `EXT-REG-SEALED`. Likewise `createEditor()` clones caller registries and seals its internal copies (`API-REGISTRY-SEALED`).
- **Consequences:** Schema invariants remain immutable across an editor handle's entire lifetime and undo/redo history never encounters retroactively unregistered types.
- **When to Revisit:** Never during a single `EditorEngine` handle lifecycle; schema changes intentionally construct a new editor handle.
