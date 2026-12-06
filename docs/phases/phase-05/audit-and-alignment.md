# Phase 05 — Repository Audit, Toolchain Inventory & Alignment (`§2.3`, `§23` Sub-phase 5.0)

**Purpose:** Record the verified state of Phases 0–4, host environment capabilities, API-surface extractor tool evaluation, planning-vs-repository mismatches, and labeled defaults before building `ravz-extension` and the Public API Freeze Candidate.

---

## 1. Verified Phase 0–4 Foundations (`2026-12-02`)

| Phase | Artifact / Crate | Verified Capabilities Relied On by Phase 5 | Engine Changes Needed? |
| --- | --- | --- | --- |
| **Phase 0** | `contracts/`, `tools/arch-check`, `ADRs S01–S10`, `SYS-ADR-001` | `#![forbid(unsafe_code)]`, strict zero-external-dependency rule (`verify-zero-deps.sh`), `codes.json` + `gen-error-codes-rs.mjs`, `verify-contracts.mjs`, `verify-vectors.mjs`, `ADR-S06` version vocabulary, `ADR-S08` panic containment, `ADR-S10` `@generated` drift checks. | None (`EXT-*` and `LIM-EXT-*` registered in `codes.json`). |
| **Phase 1** | [crates/ravz-doc](/crates/ravz-doc/src/lib.rs) | `BlockRegistry` (`register_custom`, `register`, `register_inline_validator`, `UnknownBlockPolicy::PreserveInert`, `validate_schema`, `seal`), `Document::required_extensions()` (`"requiredExtensions"` envelope array), `DocumentMetadata`, `check_integrity`, bounded float-aware JSON parser (`parse_json_bounded`). | **Zero** (`codes_generated.rs` regenerated automatically). |
| **Phase 2** | [crates/ravz-editor](/crates/ravz-editor/src/lib.rs) | `EditorEngine::new_with_extensions`, `Extension` trait (`custom_command_names`, `can_execute_custom_command`, `plan_custom_command`, `normalize_transaction`), `Command::Custom { name, args }` integrated into `CapabilitiesCache` + `RollbackJournal` + `HistoryStack`, `Keymap` / `KeyChord`, `InputRuleSet`, `DecorationSet`, `ChangeSubscriber`, `EditorCheckpoint`. | **Zero.** |
| **Phase 3** | [crates/ravz-render](/crates/ravz-render/src/lib.rs) | `ViewRegistryBuilder` (`with_builtins`, `register(ViewSpec)`, `register_inline_atom`, `build(&BlockRegistry)`), `IslandSpec` with mandatory `IslandFallback` & `A11yRole`, `RenderInput::unknown_marks`, `ReferenceRenderer`. | **Zero.** |
| **Phase 4** | [crates/ravz-api](/crates/ravz-api/src/lib.rs), `bindings/{wasm,uniffi}`, `packages/{wasm,core}`, `native/{ios,android}` | `RavzRuntime`, `EXPORT_MANIFEST`, `CORE_EXPORT_MANIFEST`, `CreateConfig.has_extensions_seam` placeholder, `O(1)` `HandleRegistry`, `EditorSlot` lock-free callback + reentrancy guard, `RavzError`, single-source `tools/codegen/generate.mjs` (TS, Swift, Kotlin, Dart). | Additive Phase 5 extension surface & tier alignment in `ravz-api`, `bindings/{wasm,uniffi}`, `packages/core`, `RavzCore`, `dev.ravz.core`. |

---

## 2. Environment & Candidate Tooling Inventory (`§2.2`, `§12.3`)

Verified on `2026-12-02` on Linux `x86_64` (`Arch Linux`):

- **Installed & Runnable Here:**
  - `rustc 1.100.0` + `rustdoc 1.100.0` + `clippy` + `rustfmt` (stable channel; `wasm32-unknown-unknown` stdlib + `wasm-ld` active in `.cache/rust-wasm-toolchain`).
  - `Node.js v26.13.1` + TypeScript `tsc` (`~/.local/share/pnpm/tsc`).
  - `g++` (C++17 + AddressSanitizer / UndefinedBehaviorSanitizer / LeakSanitizer) + `readelf` + `nm`.
- **Not Installed / Inherited Phase 4 Non-Executed Targets (`§2.3`, `§24.7`):**
  - Nightly Rust (`cargo-fuzz` / `-Z unstable-options --output-format json`): not installed on offline stable host -> fuzz targets run over deterministic PRNG corpora in `cargo test`, with nightly `cargo-fuzz` marked **not executed here**.
  - 32-bit Rust target stdlib (`i686-unknown-linux-gnu` / `armv7`): not installed -> marked **not executed here**.
  - Apple Xcode (`xcodebuild`, `swift`, `swift-api-digester`), Android NDK/Gradle (`assembleRelease`), Dart SDK (`dart analyze`): not installed on this Linux container -> inherited from Phase 4 as **not executed here**.
- **Candidate Public-API Extraction Tools Evaluated (`2026-12-02`, `ADR-X04`):**

| Candidate Tool | License | Current Status (`2026-12-02`) | Verdict under `SYS-ADR-001` (Zero External Deps) |
| --- | --- | --- | --- |
| `cargo-public-api` / `cargo-semver-checks` | MIT / Apache-2.0 | Active external CLI crates (`rustdoc` JSON requires nightly Rust on `cargo-public-api`) | **Not added to repo deps** (requires nightly `rustdoc` JSON + external crate graph); replaced by deterministic pure-Node AST/declaration extractor in `tools/api-snapshot/` verified against `EXPORT_MANIFEST` and compiler checks. |
| `@microsoft/api-extractor` | MIT | Active npm package (~40 transitive npm deps) | **Rejected under zero-npm-dep policy** (`verify-zero-deps.sh`); replaced by `tsc --declaration` `.d.ts` output + `tools/api-snapshot/` TSDoc `@public`/`@experimental`/`@internal` extractor. |
| `swift-api-digester` | Apache-2.0 | Ships with Apple Xcode (macOS only) | Unavailable on Linux CI nodes; `tools/api-snapshot/` parses `public` / `@_spi(Internal)` Swift declarations across `native/ios/Sources/RavzCore/**/*.swift`. |
| Kotlin `binary-compatibility-validator` | Apache-2.0 | Gradle plugin requiring JVM/Android build | Replaced for cross-OS determinism by `tools/api-snapshot/` Kotlin public declaration extractor (`internal` / `@RavzExperimentalApi` / public API across `native/android/ravz-core`). |
| Dart `analyzer` | BSD-3-Clause | Requires Dart SDK | `tools/api-snapshot/` includes a pluggable Dart declaration adapter running today against `tools/codegen/generated/dart/ravz_protocol_types.dart` (ready for `native/flutter` in Phase 9). |

---

## 3. Repository vs Planning Mismatches Recorded (`§2.3`)

1. **`ravz-base` Location:** Lives inside `crates/ravz-doc/src/base` (`Phase 1` consolidation), not a separate crate.
2. **Inward Edge Addition (`§3.2`):** Phase 4 had `ravz-api -> {ravz-render, ravz-editor, ravz-doc}` with an inert `CreateConfig.has_extensions_seam` returning `UNSUPPORTED_CAPABILITY`. Phase 5 introduces `crates/ravz-extension` and adds `ravz-api -> ravz-extension -> {ravz-render, ravz-editor, ravz-doc}` in `tools/arch-check/allowed-edges.json`, activating `CreateConfig.extensions` and extension runtime queries.
3. **Closed `ravz_doc::Mark` Enum vs Extension Marks (`§9.1`):** `ravz_doc::richtext::Mark` is a closed 8-variant enum (`Bold`, `Italic`, `Underline`, `Strikethrough`, `InlineCode`, `Link`, `TextColor`, `Highlight`), whereas `InlineSegment::InlineNode` supports arbitrary namespaced custom inline atoms (`vendor.mention`, `vendor.badge`) with validated `InlineAttrs`. To preserve **zero engine modifications** to `ravz-doc`/`ravz-editor`/`ravz-render`, `ravz-extension` supports:
   - Full custom blocks (`BlockSpec`) and custom inline atoms (`InlineSpec`) directly in the schema;
   - Declarative `MarkSpec` contributions (`excludes`, `inclusive`, canonical mark ordering across extensions, and semantic alias/projection onto parameterized marks or `RenderInput::unknown_marks` preservation), documented transparently in `ADR-X02`.
4. **Snapshot Contract Directory (`§5`):** Placed at `contracts/api/{tiers.json, deprecations.json, snapshots/<lang>/}` as contract-governed artifacts checked by `tools/api-snapshot/verify-snapshots.mjs`.

---

## 4. Labeled Recommended Defaults (`§23` Sub-phase 5.0)

Proceeding on the following explicitly labeled architecture defaults (all additive and overridable):

1. **[Default-D1] Minimum v1 Host Languages Supporting T2 Handlers:** Rust (`ravz-api`), TypeScript (`@ravz/core` over `@ravz/wasm`), and Native C-ABI (`ravz-uniffi`, consumed by Swift `RavzCore`, Kotlin `dev.ravz.core`, and C++17 harnesses). T1 declarative contributions are **Stable candidates**; T2 host-handler registration ships as **Experimental** (`§15.1`, `ADR-X06`).
2. **[Default-D2] Dart & React Native Surface Timing:** Snapshot `tools/codegen/generated/dart/ravz_protocol_types.dart` now via the Dart adapter; defer full Flutter (`native/flutter`, Phase 9) and `ravz-api`-backed React Native (`Phase 8`) package snapshots until those surfaces ship (`§2.3`, `§12.3`).
3. **[Default-D3] Public API Stability Promise Timing:** Current release is pre-1.0 (`0.1.0`). Committed `contracts/api/snapshots/*` establish the **Public API Freeze Candidate** now (any `stable` symbol change requires an ADR + `tiers.json` + `docs/api-review-log.md` entry); contractual SemVer 2.0 compatibility begins at **Public Beta (`Phase 11`)** (`§13.1`, `ADR-X05`).
4. **[Default-D4] Reserved First-Party Namespaces:** `ravz.*`, `ravz-*`, `core.*`, and `inline.*` are reserved for first-party SDK use; third-party extensions claiming them are rejected with `EXT-002` / `EXT-009` (`§7.1`, `§7.2`).
