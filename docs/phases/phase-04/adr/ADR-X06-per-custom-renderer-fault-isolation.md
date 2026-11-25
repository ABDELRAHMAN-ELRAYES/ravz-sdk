# ADR-X06: Per-Renderer `BlockErrorBoundary` & `RND-CUSTOM-RENDER-FAILED` Fault Isolation

- **Status:** Accepted (Phase 04)
- **Context:** External applications supply custom React Native components for custom blocks and custom inline nodes. A runtime throw inside one card must never crash the host screen or corrupt Rust core state.
- **Decision:** Wrap every custom block renderer and every custom inline node renderer in `BlockErrorBoundary` (emitting `RavzSdkError` with `RND-CUSTOM-RENDER-FAILED`), and expose pure `renderWithFaultIsolation` for deterministic host test verification.
- **Consequences:** Sibling blocks remain interactive and canonical document state remains intact even when a third-party renderer throws.
- **When to Revisit:** Never; fault isolation is permanent SDK defense-in-depth.
