# Phase 04 — Operations, Packaging, Fuzzing & Testing Runbook

---

## 1. Developer & CI Verification Commands

| Gate | Command | What It Verifies |
| --- | --- | --- |
| **Full Repository Gate** | `make check && make bench` | Runs contract validation, codegen drift, zero-dep audit, `clippy -D warnings`, architecture DAG, unit/property tests, `122` conformance vectors, ASan/UBSan C-ABI harnesses, WASM/`@ravz/core` suites, consumer installs, and benchmarks. |
| **Single-Source Codegen** | `node tools/codegen/generate.mjs --check` | Verifies TS, Swift, Kotlin, and Dart protocol/error outputs match `contracts/`. |
| **Phase 4 `dist/` Packager** | `./tools/build/build-phase4-dist.sh` | Builds stripped `ravz_wasm.wasm`, `@ravz/wasm` + `@ravz/core` `.tgz` tarballs, 16 KB-aligned `libravz_uniffi.so`, `dist/manifest.json`, `dist/size-report.json`, and `dist/SHA256SUMS`. |
| **Bit-for-Bit Reproducibility** | `./tools/build/verify-reproducibility.sh` | Compiles `ravz-wasm` and `ravz-uniffi` twice from distinct symlinked roots and target dirs and asserts identical SHA-256 digests. |
| **Isolated Consumer Suite** | `node tests/consumers/run-consumer-tests.mjs` | Installs packed tarballs into `os.tmpdir()` and executes `node-esm`, `nextjs-ssr` (poisoned DOM globals), and bundler entries. |
| **Boundary Benchmark Suite** | `node --import ./tests/conformance/support/register-ts-resolve.mjs tests/perf/harness/react-web/bench_phase4_boundary.mjs` | Measures `W1′`–`W5′` and `E1`–`E4` across WASM (`@ravz/core`) and Native C-ABI (`libravz_uniffi.so`). |

---

## 2. Failure & Recovery Playbook (`§10`, `§8.4`)

```mermaid
flowchart LR
    Err["Boundary Error / Trap"] --> Kind{"Error Code / Condition"}
    Kind -->|"RESYNC_REQUIRED"| Resync["Call editor.resyncSnapshot() (query_snapshot) to begin fresh epoch"]
    Kind -->|"EDITOR_FAULTED / INTERNAL_PANIC"| Salvage["Call export_document (serves pre-batch RecoveryCache) -> replace_document or recreate editor"]
    Kind -->|"WASM RuntimeError Trap"| Reinst["Call resetSharedCarrier() -> createEditor() on fresh WebAssembly.Instance"]
    Kind -->|"BUILD_IDENTITY_MISMATCH"| Align["Align @ravz/wasm / RavzCoreFFI binary version with @ravz/core / RavzCore wrapper"]
```

---

## 3. Default `BoundaryLimits` Resource Ceilings (`§6.6`, `BND-016`)

| Limit Field | Default Ceiling | Error on Violation |
| --- | ---: | --- |
| `maxRequestBytes` | `16,777,216 B` (`16 MiB`) | `LIMIT_EXCEEDED` (checked before allocation) |
| `maxRequestsPerBatch` | `256` requests | `LIMIT_EXCEEDED` |
| `maxPayloadDepth` | `32` JSON nesting levels | `LIMIT_EXCEEDED` (iterative parser, zero stack recursion) |
| `maxPendingEvents` | `256` events | Coalesces adjacent events; emits `RESYNC_REQUIRED` if still full |
| `maxPendingEventBytes` | `8,388,608 B` (`8 MiB`) | Coalesces or replaces queue with `RESYNC_REQUIRED` |
| `maxEditorsPerProcess` | `64` live handles | `LIMIT_EXCEEDED` |
| `maxIdentifierBytes` | `128 B` (NUL-free UTF-8) | `INVALID_ARGUMENT` |
| `maxCallbackResultBytes` | `4,096 B` | `HOST_CALLBACK_FAILED` |

---

## 4. Test, Oracle, Fuzz & Hostile Corpus Matrix (`§21`)

| Verification Layer | Suite / File | Coverage |
| --- | --- | --- |
| **Facade Transparency & Fault Matrix** | [facade_invariants_and_concurrency_tests.rs](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/crates/ravz-api/tests/facade_invariants_and_concurrency_tests.rs) | `DirectEngineOracle` equivalence over randomized command sequences; full `Ready`/`Faulted`/`Disposed` × request matrix; `group` rollback; backpressure `RESYNC_REQUIRED`; 5 deterministic PRNG fuzz targets (`targets.rs`). |
| **Cross-Binding Conformance (`BND-017`)** | [api.rs](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/crates/ravz-conformance/src/targets/api.rs), [phase4_core_and_wasm.test.mjs](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/tests/conformance/wasm/phase4_core_and_wasm.test.mjs), [phase4_uniffi_cabi_test.cpp](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/tests/conformance/native-host/phase4_uniffi_cabi_test.cpp) | Byte-identical canonical outputs across Rust `ravz-api`, WebAssembly `@ravz/wasm`, and Native C-ABI `libravz_uniffi.so` on all `23` release-applicable `skeleton` + `api` vectors + negative wrong-target proof. |
| **ASan/UBSan + Concurrency + Leak Soak** | [phase4_uniffi_cabi_test.cpp](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/tests/conformance/native-host/phase4_uniffi_cabi_test.cpp) | `10,000` C-ABI `create`/`dispose` cycles (`0` LSan leaks), `16`-thread concurrent `call` + `cancel`, `BND-007` sibling-handle callback proof, `BND-008` `REENTRANT_CALL`, and C++ exception shim (`HOST_CALLBACK_FAILED`). |
| **Hostile Boundary Corpus (`§20.3`)** | [boundary-corpus.json](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/tests/security/hostile-inputs/boundary-corpus.json), [hostile_boundary_corpus.test.mjs](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/tests/conformance/wasm/hostile_boundary_corpus.test.mjs) | `16` adversarial scenarios (oversized/deep/truncated JSON, forged/0/disposed handles, lone surrogates, NUL identifiers, mid-surrogate UTF-16 offsets, `> 2^53` IDs, backwards timestamps, build skew). |
