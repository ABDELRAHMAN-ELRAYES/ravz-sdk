# Phase 0 — Spike Results and Provisional Budgets

Records honest verdicts for all seven hypotheses (`H-R`..`H-B`), results for all eight spikes (`S-1`..`S-8`), and justified provisional budgets.

## 1. Hypothesis Verdicts

| ID | Hypothesis | Verdict | Evidence |
| --- | --- | --- | --- |
| **H-R** | Design B (Rust view model + native platform rendering) beats Design A | **Confirmed (Web/RN host); Pending physical mobile IME** | S-7 feature-gap matrix; S-1 W4 p95 `0.051 ms`; S-5/S-6 pending hardware |
| **H-E** | Headless editor engine lives in Rust, not per platform | **Confirmed** | `crates/ravz-editor` + S-1 WASM (`0.051 ms` p95) + `ravz-ffi-bench` (`13.97 µs` p95 at 50k blocks) |
| **H-W** | Web ships first as reference, mobile follows | **Inconclusive (awaiting user ADR S07)** | Web WASM & RN host both verified; physical iOS/Android IME unverified |
| **H-S** | Plain CSS with `--ravz-*` tokens, no Tailwind in SDK | **Confirmed** | S-3/ADR S03; `tools/tokens-gen` emits deterministic CSS/TS/Swift/Kotlin/Dart |
| **H-I** | Internal SVG icon set, no icon-package runtime dep | **Confirmed** | ADR S04 license audit (Lucide ISC) |
| **H-N** | RN & Flutter wrap native views rather than rebuilding text input | **Inconclusive (device runs pending)** | RN C++ JSI host verified; Flutter S-4 & device S-3/S-5/S-6 not executed on host |
| **H-B** | Coarse-grained batched boundary API required | **Confirmed** | S-1 (`W1` `0.023 ms` p50, `W4` `0.024 ms` p50 vs `W5` 512 KiB `6.64 ms` p50) + `SYS-ADR-004` |

## 2. Spike Summary (`S-1`..`S-8`)

### S-1: WebAssembly Boundary — **Executed (Node.js v26.13.1)**
- Raw data: `tests/perf/baselines/phase0-wasm-baseline.json` (2026-11-26, Linux x64, Intel i7-12700H, `rustc 1.100.0`).
- **Size (`packages/react/wasm/ravz_ffi.wasm`, 0 host imports):** Raw `1,034,608 B` | Gzip `331,573 B` | Brotli `234,990 B`.
- **Cold start:** Compile `1.576 ms` | Init `4.625 ms` | First `createEditor()` `4.819 ms`.
- **Latency (200 samples, 20 warm-up):**
  - `W1` (1 char, 100 blocks): p50 `0.023 ms`, p95 `0.034 ms`, p99 `0.060 ms`.
  - `W3` (1,000-block snapshot, 30 samples): p50 `0.010 ms`, p95 `0.014 ms`, p99 `0.026 ms`.
  - `W4` (1-char patch, 1,000 blocks): p50 `0.024 ms`, p95 `0.051 ms`, p99 `0.092 ms`.
  - `W5` (512 KiB insert + export, 10 samples): p50 `6.640 ms`, p95 `7.095 ms`.
- **Memory (200 create/dispose cycles):** `8,585,216 B` → `8,585,216 B` (`+0 B` growth).
- **Walking skeleton parity:** Rust-native `4/4` pass == WASM `4/4` pass.
- **Not tested:** Firefox/WebKit browsers, Web Worker message passing, Next.js SSR bundler matrix.

### S-2: UniFFI / Native Mobile Boundary — **Not executed in this environment**
- Linux host lacks macOS/Xcode/Swift and Android NDK/Kotlin. Existing pure-`std` C-ABI (`bindings/ffi`) measured on Linux host via `ravz-ffi-bench` (50k blocks InsertText p95 `13.97 µs`, `1,122 B` delta). Human-runnable protocol in `operations-and-testing.md`.

### S-3: React Native Route — **Partially executed**
- Host C++17 JSI ASan/UBSan (`ffi_jsi_asan_test`: 1,000 lifecycles + 10,000 dispatches, 0 leaks) and N-API real-FFI conformance (`run-jsi-conformance.mjs`) verified. Physical Android/iOS Dev Client build pending NDK/Xcode.

### S-4: Flutter Route — **Not executed in this environment**
- No Flutter/Dart SDK installed. Protocol documented in `operations-and-testing.md`.

### S-5 & S-6: iOS and Android Text Input — **Not executed in this environment**
- No macOS/Xcode/iPhone and no Android NDK/physical devices attached. 17-row manual behavior checklists (`13 must` rows) documented in `operations-and-testing.md`.

### S-7: Rendering Strategy (Design A vs Design B) — **Partially executed**
- **Feature-gap matrix (Design A additional cost over Design B):**
  - Text shaping + font fallback + emoji: must bundle HarfBuzz/Rustybuzz + system font enumeration (+1–3 MB binary).
  - Unicode BiDi + line breaking: must bundle UAX #9 + UAX #14 engines.
  - IME / autocorrect / dictation: requires hidden input proxy; fragile across iOS/Android OEM keyboards.
  - Selection handles / loupe / context menus: must reimplement OS handles from scratch.
  - Accessibility (VoiceOver / TalkBack / ARIA): requires mirrored semantic tree.
- **Recommendation (ADR S02):** Design B, subject to S-5/S-6 physical-device confirmation.

### S-8: Web Editing Surface — **Partially executed**
- Candidate 1 (`beforeinput` + `INP-002` composition lock): Supported across Chromium, Firefox, Safari (recommended for Phase 6 ADR W01).
- Candidate 2 (`EditContext` API): Chromium-only as of `2026-11-26`; not portable to Firefox/Safari.
- Candidate 3 (hidden textarea proxy): Breaks native mobile selection handles, spell-check underlines, and screen readers.
- Candidate 4 (DOM as source of truth): Rejected a priori (violates ownership law).

## 3. Provisional Budgets (Label: PROVISIONAL)

| Metric | Measured Baseline (Linux x64) | Provisional Budget | Justification |
| --- | --- | --- | --- |
| WASM gzip size | `331.6 KiB` (`235.0 KiB` brotli) | `<= 400 KiB` gzip (**PROVISIONAL**) | Embeddable web SDK payload ceiling with ~20% headroom |
| WASM cold start (compile + init + first create) | `11.02 ms` total | `<= 50 ms` desktop (**PROVISIONAL**) | Sub-100ms perceived first paint budget |
| WASM single-char edit (`W4`, 1k blocks, p95) | `0.051 ms` | `<= 2.0 ms` (**PROVISIONAL**) | <12% of a `16.7 ms` 60 Hz frame (and <25% of `8.3 ms` 120 Hz) |
| Host stripped `libravz_ffi.so` size | `1,355,352 B` | `<= 1,572,864 B` (1.5 MiB) (**PROVISIONAL**) | Matches `tools/size-report/verify-bundle-size.sh` ceiling |
| Mobile Android/iOS runtime latency & memory | Not measured on hardware | **UNBASELINED** | Simulator/desktop numbers cannot set mobile budgets |
