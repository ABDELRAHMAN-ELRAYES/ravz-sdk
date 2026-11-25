# ADR-P05: 50k-Block Stress & 100k-Op FFI Memory-Soak Acceptance Criteria

- **Status:** Accepted (Phase 05)
- **Context:** Randomized 1k-seed property tests verify functional correctness on small trees, but memory leaks, stack overflows on deep trees, Unicode boundary drifts, and `O(N^2)` degradations only surface under large sustained workloads.
- **Decision:** Create `tests/perf/stress/` covering `STRESS-001` (50k blocks + 32-level nesting), `STRESS-002` (50k rapid mixed ops/undo/redo), `STRESS-003` (10k BiDi/Arabic/ZWJ Emoji UTF-16 torture), `STRESS-004` (100k C-ABI dispatches + 500 extension handle lifecycles checking Linux `VmRSS` growth `< 16 MiB`; measured `+0 KiB` post-destroy delta), and `STRESS-005` (2 MiB block + paste caps + hostile JSON).
- **Consequences:** Memory growth, boundary corruptions, or `O(N^2)` regressions fail CI deterministically before release.
- **When to Revisit:** When adding heavy multi-cell container blocks (e.g., tables).
