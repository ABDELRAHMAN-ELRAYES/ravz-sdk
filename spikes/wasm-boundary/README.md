# Spike S-1 — WebAssembly Boundary (`spikes/wasm-boundary`)

- **Question:** Can Rust core reach Web via WebAssembly within acceptable binary size, cold start, and call latency while maintaining safe panic recovery and zero external crates?
- **Hypothesis (H-B, H-E):** Pure-`std` `wasm32-unknown-unknown` with coarse-grained batched JSON/binary calls meets interactive frame budgets (<1 ms p95 per edit) and stays well under 500 KiB gzipped without `wasm-bindgen` bloat.
- **Method:** Compile `ravz-ffi` for `wasm32-unknown-unknown` (`opt-level=3`, `lto=true`, `codegen-units=1`), measure raw/gzip/brotli sizes, cold-start instantiate + first call, W1–W5 percentiles (10 warm-up, 200+ samples) in Node.js, verify skeleton vectors identically against Rust-native runner, and verify `INTERNAL_PANIC` recovery.
- **Pass/Fail Criteria:** 4/4 skeleton vectors identical to Rust-native report; reproducible size/latency JSON baseline committed under `tests/perf/baselines/`; panic recovery demonstrated.
- **Time Box:** 1 day.
- **Environment Needs:** `rustc` + `wasm32-unknown-unknown` sysroot, `node`.
- **Status:** Executed (Node.js runtime; Firefox/WebKit browser runs deferred to multi-browser CI).
