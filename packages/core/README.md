# `@ravz/core` (Experimental Phase 4 Runtime)

Purpose: Framework-free TypeScript wrapper over `@ravz/wasm` providing typed commands, typed `RavzError` mapping, deterministic disposal, and selector-based external-store subscriptions (`Phase 4 §13.4–§13.7`).

**Stability Statement:** All exports in `@ravz/core` are currently tiered **`experimental`** (or `internal`) until the Phase 5 public API freeze. Contains zero React or DOM dependencies and is safe to import in SSR and bare Node.js ESM environments.
