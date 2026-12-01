# Ravz SDK Phase 04 — Cross-Language Naming & Ergonomics Table (`§16.3`, `ADR-B01`)

Single authoritative mapping from canonical protocol concepts to Rust (`ravz-api`), TypeScript (`@ravz/core`), Swift (`RavzCore`), Kotlin (`dev.ravz.core`), and Dart (`ravz_core_types`).

| Concept | Protocol Wire (`JSON`) | Rust (`ravz-api`) | TypeScript (`@ravz/core`) | Swift (`RavzCore`) | Kotlin (`dev.ravz.core`) | Dart (`ravz_core_types`) |
| --- | --- | --- | --- | --- | --- | --- |
| Negotiate handshake | `host_hello` / `core_hello` | `negotiate(&HostHello)` | `negotiate(hello)` | `RavzRuntime.negotiate(_:)` | `RavzRuntime.negotiate(...)` | `HostHello` / `CoreHello` |
| Editor handle | `handle` (`"<u64>"`) | `EditorHandle` / `HandleId` | `RavzCoreEditor` | `RavzEditor` | `RavzEditor` | `EditorHandleId` |
| Create editor | `CreateConfig` | `Runtime::create` | `createEditor(config)` | `RavzEditor.create(config:)` | `RavzEditor.create(config)` | `CreateConfig` |
| Dispose editor | `dispose` | `Runtime::dispose` | `editor.dispose()` / `[Symbol.dispose]()` | `editor.close()` (+ `deinit`) | `editor.close()` (`AutoCloseable`) | `DisposeRequest` |
| Batched call | `BatchEnvelope` -> `BatchResult` | `Runtime::call` | `editor.callBatch(batch)` | `editor.call(batch:)` | `editor.call(batch)` | `BatchEnvelope` / `BatchResult` |
| Single command | `kind: "command"` | `ProtocolRequest::Command` | `editor.dispatch(cmd)` | `editor.dispatch(_:)` | `editor.dispatch(cmd)` | `CommandRequest` |
| Single input intent | `kind: "intent"` | `ProtocolRequest::Intent` | `editor.dispatchIntent(intent)` | `editor.dispatchIntent(_:)` | `editor.dispatchIntent(intent)` | `IntentRequest` |
| Atomic group | `kind: "group"` | `ProtocolRequest::Group` | `editor.transaction(reqs)` | `editor.transaction(_:)` | `editor.transaction(reqs)` | `GroupRequest` |
| Load / replace / export | `load_document` / `replace_document` / `export_document` | `LoadDocument` / `ReplaceDocument` / `ExportDocument` | `loadDocument` / `replaceDocument` / `exportDocument` | `loadDocument` / `replaceDocument` / `exportDocument` | `loadDocument` / `replaceDocument` / `exportDocument` | `LoadDocumentRequest` / `ExportDocumentResult` |
| Snapshot resync | `query_snapshot` | `ProtocolRequest::QuerySnapshot` | `editor.resyncSnapshot()` | `editor.querySnapshot()` | `editor.querySnapshot()` | `QuerySnapshotRequest` |
| Drain pending events | `drain` | `Runtime::drain` | `editor.drain()` | `editor.drain()` | `editor.drain()` | `BoundaryEvent` |
| Cooperative cancel | `cancel` | `CancellationToken::cancel` | `token.cancel()` | `token.cancel()` | `token.cancel()` | `CancelRequest` |
| Error representation | `BoundaryError` (`code`, `errorClass`, `context`) | `ApiError` | `RavzError extends Error` | `RavzError: Error` | `RavzException: RuntimeException` | `RavzBoundaryException` |
| External store | `slices` + `sliceFlags` | `StateSlices` + `SliceFlags` | `editor.store` (`subscribe`, `select`, `getSnapshot`) | Listener hook (`Phase 8 Combine/AsyncSequence`) | Listener hook (`Phase 8 Flow`) | `StateSlices` |
