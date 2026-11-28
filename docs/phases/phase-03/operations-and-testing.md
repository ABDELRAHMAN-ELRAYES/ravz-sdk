# Phase 03 — Operations, Resource Limits & Testing (`ravz-render`)

## 1. Desync, Refusal, Rollback & Recovery Runbook

### 1.1 Containment & Recovery Guarantees
- **Session Unwind & Error Atomicity (`RenderSession`):** Every fallible check (`REN-010`, `REN-016`, `REN-017`, `REN-019`..`REN-028`, `SER-CANCELLED`) and any mid-update panic (`arm_fault_injection_mid_update`) occurs **before** `self.committed` is mutated. On error, `current_epoch()` and `current_tree()` remain bit-for-bit unchanged.
- **Consumer Epoch Desynchronization (`RESYNC_REQUIRED` / `REN-014`):** If a host bridge drops or duplicates an `Update` (`renderer.epoch != update.from_epoch`), the consumer rejects the update with `RESYNC_REQUIRED`, calls `session.reset(&input)`, and applies the resulting `ResetUpdate` to recover cleanly.
- **Atomic Patch Rejection (`PATCH_INVALID` / `REN-004`):** `apply_patches` stages mutations on a candidate clone and verifies node existence, unique IDs, acyclicity, and `OffsetUnit` scalar/surrogate bounds before returning—never corrupting the prior `RenderTree`.
- **Geometry Epoch & Offscreen Safety (`STALE_GEOMETRY`, `GEOMETRY_UNAVAILABLE`):** Async layout measurements from an older epoch are rejected cleanly without poisoning `BlockMetricsCache`; offscreen/unmeasured blocks return `GEOMETRY_UNAVAILABLE` so callers fall back to estimated scroll offsets instead of dividing by or jumping to `0`.

### Diagram 1 — Render Error, Limit, Desync & Fallback Classification

```mermaid
flowchart TD
    In["Incoming RenderInput, Update, Patch Batch, or Geometry Query"] --> Check{"Failure or Edge Condition?"}

    Check -->|"update() before reset or epoch gap"| Resync["Return RESYNC_REQUIRED (REN-014) -> Caller runs session.reset()"]
    Check -->|"Cycle, missing target, dup ID, or bad patch offset"| PatchErr["Return PATCH_INVALID (REN-004) -> Prior RenderTree 100% intact"]
    Check -->|"Geometry query/report epoch != active epoch"| StaleGeom["Return STALE_GEOMETRY (REN-018) -> Re-query after layout pass"]
    Check -->|"Block unmaterialized or unmeasured"| Unavail["Return GEOMETRY_UNAVAILABLE -> Defer scroll/caret until measured"]
    Check -->|"Mid-UTF8 or mid-surrogate host offset"| BadOff["Return REN-010 InvalidOffset (0 state mutation)"]
    Check -->|"Invalid ViewSpec or empty IslandFallback"| BadView["Return REN-016 InvalidViewRegistry at startup freeze"]
    Check -->|"Preserved unknown block, atom, or mark"| Unk["Render deterministic Placeholder / Atom + emit REN-009 diagnostic"]
    Check -->|"javascript:, data:, or non-allowlisted link"| UnsafeUrl["Classify Unsafe/Unknown (inert link) + emit REN-015 diagnostic"]
    Check -->|"Missing/inverted/past-end decoration"| DecClamp["Drop or end-clamp decoration + emit REN-011 diagnostic"]
    Check -->|"Exceeds RenderLimits ceiling"| LimErr["Return REN-019..REN-028 LimitExceeded (SessionState unchanged)"]
    Check -->|"CancellationHook::is_cancelled() == true"| Cancel["Return SER-CANCELLED cleanly"]
```

---

## 2. Resource Ceilings, Performance Ladder & `ADR-R03` Windowing Gate

### 2.1 Provisional Resource Limits & Hard Ceilings (`RenderLimits`)

All defaults are configurable on `RenderConfig.limits` up to `RenderLimits::hard_ceilings()` ([`crates/ravz-render/src/config.rs`](../../../crates/ravz-render/src/config.rs)):

| Limit Field | Provisional Default | Hard Ceiling | Enforced Code | Violation Behavior |
| --- | ---: | ---: | --- | --- |
| `max_nodes` | `100,000` | `500,000` | `REN-019` | Aborts `build_full` / `update` cleanly |
| `max_depth` | `32` | `64` | `REN-020` | Aborts traversal cleanly (iterative stack) |
| `max_runs_per_block` | `16,384` | `65,536` | `REN-021` | Aborts block rich-content projection |
| `max_decorations_per_set` | `16,384` | `131,072` | `REN-022` | Rejects `project_decorations` |
| `max_decorations_per_block` | `1,024` | `8,192` | `REN-022` | Rejects `project_decorations` |
| `max_segments_per_block` | `16,384` | `65,536` | `REN-023` | Rejects `segments_for_block` sweep-line |
| `max_ops_per_update` | `16,384` | `131,072` | `REN-024` | Aborts `RenderSession::update` before commit |
| `max_update_bytes` | `16 MiB` | `128 MiB` | `REN-025` | Aborts `update` / `auto_reset` before commit |
| `max_attr_bytes` | `16 KiB` | `256 KiB` | `REN-026` | Rejects oversized `AttrValue` / label string |
| `max_island_prop_bytes` | `64 KiB` | `1 MiB` | `REN-027` | Rejects oversized `IslandDescriptor` JSON |
| `max_diagnostics` | `256` | `4,096` | `REN-028` | Aborts when diagnostic flood exceeds cap |
| `max_fragments` | `100,000` | `500,000` | `REN-028` | Stops `SelectionFragmentsIter` with `Err(REN-028)` |

### 2.2 Performance Ladder & `ADR-R03` Virtualization Gate Evaluation
- **L0 Baseline (Initial Naive Session Clone):** `100,000`-block single-char typing took `153,013 µs` p50 due to `DocumentSnapshot::capture`, full-tree economy serialization, `BTreeMap` cloning, and `40,000`-entry `Vec<Arc<BlockNode>>` root cloning.
- **L1 Staged In-Place Session Commit ([ADR-R07](adr/ADR-R07-render-tree-memory-and-arc-sharing.md)):** `TreeUpdate::InPlaceRoots` + `IndexUpdate::Patch` + `O(1)` economy lower bound reduced `100,000`-block single-char typing to **`4.24 µs` p50 / `4.82 µs` p95** (`36,088x` speedup).
- **L2 Viewport Virtualization Gate ([ADR-R03](adr/ADR-R03-windowing-virtualization-gate.md)):** Because Rust `ravz-render` incremental updates already run in `< 5 µs` at `100,000` blocks (`0.3%` of a `16.6 ms` frame), Rust-side virtualization is **deferred** to Phases 06–08 where real DOM/mobile view-mounting costs (`build_full` = `375.25 ms` at `100k`) can be measured directly, while all 5 engine readiness invariants (`SiblingAnchor`, `build_children_range`, lazy `fragments()`, `BlockMetricsCache`, `ReferenceRenderer::new_partial` + `subtree()`) are active and tested today.

---

## 3. Test Coverage Inventory & Measured Release Benchmarks

### 3.1 Verification & Test Suite Inventory

| Suite / Tool | File Path | What It Verifies |
| --- | --- | --- |
| **Contract & Schema Gate** | `tools/contracts-check/verify-contracts.mjs` | 4 meta-schemas + 9 render schemas (positive + negative `assert.throws` fixtures), `roles.json` token refs, `semantics.json` 4-platform mappings, 112 error codes, 51 render vector envelopes |
| **Vector Provenance & Float Gate** | `tools/vectors/verify-vectors.mjs` | Rejects `implementation-output`, requires `rationale`/`citation` on `hand-derived`/`spec`, and lexically bans float literals across all 51 render vectors |
| **Zero-Dep & No-Graphics Gate** | `tools/arch-check/{verify-zero-deps.sh,verify-architecture.sh,verify-phase0-rules.mjs,test-enforcement.mjs}` | 0 external crates, `#![forbid(unsafe_code)]`, inward DAG, and `checkNoGraphicsOrShapingDeps` (proven against negative `rustybuzz`/`wgpu` fixture) |
| **Tree, Views, Style & A11y Tests** | `crates/ravz-render/tests/render_tree_and_derive_tests.rs` | Coverage/order/identity, canonical runs, `build_subtree`/`build_children_range`, list/table naive oracles, `roles.json` & `semantics.json` parity, islands, capability independence, unknown content |
| **Session, Patch & Random Model Suite** | `crates/ravz-render/tests/session_patch_and_model_tests.rs` | **75 seeded 30-step random `EditorEngine` sessions** across `Utf8`/`Utf16`/`Scalar` checking `ReferenceRenderer == build_full == diff_trees` + naive oracles, seed=1 regression, coalescing cancellation, `FakeLayout` BiDi/affinity/staleness |
| **Security, Stack, Unwind & Fuzz Suite** | `crates/ravz-render/tests/security_limits_and_fuzz_tests.rs` | `3,000`-deep `Drop` on `256 KiB` thread stack, `catch_unwind` mid-update fault injection, all `REN-019`..`REN-028` + `SER-CANCELLED`, hostile corpus (`tests/security/hostile-inputs/render-corpus.json`), **7 fuzz targets (`784` runs)** |
| **Cross-Language Conformance Target** | `crates/ravz-conformance/src/targets/render.rs` | Executes all **51 render vectors** across 13 `call` types and cross-checks `"provenance": "oracle"` vectors against naive reference oracles |

### 3.2 Measured Release Benchmarks (`tests/perf/baselines/phase3-render-baseline.json`)

Measured on Arch Linux `x86_64` (`12th Gen Intel Core i7-12700H`, `rustc 1.100.0`, `release opt-level=3`):

#### Scale Matrix (`build_full`, Memory, `Arc` Sharing & Single-Character Typing)

| Blocks | `build_full` (ms) | Est. Tree (KiB) | Bytes / Block | Root `Arc` Shared / Rebuilt | Typing p50 (µs) | Typing p95 (µs) | Typing p99 (µs) | Patch Bytes | Budget (`p95 < 2,000 µs`) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `1,000` | `1.837` | `786.2` | `805` | `399 / 1` | `4.55` | `5.18` | `7.15` | `472` | **PASS** |
| `10,000` | `28.612` | `7,868.4` | `805` | `3,999 / 1` | `4.50` | `4.95` | `8.28` | `474` | **PASS** |
| `50,000` | `140.767` | `39,376.2` | `806` | `19,999 / 1` | `4.53` | `5.59` | `18.47` | `476` | **PASS** |
| `100,000` | `375.250` | `78,761.0` | `806` | `39,999 / 1` | `4.24` | `4.82` | `10.19` | `476` | **PASS (`O(1)`)** |

#### Incremental Workload Suite

| Workload | Samples | p50 | p95 | p99 | Patch Bytes | Provisional p95 Budget | Status |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `selection_only_10k_doc` | `100` | `0.41 µs` | `0.59 µs` | `1.10 µs` | `307` | `< 500 µs` | **PASS** |
| `theme_only_10k_doc` | `100` | `0.35 µs` | `0.39 µs` | `0.53 µs` | `267` | `< 500 µs` | **PASS** |
| `mark_toggle_10k_doc` | `100` | `15.05 µs` | `18.89 µs` | `42.55 µs` | `480` | `< 2.0 ms` | **PASS** |
| `list_head_insert_ripple_50` | `50` | `165.96 µs` | `240.47 µs` | `246.03 µs` | `48,006` | `< 5.0 ms` | **PASS** |
| `typing_1char_in_1MiB_block` | `30` | `5.14 ms` | `5.74 ms` | `5.97 ms` | `467` | `< 16.0 ms` | **PASS** |
| `kind_transform_10k_doc` | `100` | `5.92 ms` | `6.67 ms` | `6.89 ms` | `762` | `< 16.0 ms` | **PASS** |
| `decorations_10k_project_and_merge` | `20` | `11.24 ms` | `12.40 ms` | `12.40 ms` | `0` | `< 32.0 ms` | **PASS** |

### 3.3 Platform-Renderer Onboarding & Local Verification Commands

1. Implement `PlatformCapabilities`, `GeometryPort`, `BlockMetricsReport` push, and test-only `extractProjection()` per [specification.md §5.2](specification.md).
2. Run locally:
   ```bash
   node tools/contracts-check/verify-contracts.mjs
   node tools/vectors/verify-vectors.mjs
   cargo test -p ravz-render -p ravz-conformance --offline
   make bench-core
   ```
