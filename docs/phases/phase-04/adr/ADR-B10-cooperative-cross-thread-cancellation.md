# ADR-B10: Lock-Free Cooperative Cross-Thread Cancellation (`CancellationRegistry`)

- **Status:** Accepted (`2026-12-01`) — *Phase 4 Engineering Addition (`§22`)*
- **Owners:** Runtime Facade (`crates/ravz-api/src/runtime.rs`, `bindings/uniffi/src/lib.rs`)
- **Implements:** `Phase 4 §12.4`, `CANCELLED`

## Context
Large `load_document` and `export_document` operations hold the per-editor `Mutex` while decoding or encoding canonical JSON. If `cancel(handle, tokenId)` required acquiring that same per-editor `Mutex`, cross-thread cancellation would block behind the very operation it is trying to cancel.

## Decision
1. **Out-of-slot `CancellationRegistry`:** `RavzRuntime` stores an independent `Mutex<BTreeMap<HandleId, CancellationRegistry>>` mapping string `tokenId`s to `Arc<AtomicCancellationToken>` (`Relaxed`/`Release` `AtomicBool`).
2. **Non-blocking `ravz_uniffi_cancel`:** Calling `cancel(handle, tokenId)` from any OS thread flips the `AtomicCancellationToken` without acquiring `EditorSlot::state`.
3. **Atomic rollback on `CANCELLED`:** `ravz-doc`'s bounded codec checks the token periodically; if triggered, `load_document` / `replace_document` aborts cleanly with `CANCELLED` (`BND-009`), leaving the existing document, selection, and `RenderSession` untouched.

## Consequences
- Cross-thread cancellation completes in `O(1)` without lock contention and leaves editor invariants intact.

## When to Revisit
In Phase 10 when adding streaming Markdown/HTML import/export pipelines.
