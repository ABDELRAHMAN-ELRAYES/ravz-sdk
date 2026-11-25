# ADR-R08: Per-Block `ErrorBoundary` & Inert Unknown-Block Fallback

- **Status:** Accepted (Phase 03)
- **Context:** A render error inside a single block (e.g., malformed media aspect ratio or future third-party custom renderer in Part 4) must never crash the entire document tree or corrupt Rust state.
- **Decision:** Wrap every rendered `BlockNodeView` in `BlockErrorBoundary` and register `UnknownBlockFallback` as the fallback on `BlockRendererRegistry`—rendering an inert, selectable, deletable card while preserving unknown block metadata for round-trip serialization.
- **Consequences:** Clean fault isolation per block (`RND-002`), laying the exact extension safety seam required by Part 4.
- **When to Revisit:** When Part 4 adds host custom extension fault-policy hooks.
