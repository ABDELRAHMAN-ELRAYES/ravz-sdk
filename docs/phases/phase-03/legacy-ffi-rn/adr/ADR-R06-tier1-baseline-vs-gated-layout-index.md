# ADR-R06: Tier 1 Baseline vs Gated `src/layout-index/` Editable Virtualization

- **Status:** Accepted (Option A — Tier 1 Default + Opt-In Tier 2)
- **Context:** Virtualizing editable rich-text surfaces prematurely risks dropping OS keyboard focus, breaking IME composition, or jumping scroll offset when dynamic blocks resize—yet massive documents (1,000–10,000 blocks) on lower-end mobile devices may breach the 60 FPS / 50 ms typing-to-render budget under Tier 1.
- **Decision:** Keep **Tier 1** (`FlatList` + reference-stable `EditorStore`, `0` unaffected block re-renders) as the default `<EditorSurface virtualization="tier1" />` mode. Also implement and unit-test the pure-TypeScript **Tier 2** `LayoutIndex` (`src/layout-index/LayoutIndex.ts`) behind `virtualization="layout-index"`, enforcing **`LAY-001`** (pinned focused/IME-composing/anchor/focus/dragged blocks) and **`LAY-002`** (above-viewport height delta scroll anchoring).
- **Consequences:** Zero unmeasured speculative complexity runs by default, while Tier 2 is ready and verified for A/B activation on real lower-end Android/iOS devices if Perfetto/Core Animation profiling breaches `p95 > 50 ms` or `< 55 FPS`.
- **When to Revisit:** Triggered immediately upon running mobile hardware benchmarks in Part 5 / attached Android & iOS profiling.
