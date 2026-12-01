# Ravz SDK Phase 04 — Canonical Boundary Protocol Specification (`v1.0`)

Language-neutral runtime protocol carried identically by `ravz-api` (Rust), `ravz-wasm` (`@ravz/wasm` / `@ravz/core`), and `ravz-uniffi` (`RavzCore` Swift / `ravz-core` Kotlin / Dart types).

---

## 1. Narrow Carrier Entry Points (`H-A1`, `ADR-B01`)

Every binding exposes the same narrow, logic-free carrier surface:

```text
negotiate(host_hello)                -> core_hello | error
create(config, services)             -> handle | error
call(handle, batch_envelope)         -> batch_result
drain(handle)                        -> events_result
dispose(handle)                      -> ok                    # idempotent
cancel(handle, token_id)             -> ok                    # cooperative cancellation
```

Bindings perform marshaling, handle plumbing, and host-callback exception catching only; **zero editing, diffing, or validation logic lives in any binding** (`§3.2` Rule 3).

---

## 2. Protocol Versioning & Negotiation (`§6.6`, `ADR-B10`, `BND-015`)

- **Protocol Version (`protocolVersion: "1.0"`):** Owned by `ravz-api` (`contracts/versions.json`), distinct from `contractVersion` (`1`), `documentSchemaVersion` (`1`), `sdkVersion` (`0.1.0`), and `revision` (per-editor edit counter).
- **Negotiation Before Create (`BND-015`):** The host sends `HostHello` (`supportedProtocols`, `contractBuildHash`, `hostPlatform`, `requestedCapabilities`).
  - If no `supportedProtocols` entry shares major `1` and minor `<= 0` with `"1.0"`, `negotiate` fails with `UNSUPPORTED_VERSION` and creates nothing.
  - If `contractBuildHash` mismatches the core's compiled contract build hash, `negotiate` fails with `BUILD_IDENTITY_MISMATCH`.
  - If `requestedCapabilities` requests an undeclared capability (e.g., `"extensions.v1"` before Phase 5 or `"testing.fault_inject"` on a release build), `negotiate` fails with `UNSUPPORTED_CAPABILITY`.
- **Forward Compatibility (`BND-013`):** Core-emitted results/events may add optional fields in minor protocol versions (`1.x`), which hosts ignore; host requests containing unknown fields are rejected with `INVALID_ARGUMENT`.

---

## 3. Lifecycle & Fault State Machine (`§7.2`, `ADR-B07`, `ADR-B08`)

```text
[Negotiated] --create()--> [Ready] --panic / unrecoverable fault--> [Faulted]
                              |                                         |
                          dispose()                                 dispose()
                              v                                         v
                          [Disposed] <----------------------------------+
```

| State | Allowed Operations | Disallowed Operations Return |
| --- | --- | --- |
| `Ready` | All `call` request kinds, `drain`, `cancel`, `dispose` | n/a |
| `Faulted` | `export_document`, `query_state`, `query_snapshot`, `drain`, `dispose` | `EDITOR_FAULTED` (`BND-010`) |
| `Disposed` | `dispose` (idempotent no-op) | `DISPOSED` (`BND-006`) |

Handles carry a process-unique monotonic `(slot_index, generation_u64)` pair (`HandleId` encoded as decimal string `"<u64>"` across JSON/JS). Generation counters never repeat within a process (`ADR-B07`).

---

## 4. Envelope, Wire Units & Batch Semantics (`§6.2`–`§6.5`, `BND-001`..`002`, `BND-009`, `BND-014`)

- **Wire Integers (`BND-014`):** Any 64-bit or 128-bit integer (`BlockId`, `HandleId`, `epoch`, `seq`, `revision`, `seed`, `timestampMs`) crosses JSON as a base-10 ASCII string (`"^[0-9]+$"`) so JavaScript IEEE-754 numbers never lose precision above $2^{53}-1$. Floating-point JSON numbers are prohibited across boundary schemas.
- **Explicit Offset Units (`BND-014`):** Wire positions specify `{"unit": "utf8" | "utf16" | "scalar" | "canonical", "value": N}`. Conversion occurs once inside `ravz-api`; mid-surrogate UTF-16 offsets fail with `TXT-INVALID-UTF16-OFFSET` and never round silently.
- **Batch Semantics:**
  - Non-atomic by default: `requests` execute sequentially; queries observe mutations from earlier requests in the same batch.
  - **Atomic `group`:** Executes child requests as one all-or-nothing checkpointed transaction; any child error rolls back the entire `group` (`BND-009`).
  - **Failure Policy (`onError`):** `"continue"` executes remaining requests; `"stop"` marks all subsequent requests as `{"status": "skipped"}` so `results.length === requests.length` always holds (`BND-001`, `BND-002`).
  - **Batch Replay (`batchId`):** Each editor retains a bounded LRU window (`64` entries) of `(batchId, BatchResult)`. Re-submitting an identical `batchId` returns the cached `BatchResult` with `"replayed": true` without re-mutating state.
  - **Atomic Rejection (`BND-009`):** A rejected or failed request leaves document bytes, selection, history, and event sequence numbers byte-identical.

---

## 5. Event Stream, Slices, Coalescing & Resync (`§8`, `BND-003`..`005`)

- **Returned Events (`H-A2`, `ADR-B03`):** Every call returns all events caused by that call in `BatchResult.events` in strict `(epoch, seq)` order. Within an `epoch`, `seq` increments by `1` starting at `1` (`BND-003`). Create, `load_document`, `replace_document`, and `query_snapshot` start a new `epoch` with a `snapshot` event at `seq = "1"`.
- **State Slices & Flags (`§8.6`):** `BatchResult` includes `sliceFlags` (`selection`, `mode`, `capabilities`, `metadata`, `composition`, `history`) and changed `slices` so `@ravz/core` selector subscribers skip unchanged slices in `O(1)`.
- **Backpressure & Coalescing (`§8.4`, `BND-005`):** Undrained buffered events (when optional deferred draining is used) coalesce `slice_update` entries (`latest-wins`) while keeping ordered `patch` events intact. Exceeding `maxPendingEvents` or `maxPendingEventBytes` invalidates the buffer and emits `RESYNC_REQUIRED`, resolved by `query_snapshot` (`§8.5`).

---

## 6. Provisional Boundary Limits (`§6.7`, `BND-016`)

All defaults are derived from Phase 1 `Limits` / `CodecLimits` and Phase 3 `RenderLimits` and labeled **PROVISIONAL**:

| Limit | Default (PROVISIONAL) | Hard Ceiling | Error Code on Trip |
| --- | ---: | ---: | --- |
| `maxRequestBytes` | `33,554,432` (`32 MiB`) | `67,108,864` (`64 MiB`) | `LIMIT_EXCEEDED` |
| `maxRequestsPerBatch` | `1,024` | `4,096` | `LIMIT_EXCEEDED` |
| `maxPayloadDepth` | `64` | `128` | `LIMIT_EXCEEDED` |
| `maxPendingEvents` | `4,096` | `16,384` | `RESYNC_REQUIRED` |
| `maxPendingEventBytes` | `16,777,216` (`16 MiB`) | `67,108,864` (`64 MiB`) | `RESYNC_REQUIRED` |
| `maxEditorsPerProcess` | `256` | `1,024` | `LIMIT_EXCEEDED` |
| `maxIdentifierBytes` | `128` | `256` | `INVALID_ARGUMENT` |
| `maxCallbackResultBytes` | `65,536` (`64 KiB`) | `262,144` (`256 KiB`) | `HOST_CALLBACK_FAILED` |

---

## 7. Boundary Invariants (`BND-001`–`BND-020`)

See `contracts/errors/codes.json` and generated `docs/invariants.md` for the authoritative registry entries covering `BND-001`..`BND-020`.
