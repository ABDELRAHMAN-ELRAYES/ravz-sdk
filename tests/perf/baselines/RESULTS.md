# Ravz SDK — Benchmark & Stress Baselines (`tests/perf/baselines/RESULTS.md`)

## Environment & Toolchain

- **CPU:** 12th Gen Intel(R) Core(TM) i7-12700H (20 logical threads, x86_64)
- **OS:** Linux 7.2.9-1-MANJARO (`x86_64 GNU/Linux`)
- **Rust Toolchain:** `rustc 1.99.0` / `cargo 1.99.0` (`--release`, LTO, `codegen-units = 1`)
- **Browser Engine:** Google Chrome `156.0.8078.73` (Headless CDP, V8 + WebAssembly `wasm32-unknown-unknown`)
- **Commands:** `make bench`, `node tests/e2e/web/run-chromium-e2e.mjs`, `make release-dry-run`

---

## 1. Rust Shared Core (`ravz-core-bench`)

### 1.1 Block Document Engine (`Document` + `BlockRegistry`)

| Blocks | Lookup (`ns`) | Children (`ns`) | Sibling Insert (`µs`) | 200 Prepends + Rebalance (`µs`) | Subtree Move (`µs`) | Index Rebuild (`ms`) | JSON Serialize (`ms`) | JSON Deserialize (`ms`) | Payload (`KiB`) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 27 | 29 | 1.27 | 235.41 | 2.16 | 0.110 | 0.278 | 1.579 | 70.2 |
| 1,000 | 27 | 29 | 1.29 | 178.93 | 2.38 | 0.377 | 1.097 | 5.976 | 303.1 |
| 10,000 | 25 | 15 | 1.19 | 125.18 | 3.25 | 2.361 | 6.550 | 45.635 | 2,621.9 |
| 50,000 | 62 | 26 | 2.39 | 152.49 | 17.59 | 19.423 | 30.473 | 239.748 | 12,973.9 |

### 1.2 Headless Editor Engine (`EditorEngine` — `PERF-001` Gate `< 10 ms`)

| Scale (Blocks) | `InsertText` Mean (`µs`) | `InsertText` p50 (`µs`) | `InsertText` p95 (`µs`) | `InsertText` p99 (`µs`) | Status |
| ---: | ---: | ---: | ---: | ---: | --- |
| 100 | 14.99 | 12.10 | 42.24 | 61.73 | **PASS** |
| 1,000 | 5.66 | 5.27 | 8.42 | 19.30 | **PASS** |
| 10,000 | 4.73 | 4.53 | 7.06 | 9.47 | **PASS** |
| 50,000 | 5.02 | 4.90 | 9.96 | 10.46 | **PASS** |

Structural & History operations at **10,000 blocks** (100 iterations):
- `SplitBlockAtSelection`: p50 `4.03 µs`, p95 `6.04 µs`, p99 `12.28 µs`
- `MergeWithPreviousBlock`: p50 `3.65 µs`, p95 `7.14 µs`, p99 `31.18 µs`
- `MoveBlock` (subtree): p50 `412.45 µs`, p95 `452.11 µs`, p99 `473.78 µs`
- `Undo`: p50 `414.16 µs`, p95 `460.58 µs`, p99 `477.31 µs`
- `Redo`: p50 `410.76 µs`, p95 `465.03 µs`, p99 `540.28 µs`

---

## 2. Native C-ABI FFI & JSI Bridge (`ravz-ffi-bench` + `tests/perf/harness/react-native`)

### 2.1 C-ABI `ravz_ffi` Wire & Handle Latency

| Blocks | Snapshot (`ms`) | `InsertText` p50 (`µs`) | `InsertText` p95 (`µs`) | `InsertText` p99 (`µs`) | `Split` (`µs`) | `Undo` (`µs`) | `Redo` (`µs`) | Delta (`B`) | SplitDelta (`B`) | Full Export (`B`) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 0.144 | 6.65 | 7.24 | 8.58 | 64.53 | 63.26 | 60.17 | 1,267 | 5,118 | 20,677 |
| 1,000 | 0.821 | 4.14 | 4.64 | 5.43 | 130.77 | 110.73 | 100.82 | 1,284 | 1,730 | 221,235 |
| 10,000 | 8.016 | 5.58 | 6.64 | 9.60 | 1,272.48 | 1,133.80 | 1,128.90 | 1,272 | 1,705 | 2,086,055 |
| 50,000 | 43.181 | 11.80 | 13.19 | 15.30 | 10,968.90 | 8,936.96 | 6,771.25 | 1,274 | 1,708 | 10,471,109 |

### 2.2 JS + Native FFI + `EditorStore` (`tests/perf/harness/react-native/bench_store_and_bridge.mjs`)

| Blocks | `InsertText` p50 (`ms`) | `InsertText` p95 (`ms`) | `InsertText` p99 (`ms`) | `Split` (`ms`) | `Undo` (`ms`) | `Redo` (`ms`) | Unaffected Block Store Hits |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 0.0135 | 0.0255 | 0.0380 | 0.1669 | 0.1149 | 0.0968 | `0` |
| 1,000 | 0.0110 | 0.0180 | 0.0487 | 0.3628 | 0.2336 | 0.1932 | `0` |
| 10,000 | 0.0122 | 0.0186 | 0.0364 | 3.3184 | 2.2576 | 1.6631 | `0` |
| 50,000 | 0.0182 | 0.0385 | 0.0512 | 13.1698 | 11.1363 | 10.6038 | `0` |

---

## 3. WebAssembly Engine & React Web Store (`tests/perf/harness/react-web/bench_wasm_and_store.mjs`)

| Blocks | Load (`ms`) | `InsertText` p50 (`ms`) | `InsertText` p95 (`ms`) | `Split` (`ms`) | `Undo` (`ms`) | `Redo` (`ms`) | `Export` (`ms`) | WASM Linear Heap (`MiB`) | Unaffected Block Store Hits |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 8.17 | 0.0249 | 0.0533 | 2.2004 | 0.7309 | 0.2660 | 0.47 | 1.31 | `0` |
| 1,000 | 11.07 | 0.0200 | 0.0645 | 0.6230 | 0.4329 | 0.3895 | 0.69 | 3.00 | `0` |
| 5,000 | 50.81 | 0.0195 | 0.0312 | 2.9314 | 2.4245 | 1.7697 | 4.96 | 10.63 | `0` |
| 10,000 | 106.86 | 0.0296 | 0.1124 | 7.5356 | 6.5213 | 4.3238 | 6.19 | 20.06 | `0` |

- **WASM Memory Stability:** `tests/conformance/wasm/react_web_wasm_sdk.test.mjs` verified `0` bytes WASM linear memory growth (`1,310,720 B` -> `1,310,720 B` steady state) across 5,000 consecutive edit + delete dispatches.

---

## 4. Real Headless Chromium Layout, Paint & Heap (`tests/e2e/web/run-chromium-e2e.mjs`)

Measured in Google Chrome `156.0.8078.73` running the production Expo Web WASM bundle (`@ravz/react` with automatic `LayoutIndex` windowing above 400 root blocks):

| Blocks | Browser Load + Layout + Double-rAF Paint (`ms`) | V8 JS Used Heap (`MiB`) | V8 JS Total Heap (`MiB`) |
| ---: | ---: | ---: | ---: |
| 100 | 41.70 | 4.99 | 8.75 |
| 1,000 | 46.50 | 6.87 | 10.17 |
| 5,000 | 80.40 | 13.82 | 19.01 |
| 10,000 | 147.60 | 15.42 | 34.33 |

---

## 5. Artifact & Binary Sizes (`REL-001`)

- **Host Stripped `libravz_ffi.so`:** `1,454,472 bytes` (limit `1,572,864 B`)
- **WASM Engine `ravz_ffi.wasm` (`wasm32-unknown-unknown`, zero imports):** `1,033,611 bytes` (limit `1,572,864 B`)
- **`@ravz/react-native` Tarball (`ravz-react-native-0.1.0.tgz`):** `116,901 bytes` (limit `524,288 B`)
- **`@ravz/react` Tarball (`ravz-react-0.1.0.tgz`, incl. WASM + ESM + `.d.ts`):** `472,272 bytes` (limit `1,572,864 B`)
