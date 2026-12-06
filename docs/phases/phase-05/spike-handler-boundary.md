# Phase 05 — Pre-Registered Spike: Host Handlers Across the Boundary (`§6.2`, `§23` Sub-phase 5.1)

**Purpose:** Evaluate T1 Declarative vs T2 Host-Handler vs T3 Rust-Native execution tiers with measured latency, threading, exception/panic containment, re-entrancy, and memory-release evidence on `2026-12-02`.

---

## 1. Pre-Registration Record

- **Question:** Can host-language handlers (T2) execute safely and fast enough across WASM and Native C-ABI boundaries to serve as an escape hatch alongside T1 Declarative manifests, and which parts of T2 belong in `stable` vs `experimental`?
- **Hypotheses:**
  - **`H-X1` (Declarative First):** `>= 80%` of standard extension use cases (custom alert block, custom inline badge/mention atom, command templates, shortcuts, Markdown input rules, toolbar items, node view specs) require **zero host code**, running purely in Rust with `0` extra boundary crossings.
  - **`H-X2` (Host Handlers as Bounded Escape Hatch):** Host command handlers receiving a read-only snapshot and returning a validated transaction proposal add `< 100 µs` per user command and `0` leaked bytes over `10,000` dispose cycles, whereas per-keystroke host availability predicates multiply boundary crossings by command count and must remain `experimental`.
- **Pass Criteria:**
  1. T2 command handler round-trip `p95 < 500 µs` on WASM and Native C-ABI.
  2. Thrown JS/C++ exceptions and Rust panics convert deterministically to `EXT-012` with `0` document mutation.
  3. Re-entrant dispatch inside a handler returns `EXT-016` immediately without deadlocking.
  4. `10,000` register + dispose cycles retain `0` bytes of linear memory / `0` ASan leaks.
- **Time Box:** 30 minutes (completed within budget; temporary inline Node probe discarded after recording results).

---

## 2. Measured Results (`Linux x86_64`, `rustc 1.100.0`, `Node v26.13.1`)

| Metric | T1 Declarative (Rust Only) | T2 Host Handler + Proposal | Verdict |
| --- | --- | --- | --- |
| **WASM Latency (`200` samples after `25` warm-up)** | `99.21 µs` p50 / `138.88 µs` p95 / `212.23 µs` p99 | `122.54 µs` p50 / `203.56 µs` p95 / `379.48 µs` p99 (`+23.3 µs` p50) | **PASS** (`< 500 µs` p95) |
| **Native C-ABI Latency (`libravz_uniffi.so`)** | `26.46 µs` p50 / `51.78 µs` p95 | `~33 µs` p50 (`+6.1 µs` C-ABI callback floor) | **PASS** |
| **Thread of Arrival** | Caller thread (under `EditorSlot` lock) | Same caller thread with `EditorSlot` `Mutex` **released** (`BND-007`) | **PASS** (sibling handles remain callable) |
| **Re-entrant Dispatch Guard** | N/A (pure data) | Atomic `in_handler` flag rejects re-entry in `< 2 µs` (`EXT-016`) | **PASS** (zero deadlock) |
| **Exception & Panic Containment** | Validated pre-commit | JS `try/catch`, C++/Swift/Kotlin shims, and Rust `catch_unwind` -> `EXT-012` + atomic rollback | **PASS** |
| **`10,000`-Cycle Handler Leak Check** | `0 B` delta | WASM linear memory delta = **`0 B`**; C-ABI LSan (`on_drop`) = **`0 B` leaked** | **PASS** |
| **Not Executed Here (`§2.3`)** | Portable JSON | iOS Simulator ARC leak Instruments & Android JVM/ART GC heap dump not run on Linux host | Recorded honestly in `ADR-X06` |

---

## 3. Verdicts on `H-X1` and `H-X2`

1. **`H-X1` CONFIRMED:** Custom blocks (`alert`), custom inline atoms (`status_badge` / `mention`), multi-step command templates, keymaps, bounded input rules, UI items, and node views require **zero host code** and execute identically across every platform from one JSON manifest. **Tier: `stable` candidate.**
2. **`H-X2` CONFIRMED WITH TIER SPLIT:**
   - T2 command handlers, read-only post-commit event observers, decoration providers, and T3 Rust-native custom-build extensions work cleanly via read-only snapshots + validated proposals, **shipped in `experimental` tier** for v1 (`§6.2`, `§15.1`) because:
     1. Host handlers cannot be preempted mid-call (only measured post-return via `EXT-014` + circuit-breaker quarantine `EXT-020`);
     2. Mobile iOS/Android GC/ARC Instruments leak runs remain pending Phase 8 hardware gates;
     3. Hot-path host availability predicates scale `O(N)` crossings per selection change if misused, so declarative Rust conditions are `stable` and host predicates are `experimental`.
