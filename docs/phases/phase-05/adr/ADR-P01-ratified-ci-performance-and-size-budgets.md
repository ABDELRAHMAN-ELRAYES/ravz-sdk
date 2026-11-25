# ADR-P01: Ratified CI Performance & Binary-Size Budgets

- **Status:** Accepted (Phase 05)
- **Context:** Parts 2 and 3 left performance assertions provisional (`p95 < 10 ms` core/FFI, `0` unaffected rerenders, `< 1.5 MiB` stripped ABI footprint). Without automated CI thresholds, regressions in serialization or delta size could silently ship.
- **Decision:** Ratify hard CI assertions in `tests/perf/harness/core`, `tests/perf/harness/ffi` (`100..50,000` blocks), `bench_store_and_bridge.mjs`, and `tools/size-report/verify-bundle-size.sh` (`<= 1.5 MiB` per stripped `.so`, `<= 512 KiB` host `.tgz`, `<= 6 MiB` multi-ABI `.tgz`, `0` unaffected block notifications). Physical lower-end Android/iOS `PERF-002` (`< 50 ms`) and `PERF-004` (`60 FPS`) traces remain explicitly tracked via `record-device-profile.mjs` without fabricating desktop surrogates.
- **Consequences:** Host transaction speed, wire compactness, and binary bloat are caught automatically on every PR; on-device frame traces remain strictly honest until captured on physical hardware.
- **When to Revisit:** When supported minimum hardware baselines or OS targets change.
