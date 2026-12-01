# Phase 04 — Normative Runtime & Boundary Specification

**Authoritative Executable Contracts:**
- Protocol Spec & Naming Table: [boundary-protocol.md](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/contracts/protocol/boundary-protocol.md) · [naming-table.md](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/contracts/protocol/naming-table.md)
- JSON Schemas (`v1`): `contracts/schemas/v1/boundary/{negotiate,config,envelope,request,result,event,error}.schema.json`
- Registered Codes: [codes.json](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/contracts/errors/codes.json) (`BND-001`..`BND-020` + runtime codes)
- Conformance Vectors: `contracts/vectors/api/**` (`20` vectors) + `contracts/vectors/skeleton/*.json` (`4` vectors)

---

## 1. Narrow Carrier ABI & Handshake (`§6`, `§13.1`, `§14.1`)

Every binding exposes the exact same 5-method logical carrier over `ravz-api`:

| Operation | Input | Output | Key Invariants |
| --- | --- | --- | --- |
| `negotiate` | `HostHello` JSON (`supportedProtocols`, `contractBuildHash`, `hostPlatform`, `requestedCapabilities`) | `CoreHello` JSON (`selectedProtocol: "1.0"`, `contractBuildHash`, `sdkVersion`, `capabilities`, `limits`) | Rejects mismatched build hash with `BUILD_IDENTITY_MISMATCH`, incompatible protocol with `UNSUPPORTED_VERSION`, and unknown capability with `UNSUPPORTED_CAPABILITY` (`BND-015`). |
| `create` | `CreateConfig` JSON + optional `HostServices` (`geometry`, `notify`, `entropy`) | `{ handle, initialEvent }` (`epoch: "1", seq: "1", kind: "snapshot"`) | Enforces `maxEditorsPerProcess` (`64` default, `LIMIT_EXCEEDED`), rejects Phase 5 `extensions` seam with `UNSUPPORTED_CAPABILITY`, and allocates monotonic `HandleId >= 1` (`BND-006`). |
| `call` | `(handleId, BatchEnvelope JSON)` | `BatchResult` JSON (`results`, `events`, `slices`, `sliceFlags`, `replayed`, `envelopeError`) | Pre-validates `maxRequestBytes` (`16 MiB`), `maxPayloadDepth` (`32`), `maxRequestsPerBatch` (`256`), and NUL-free `batchId` (`BND-010`, `BND-016`). Deduplicates retried `batchId` via bounded LRU `BatchReplayCache`. |
| `drain` | `handleId` | `{ events: BoundaryEvent[] }` | Drains bounded pending queue (`maxPendingEvents = 256`, `maxPendingEventBytes = 8 MiB`), emitting `resync_required` on overflow (`BND-005`). |
| `dispose` | `handleId` | `{ disposed: true }` / `void` | Idempotent (`BND-006`); drops `EditorSlot` state immediately (or on callback exit if `in_callback`) with zero retained tombstones (`BND-020`). |

---

## 2. Batch Execution, Atomic `group` Rollback & Failure Policies (`§7.4`, `BND-002`, `BND-009`)

```mermaid
flowchart TD
    Env["BatchEnvelope (batchId, onError: stop | continue, requests[])"] --> Replay{"batchId in ReplayCache?"}
    Replay -->|"Yes"| Cached["Return cached BatchResult (replayed: true)"]
    Replay -->|"No"| PreSnap["Refresh RecoveryCache canonical JSON; iterate requests[0..N]"]
    PreSnap --> Step["Execute request[i]"]
    Step --> Group{"kind == group?"}
    Group -->|"Yes"| Ckpt["Capture EditorCheckpoint (doc + selection + history + composition + render epoch)"]
    Ckpt --> SubLoop["Run sub-requests sequentially"]
    SubLoop --> SubFail{"Any sub-request rejected/errored?"}
    SubFail -->|"Yes"| Restore["Restore EditorCheckpoint + rebuild RenderSession reset (0 partial state, BND-009)"]
    SubFail -->|"No"| CommitGroup["Commit combined PatchOps & SliceFlags"]
    Group -->|"No"| Single["Execute single command / intent / query / load / export"]
    Restore & CommitGroup & Single --> Policy{"Failed && onError == stop?"}
    Policy -->|"Yes"| SkipRest["Mark remaining requests[i+1..N] as status: skipped"]
    Policy -->|"No"| Next["Continue to request[i+1]"]
```

---

## 3. Coordinate Units, Wire Scalars & Host Service Validation (`§6.4`, `§9`)

1. **Lossless Scalars (`BND-013`, `BND-014`):**
   - `HandleId`, `BlockId`, `epoch`, `seq`, `revision`, `seed`, and `timestampMs` serialize as unsigned ASCII decimal strings.
   - Floats (`NaN`, `Infinity`, fractional numbers) are forbidden everywhere on the boundary; `ravz-render` geometry uses `Q26.6` `FixedPx(i32)`.
2. **Offset Conversion (`BND-012`):**
   - `WirePosition` carries `{ blockId, offset: { unit: "utf8" | "utf16" | "scalar", value } }`.
   - `convert_wire_offset_to_utf8` validates bounds and surrogate/codepoint alignment against the target block before mutating `EditorEngine`.
3. **Host Services (`BND-007`, `BND-011`, `BND-019`):**
   - `HostGeometryService::resolve_caret_move` executes with `EditorSlot`'s `Mutex` released and `in_callback = true`.
   - Stale `answer.epoch != active_epoch` falls back to logical caret movement; invalid `targetBlockId` or non-UTF-8-boundary `targetUtf8Offset` returns `HOST_CALLBACK_FAILED` without mutating selection.

---

## 4. Boundary Invariant Catalog (`BND-001`..`BND-020`)

Every `BND-*` code is registered in [codes.json](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/contracts/errors/codes.json) and rendered into [docs/invariants.md](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/docs/invariants.md):

- **`BND-001`–`BND-002`:** Single facade ownership (`ravz-api`) & ordered batch result cardinality (`results.len() == requests.len()`).
- **`BND-003`–`BND-005`:** Gapless `(epoch, seq)` ordering, `snapshot` + `patch` == `query_snapshot` stream equivalence, and bounded backpressure coalescing / `RESYNC_REQUIRED`.
- **`BND-006`–`BND-008`:** Generational non-reused `HandleId`, zero locks held during host callbacks, and immediate `REENTRANT_CALL` on same-editor reentrancy.
- **`BND-009`–`BND-011`:** Zero state mutation on rejected/cancelled/`group`-failed requests, strict inbound validation, and universal panic/foreign-exception containment (`INTERNAL_PANIC` / `HOST_CALLBACK_FAILED`).
- **`BND-012`–`BND-016`:** Explicit offset units, float-free wire payloads, decimal-string `64`/`128`-bit IDs, protocol/build-hash negotiation, and pre-allocation `BoundaryLimits` enforcement.
- **`BND-017`–`BND-020`:** Cross-binding vector parity (Rust == WASM == Native C-ABI), `1` crossing per user gesture, untrusted callback return validation, and zero-leak `dispose()` plateau.
