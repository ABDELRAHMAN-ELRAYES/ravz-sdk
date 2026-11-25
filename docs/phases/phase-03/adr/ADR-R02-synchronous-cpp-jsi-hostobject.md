# ADR-R02: Synchronous C++ JSI `HostObject` Over Async Bridge

- **Status:** Accepted (Phase 03)
- **Context:** Asynchronous React Native legacy bridge queues introduce frame jitter and stale-cursor races when rapid typing interacts with programmatic `selection` or structural `SplitBlock` updates.
- **Decision:** Expose synchronous `RavzModuleHostObject` / `RavzEditorHostObject` via New Architecture C++ JSI (`TurboModuleSpec.h`), returning compact deltas inline on the JS thread within the same frame (`0.016–0.024 ms` p95 measured on host N-API).
- **Consequences:** Eliminates async race conditions between keystrokes, cursor coordinates, and store reconciliation; deterministic `destroy()` guards prevent stale pointer dereferences (`JSI-HANDLE-DESTROYED`).
- **When to Revisit:** Never on New Architecture React Native (`>= 0.74`).
