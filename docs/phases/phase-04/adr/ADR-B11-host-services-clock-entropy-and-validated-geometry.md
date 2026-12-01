# ADR-B11: Host-Driven `MonotonicHostClock`, `HostEntropySource` & Validated `HostGeometryService`

- **Status:** Accepted (`2026-12-01`) — *Phase 4 Engineering Addition (`§22`)*
- **Owners:** Runtime Services (`crates/ravz-api/src/runtime.rs`)
- **Implements:** `AGENTS.md §1.3`, `Phase 4 §9`, `BND-011`, `BND-019`

## Context
`crates/ravz-api` is forbidden from importing `std::time`, `std::env`, or OS RNG crates (`AGENTS.md §1.3`), yet `ravz-editor` needs monotonic timestamps for undo-history grouping and `ravz-doc` needs 128-bit seeds when deterministic `CreateConfig.seed` is omitted. Furthermore, visual line up/down caret movement (`move_caret_layout`) relies on platform text layout (`HostGeometryService`), whose answers are untrusted external inputs that may be out-of-bounds, mid-UTF-8-codepoint, or computed against a stale render epoch.

## Decision
1. **`MonotonicHostClock` (`§9.4`):** Stores an `AtomicU64` millisecond counter advanced explicitly via `BatchEnvelope.hostInfo.timestampMs` or `set_host_info`. Backwards timestamps (`next_ms < prev_ms`) are rejected with `INVALID_ARGUMENT`.
2. **`HostEntropySource` (`§9.4`):** When `CreateConfig.seed` is omitted, `ravz-api` requests 16 seed bytes from `HostServices.entropy` (falling back to a deterministic counter-mixed seed when absent) to initialize `SeededIdGenerator`.
3. **Strict validation of `HostGeometryService` answers (`BND-019`):** Foreign callback exceptions are caught in JS/Swift/Kotlin/C++ shims before crossing FFI (`HOST_CALLBACK_FAILED`, `BND-011`). Returned `(epoch, targetBlockId, targetUtf8Offset)` tuples are validated in `validate_host_caret_answer`:
   - Stale `epoch != current_epoch` degrades deterministically to logical caret movement (no crash).
   - Non-existent `targetBlockId`, out-of-bounds `targetUtf8Offset`, or mid-codepoint UTF-8 offset is rejected with `HOST_CALLBACK_FAILED` and zero state mutation (`BND-009`).

## Consequences
- Preserves 100% deterministic replay in `ravz-api` while isolating untrusted platform layout callbacks (`18.8 µs` p50 round-trip in `E2`).

## When to Revisit
In Phases 06–09 when connecting real browser `Range.getClientRects()`, TextKit 2, Android `Layout`, and Flutter `TextPainter` implementations.
