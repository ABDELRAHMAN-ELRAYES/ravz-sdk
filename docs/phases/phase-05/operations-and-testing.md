# Phase 05 — Operations, Resource Ceilings, Benchmarks & Testing Runbook

---

## 1. Developer & CI Verification Commands

| Gate | Command | What It Verifies |
| --- | --- | --- |
| **Full Repository Gate** | `make check && make bench` | Runs all schema/contract checks, codegen & API snapshot/doc drift guards, negative guard fixtures, executed deprecation dry-run, zero-dep audit, `clippy -D warnings`, architecture DAG, `147` conformance vectors across Rust/WASM/C-ABI, ASan/LSan suites, reference extensions, hostile corpora, and release benchmarks. |
| **Extension Host Unit, Oracle & Fuzz Suite** | `cargo test -p ravz-extension` | Runs `11` suites covering manifest limits, compatibility, topological tie-breaking, 8-state lifecycle, `Strict`/`Lenient` conflicts, Thompson NFA `linear` rules, quarantine, `3` naive oracles, and `6` deterministic PRNG fuzz targets. |
| **Cross-Binding WASM Extension Suite** | `node --import ./tests/conformance/support/register-ts-resolve.mjs --test tests/conformance/wasm/phase5_extensions_wasm.test.mjs` | Runs all `25` `ext` vectors through `@ravz/core` + `@ravz/wasm` (asserting byte-identical output vs Rust `emit_ext_report`), prototype-pollution checks, live JS `EXT-016` re-entrancy, and `10,000` cycles (`0 B` linear-memory growth). |
| **Cross-Binding Native C-ABI ASan/LSan Suite** | `make phase4-bindings-check` | Compiles `phase5_extension_cabi_test.cpp` with `-fsanitize=address,undefined` (`ASAN_OPTIONS=detect_leaks=1`) against `libravz_uniffi.so`; verifies `25/25` `ext` vectors byte-for-byte, live C-ABI `EXT-016`, C++ exception containment, and `10,000` leak-free handler cycles. |
| **API Snapshot, Negative Guards & Deprecation Proof** | `node tools/api-snapshot/verify-snapshots.mjs && node tools/api-snapshot/test-snapshot-guards.mjs && node tools/api-snapshot/test-deprecation-dry-run.mjs` | Verifies `182` tiered symbols across 5 surfaces, proves all `8` guard rules fail on violating sandboxes, and executes the 5-language deprecation lifecycle (including real `rustc` `deprecated` compiler warning). |
| **Reference Extensions & Zero-Engine-Edit Proof** | `node --import ./tests/conformance/support/register-ts-resolve.mjs --test apps/example-extension/test-reference-extensions.mjs` | Exercises `acme.alert`, `acme.timestamp`, `acme.badge`, and `test.fault_pack` via public `@ravz/core` only + mechanical `git status` proof of `0` engine modifications. |
| **Extension Performance Benchmark Suite** | `node --import ./tests/conformance/support/register-ts-resolve.mjs tests/perf/harness/extension/bench_extensions.mjs` | Measures `0`, `1`, `10`, and `64` extensions, `T1` vs `T2` command latency, and `100 B`–`10,000 B` linear input-rule scaling against [phase5-extension-baseline.json](../../../tests/perf/baselines/phase5-extension-baseline.json). |

---

## 2. Failure, Quarantine, Persistence & API Drift Playbook

### Diagram 1 — Extension Quarantine, Unknown-Block Persistence & API Snapshot Drift Playbook

```mermaid
flowchart LR
    Incident["Runtime Diagnostic or CI Failure"] --> Category{"Code / Failure Class"}
    Category -->|"EXT-020 (Extension Quarantined)"| Quar["Inspect queryExtensions().diagnostics -> fix T2 handler bug -> call editor.reenableExtension(id)"]
    Category -->|"EXT-017 (Post-Create Schema Registration)"| Reconf["Export documentJson -> createEditor({ documentJson, extensions: nextSet }) -> dispose old editor"]
    Category -->|"EXT-018 / EXT-019 (Missing Ext or Version Skew)"| Persist["Open with preserveUnknownBlocks: true (renders Placeholder, 0 data loss) -> reload with matching extension"]
    Category -->|"API_CHANGE / MISSING_REVIEW_LOG_ENTRY"| ApiRev["Record review in docs/api-review-log.md -> run generate-snapshots.mjs & generate-api-docs.mjs"]
    Category -->|"TOOLING_DRIFT"| ToolSync["Align pinned tsc 4.9.5 / extractorVersion and regenerate snapshots cleanly"]
```

---

## 3. Default `ExtensionLimits` & `IsolationConfig` Ceilings (`limits.rs`, `isolation.rs`)

| Parameter | Default Ceiling | Registered Code / Action on Violation |
| --- | ---: | --- |
| `max_extensions` | `64` registered extensions / editor | `LIM-EXT-EXTENSIONS` (rejected before registration) |
| `max_manifest_bytes` | `262,144 B` (`256 KiB`) | `LIM-EXT-MANIFEST-BYTES` (checked before JSON parse) |
| `max_json_depth` | `16` JSON nesting levels | `LIM-EXT-DEPTH` (iterative bounded parser, zero recursion) |
| `max_contributions_per_kind` | `128` items per contribution array | `LIM-EXT-CONTRIBUTIONS` |
| `max_string_bytes` | `256 B` (NUL-free UTF-8) | `LIM-EXT-STRING` |
| `max_template_steps` | `16` declarative steps / command | `LIM-EXT-TEMPLATE-STEPS` |
| `max_pattern_bytes` | `128 B` input-rule expression | `LIM-EXT-PATTERN` |
| `max_pattern_window` | `64 B` UTF-8 trailing caret window | Bounded slice (`O(W * N)` Thompson NFA, zero backtracking) |
| `max_input_rules_total` | `256` active input rules | `LIM-EXT-CONTRIBUTIONS` |
| `max_dependency_depth` / `max_dependencies` | `16` depth / `32` deps per manifest | `LIM-EXT-DEPENDENCIES` |
| `max_handlers` | `32` named `T2` handlers / manifest | `LIM-EXT-HANDLERS` |
| `max_ui_items` | `256` resolved UI items | `LIM-EXT-CONTRIBUTIONS` |
| `max_diagnostics` | `1,024` retained `ExtDiag` entries | `LIM-EXT-DIAGNOSTICS` (bounded ring/cap) |
| `IsolationConfig.handler_budget_us` | `5,000 µs` (`5 ms` provisional) | Post-return `EXT-014` warning + `+1` rolling fault weight |
| `IsolationConfig.{window_size, quarantine_threshold}` | `3` faults in `16` invocations | Transitions extension to `Faulted` (`quarantined: true`) + emits `EXT-020` |

---

## 4. Measured Performance Baselines (`Linux x86_64`, Release WASM `@ravz/core`)

Recorded in [phase5-extension-baseline.json](../../../tests/perf/baselines/phase5-extension-baseline.json):

| Workload / Metric | `0` Exts | `1` Ext | `10` Exts | `64` Exts (Max) | Notes |
| --- | ---: | ---: | ---: | ---: | --- |
| **Keystroke (`insert_text`) Median** | `130.8 µs` (cold JIT) | `84.2 µs` | `79.8 µs` | `85.4–92.9 µs` | `1` boundary crossing; zero-allocation `0`-ext fast path |
| **Keymap Lookup (`resolve_keymap`) Median** | `65.1 µs` | `66.8 µs` | `69.4 µs` | `74.2 µs` | Deterministic priority-ordered table lookup |
| **`T1` Declarative vs `T2` Host-Handler Command** | — | `77.7 µs` (`T1`) / `96.8 µs` (`T2`) | — | — | `T2` adds `+19.1 µs` for lock-free WASM callback round-trip |
| **Adversarial Linear NFA (`a+b+c!` on `100 B` / `1 KB` / `10 KB`)** | — | `88 µs` / `134 µs` / `505.7 µs` | — | — | Strictly linear `O(W * N)`, zero catastrophic backtracking |
| **Release Binary Sizes** | `ravz_wasm.wasm`: `1,310,307 B` | `libravz_ffi.so` (stripped): `1,327,904 B` (`< 1.5 MiB` `REL-001`) | `10,000`-cycle leak delta: **`0 B`** (WASM & ASan/LSan) | | |

---

## 5. Test, Oracle, Fuzz, Guard & Hostile Corpus Matrix

| Layer | File / Suite | What Is Proven |
| --- | --- | --- |
| **Naive Reference Oracles** | [testing/mod.rs](../../../crates/ravz-extension/src/testing/mod.rs), [extension_host_tests.rs](../../../crates/ravz-extension/tests/extension_host_tests.rs) | `NaiveLifecycleOracle` (`8 x 7` transition matrix), `NaiveResolutionOracle` (permutation invariance across random DAGs), and `NaiveConflictOracle` (`Strict` vs `Lenient` equivalence). |
| **In-Process Fuzz Targets (`6`)** | [fuzz/targets.rs](../../../crates/ravz-extension/fuzz/targets.rs) | `fuzz_parse_manifest`, `fuzz_version_range`, `fuzz_linear_pattern_no_hang`, `fuzz_dependency_resolution`, `fuzz_template_execution`, and `fuzz_handler_proposal_validation` over deterministic PRNG corpora (`0` panics). |
| **Cross-Binding `ext` Vectors (`25`)** | `contracts/vectors/extension/**`, [ext.rs](../../../crates/ravz-conformance/src/targets/ext.rs), [phase5_extensions_wasm.test.mjs](../../../tests/conformance/wasm/phase5_extensions_wasm.test.mjs), [phase5_extension_cabi_test.cpp](../../../tests/conformance/native-host/phase5_extension_cabi_test.cpp) | `25` vectors across 7 subdirectories (`manifest-and-compat`, `lifecycle`, `resolution`, `schema-and-persistence`, `contributions`, `conflicts`, `fault-and-quarantine`) + negative wrong-target failure test (`verify_deliberate_wrong_ext_target_fails`). |
| **Negative API Snapshot Guards (`8`)** | [test-snapshot-guards.mjs](../../../tools/api-snapshot/test-snapshot-guards.mjs) | Proves isolated sandbox violations fail with `UNANNOTATED_PUBLIC_SYMBOL`, `ADDITIVE_STABLE`, `MISSING_REVIEW_LOG_ENTRY`, `BREAKING_REMOVAL`, `BREAKING_SIGNATURE_CHANGE`, `TIER_MISMATCH`, `THIRD_PARTY_TYPE_LEAK`, `INTERNAL_TYPE_IN_STABLE_SIG`, and `TOOLING_DRIFT`. |
| **Executed Deprecation Dry-Run** | [test-deprecation-dry-run.mjs](../../../tools/api-snapshot/test-deprecation-dry-run.mjs) | Exercises `0.1.0 -> 0.2.0 (deprecate across 5 langs + real rustc warning) -> 1.1.0 (premature removal blocked) -> 2.0.0 (planned major removal)`. |
| **Hostile Extension Corpus (`14`)** | [extension-corpus.json](../../../tests/security/hostile-inputs/extension-corpus.json), [hostile_extension_corpus.test.mjs](../../../tests/conformance/wasm/hostile_extension_corpus.test.mjs) | Duplicate keys, floats, `__proto__`/`constructor`, NUL bytes (`LIM-EXT-STRING`), `ravz.spoof` (`EXT-002`), `core.paragraph` hijack (`EXT-009`), undeclared caps (`EXT-007`), missing `usesExperimental` (`EXT-008`), ReDoS `(a+)+$` (`EXT-008`), `^9.0.0` (`EXT-004`), `270 KB` (`LIM-EXT-MANIFEST-BYTES`), depth `40` (`LIM-EXT-DEPTH`), and 2-node cycle (`EXT-006`). |
