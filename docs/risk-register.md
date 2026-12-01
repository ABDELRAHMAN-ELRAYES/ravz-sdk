# Ravz SDK — Risk Register

Tracks architectural, platform, supply-chain, and scope risks with mitigations, owners, and required corrections for downstream phases.

| ID | Risk | Likelihood | Impact | Mitigation | Owning Phase | Status | Evidence |
| --- | --- | --- | --- | --- | --- | --- | --- |
| R-01 | Mobile text-input IME/selection bugs (iOS `UITextView`, Android Gboard/OEM keyboards) | High | High | Run S-5/S-6 17-row physical-device checklists before Phase 6 native release; enforce `INP-002` composition lock | Phase 0 / Phase 6 | Open (device runs pending) | `spikes/mobile-text-input-{ios,android}/README.md` |
| R-02 | Boundary call latency / chatty FFI overhead | Low | High | Coarse-grained `BatchEnvelope` (`ravz-api`) + `SliceFlags`: `1` crossing/gesture (`90.2 µs` WASM p50, `26.5 µs` C-ABI p50) (`ADR-B01`) | Phase 4 | Mitigated (host verified) | `tests/perf/baselines/phase4-boundary-baseline.json` |
| R-03 | WASM & native binary size bloat | Medium | Medium | Pure-`std` zero-dep core + `-C opt-level=z -C strip=symbols`: `ravz_wasm.wasm` = `321.7 KiB` gzip (`244.2 KiB` brotli); `libravz_uniffi.so` = `717 KiB` gzip (`1.65 MiB` raw `x86_64`) | Phase 4 | Mitigated | `docs/phases/phase-04/budget-reconciliation.md` |
| R-04 | Rust panic or foreign callback exception unwinding across FFI | Low | Critical | Universal `catch_panic` + `Ready`/`Faulted`/`Disposed` state machine + JS/Swift/Kotlin/C++ callback shims (`BND-011`) | Phase 4 | Mitigated | `crates/ravz-api/src/panic_guard.rs`, `phase4_uniffi_cabi_test.cpp` |
| R-05 | Design B cross-OS line-wrapping differences | Medium | Low | Explicit non-goal for v1 (ADR S02); native typography & IME fidelity prioritized | Phase 0 | Accepted | `docs/adr/S02-rendering-strategy-design-b.md` |
| R-06 | Over-scoping into SaaS concerns (DB, auth, sync) | Medium | High | Strict scope wall (`SYS-ADR-002`); forbidden `std::{fs,net,env,process}` in core | All | Mitigated | `tools/arch-check/verify-architecture.sh` |
| R-07 | Premature public API lock / internal leakage | Medium | High | `exports: { ".": ... }` + `API-001` symbol leak audit in CI | Phase 4 | Mitigated | `tools/arch-check/verify-architecture.sh` |
| R-08 | RN / Flutter bridge fragility across host upgrades | High | Medium | Thin C-ABI + JSI / `dart:ffi` boundary; Expo autolinking & standalone consumer `.tgz` verification | Phase 3 / Phase 6 | Active | `tools/release/verify-standalone-consumer.sh` |
| R-09 | Team capacity vs 5-platform surface | High | High | Ship Web + RN first (ADR S07); gate native iOS/Android/Flutter on physical-device spike sign-off | All | Active | `docs/adr/S07-platform-support-and-rollout.md` |
| R-10 | Dependency license surprises | Low | High | Pure-`std` zero-dep Rust core (`verify-zero-deps.sh`); ISC Lucide icon audit in `NOTICE` | Phase 0 | Mitigated | `docs/adr/S04-icon-strategy.md`, `docs/adr/S09-license-and-distribution.md` |
| R-11 | Registry / namespace naming conflicts (`ravz-*`, `@ravz-sdk`, `com.ravzsdk` / `dev.ravz`) | Medium | Medium | Owner to verify & reserve names on crates.io, npm, Maven Central, pub.dev before first public release (not claimed by agent) | Phase 0 / Release | Open (user action) | `docs/phases/phase-00/verification-report.md` |
| R-12 | Device-matrix coverage (simulator != low-end hardware) | High | High | Mark mobile performance budgets **UNBASELINED** until measured on physical low-end Android & supported iOS devices | Phase 5 / Phase 6 | Open (hardware pending) | `docs/architecture/platform-matrix.md` |
| R-13 | Virtualization / windowing need under real DOM & mobile layout | Medium | High | Deferred `window/` module per `ADR-R03` while proving all 5 readiness invariants (`SiblingAnchor`, `subtree()`, `build_children_range`, lazy `fragments()`, `BlockMetricsCache`); re-evaluate on real Web/mobile 50k–100k scroll benchmarks in Phases 6–8 | Phase 3 / Phase 6–8 | Open (browser/device gate) | `docs/phases/phase-03/adr/ADR-R03-windowing-virtualization-gate.md` |
| R-14 | Assistive-technology screen-reader verification (VoiceOver, TalkBack, NVDA) | Medium | High | `contracts/a11y/semantics.json` verified against dated WAI-ARIA 1.2 / iOS 18 / Android API 35 / Flutter 3.24+ specs (`ADR R05`); live screen-reader runs required in Phases 6–8 | Phase 3 / Phase 6–8 | Open (device/browser pending) | `contracts/a11y/semantics.json` |
| R-15 | Native 32-bit Rust target & long-running libFuzzer campaigns | Low | Medium | Explicit `u32`/`i32` wire types (`ADR R11`) and 784 deterministic in-process fuzz runs pass; install `i686`/`armv7` stdlib and nightly `cargo-fuzz` in CI for multi-hour campaigns | Phase 3 / CI | Open (host toolchain gap) | `crates/ravz-render/fuzz/README.md` |

## Required Corrections for Future Phase 6 & Phase 7 Prompts
1. Keep contracts platform-neutral, with React as the first implementation rather than the contract owner.
2. Separate headless primitives (no CSS, enforced by `checkHeadlessNoCss`) from the styled kit and Complete Editor, requiring the Complete Editor to import only the public composable API.
3. Enforce an uncontrolled-by-default state policy (Rust core owns document state; whole-document controlled props would force full serialization on every keystroke).
4. Require SSR safety (importing `@ravz-sdk/react` must never crash Node/Next.js SSR), bundle-size/tree-shaking budgets, RTL/i18n support, and ADR/ownership discipline.
5. Maintain gated incremental phases rather than a single unverified run.
