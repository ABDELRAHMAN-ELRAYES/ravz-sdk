# Phase 05 — Extension Host & Public API Freeze Candidate (`ravz-extension`)

> **Status:** **Implemented** (`crates/ravz-extension`, `crates/ravz-api/src/ext_bridge.rs`, `crates/ravz-conformance/src/targets/ext.rs`, `bindings/wasm`, `bindings/uniffi`, `packages/core/src/extensions.ts`, `contracts/schemas/v1/{extension,api}/`, `contracts/vectors/extension/`, `contracts/api/`, `tools/api-snapshot/`, `apps/example-extension/`, `tests/security/hostile-inputs/extension-corpus.json`, `tests/perf/harness/extension/bench_extensions.mjs`).
> **Freeze-Candidate vs Contractual SemVer Lock ([ADR-X04](adr/ADR-X04-api-tiers-and-snapshot-guard.md), [ADR-X05](adr/ADR-X05-compatibility-extension-api-version-and-deprecation.md)):** All `182` exported symbols across the `5` shipped language surfaces (`rust`, `typescript`, `swift`, `kotlin`, `dart`) are tiered and snapshot-locked as the `0.1.0` **Public API Freeze Candidate** (`[Default-D3]`); external contractual SemVer 2.0 lock (`public-beta-semver-locked`) begins at Public Beta (`Phase 11`).
> **Host-Blocked Verification:** Native macOS/iOS `RavzCoreFFI.xcframework` + `swift test`, Android NDK cross-compile + Gradle/R8 device runs, 32-bit Rust targets, and nightly `cargo-fuzz` libFuzzer campaigns are documented honestly in [verification-report.md](verification-report.md).

## Context

**What this phase is:** Phase 05 builds the **Extension Host (`crates/ravz-extension`)** and establishes **Mechanical Public API Governance (`contracts/api/`, `tools/api-snapshot/`)** across every shipped language surface. Sitting between the Phase 04 public facade (`crates/ravz-api`) and the Phase 01–03 Rust engines (`ravz-doc`, `ravz-editor`, `ravz-render`), it defines how third-party developers extend Ravz without forking the SDK—and freezes what Ravz promises at its public boundary.

**What it does:** Phase 05 validates untrusted JSON extension manifests under strict `ExtensionLimits`, resolves extension dependency graphs deterministically regardless of registration order, drives a total 8-state lifecycle state machine with atomic staged activation, binds 9 bounded contribution points into the existing engines with **zero engine source modifications**, isolates `T2` host-handler faults behind lock-free callbacks and a rolling circuit-breaker quarantine (`EXT-020`), proves byte-identical behavior across Rust, WebAssembly (`@ravz/core`), and Native C-ABI (`ravz-uniffi`) over `25` conformance vectors, locks `stable` / `experimental` / `internal` public API snapshots across 5 languages, and executes an end-to-end cross-language deprecation proof.

---

## 1. Phase 05 Package Index

| Document | Scope | Status |
| --- | --- | --- |
| [README.md](README.md) | Subsystem inventory, zero-engine-edit `StagedPlanSlot` architecture, `T2` lock-free quarantine dataflow, state model, and 5-language API governance pipeline (5 inline Mermaid diagrams) | **Implemented** |
| [specification.md](specification.md) | Normative manifest/compatibility/resolution algorithms, 8-state lifecycle & conflict rules, all 9 contribution contracts, Thompson NFA matcher, wire framing, persistence interplay, SemVer diff classifier, and `EXT-001`..`EXT-022` / `LIM-EXT-*` catalog (5 inline Mermaid diagrams) | **Implemented** |
| [operations-and-testing.md](operations-and-testing.md) | CLI & CI verification commands, fault/quarantine/drift recovery runbook, `ExtensionLimits` ceilings, measured `0`/`1`/`10`/`64`-extension benchmarks, and oracle/fuzz/guard/hostile test matrices (1 inline Mermaid diagram) | **Implemented** |
| [verification-report.md](verification-report.md) | Sub-phase 5.0 audit & `[Default-D1..D4]` alignments, defects caught during verification, and executed vs host-blocked gate matrix | **Implemented** |
| [adr/README.md](adr/README.md) | Phase 05 Architecture Decision Records (`ADR-X01` through `ADR-X07`) | **Implemented** |
| [audit-and-alignment.md](audit-and-alignment.md) & [spike-handler-boundary.md](spike-handler-boundary.md) | Pre-implementation boundary audit and `T2` lock-free callback spike | **Implemented** |

---

## 2. Architectural Principles & Scope Boundaries

- **Fault Containment, Not an Untrusted-Code Sandbox ([ADR-X03](adr/ADR-X03-extension-trust-model.md)):** `ExtensionHost` validates manifests and proposals, prevents re-entrancy (`EXT-016`), catches panics and foreign host exceptions (`BND-011`), and quarantines misbehaving extensions (`EXT-020`). It is **not** a process/OS sandbox for malicious code, and manifest `capabilities` are **contribution declarations** (`EXT-007`), **never** security permissions.
- **Zero Engine Modifications via Public Seams ([ADR-X02](adr/ADR-X02-contribution-contracts-and-linear-matcher.md)):** `T1` templates, `T2` validated handler proposals, and extension input rules commit through `DeclarativeTemplateBridge` (`StagedPlanSlot`) over `ravz_editor::plugins::Extension` and `EditorEngine::dispatch_command`. Custom `NodeView`s register directly into `ravz_render::ViewRegistryBuilder`. Zero lines of `crates/ravz-editor`, `crates/ravz-render`, or `crates/ravz-doc` (excluding generated `codes_generated.rs`) were modified—mechanically enforced in `make check`.
- **Pure-`std` Deterministic Core (`SYS-ADR-001`):** `crates/ravz-extension` and `crates/ravz-api` enforce `#![forbid(unsafe_code)]`, depend exclusively on inward workspace crates and Rust `std`, ban `.unwrap()` / `.expect()` / `panic!()` in library code, and import zero OS/time/IO APIs.
- **Nothing Is Stable by Accident ([ADR-X04](adr/ADR-X04-api-tiers-and-snapshot-guard.md)):** Every exported symbol across `ravz-api` (Rust), `@ravz/core` (TypeScript), `RavzCore` (Swift), `dev.ravz.core` (Kotlin), and `ravz_protocol_types` (Dart) carries an explicit tier (`stable`, `experimental`, `internal`) verified against `contracts/api/tiers.json`, committed `.snapshot.json` files, and [docs/api-review-log.md](../../api-review-log.md).

### Diagram 1 — Inward Crate, Binding, Reference Extension & Governance Structure

```mermaid
flowchart TD
    subgraph Governance["API Governance & Contracts (contracts/ + tools/api-snapshot/)"]
        ExtSchemas["schemas/v1/extension/ (5 Draft 2020-12 Schemas)"]
        ApiSchemas["schemas/v1/api/ (tiers, deprecations, snapshot Schemas)"]
        TiersReg["api/tiers.json + deprecations.json + 5 Language Snapshots"]
        ExtVecs["vectors/extension/ (25 Conformance Vectors)"]
        SnapGuard["tools/api-snapshot/ (Extractors, SemVer Classifier, Dry-Run Proof)"]
    end

    subgraph Consumers["Reference Extensions & Host Surfaces"]
        RefExts["apps/example-extension/ (acme.alert, acme.timestamp, acme.badge, test.fault_pack)"]
        LangWrappers["@ravz/core (TS) | RavzCore (Swift) | dev.ravz.core (Kotlin) | Dart Types"]
    end

    subgraph Carriers["Thin Narrow FFI Carriers (bindings/* -> ravz-api ONLY)"]
        Wasm["bindings/wasm (ravz-wasm + WasmExtensionShim)"]
        Uniffi["bindings/uniffi (ravz-uniffi + NativeExtensionShim)"]
    end

    subgraph FacadeAndExt["Public Facade & Extension Host (#![forbid(unsafe_code)], Pure std)"]
        Api["crates/ravz-api (RavzRuntime + ext_bridge.rs)"]
        ExtHost["crates/ravz-extension (ExtensionHost, Registries, Thompson NFA, Quarantine)"]
    end

    subgraph Engines["Unmodified Upstream Engines (Phases 01-03)"]
        Render["crates/ravz-render (ViewRegistry, PlaceholderDescriptor)"]
        Editor["crates/ravz-editor (EditorEngine, plugins::Extension, Undo/Redo)"]
        Doc["crates/ravz-doc (Document, BlockRegistry, UnknownBlockPolicy)"]
    end

    RefExts --> LangWrappers
    LangWrappers --> Wasm & Uniffi
    Wasm & Uniffi --> Api
    Api --> ExtHost & Render & Editor & Doc
    ExtHost --> Render & Editor & Doc
    Render --> Editor --> Doc
    SnapGuard -. "verifies 182 symbols" .-> TiersReg
    Api & LangWrappers -. "governed by" .-> SnapGuard
```

---

## 3. Subsystem Inventory

| Path | Responsibility & Owned State | Key Types / Entrypoints | Tier / Scope | Status |
| --- | --- | --- | --- | --- |
| [limits.rs](../../../crates/ravz-extension/src/limits.rs) | Bounded manifest, JSON depth, collection, string, template-step, and `10 ms` handler call ceilings | `ExtensionLimits` | `stable` (`ravz-api`) | **Implemented** |
| [diagnostics.rs](../../../crates/ravz-extension/src/diagnostics.rs) | Pointer-sized (`8 B` boxed) structured extension diagnostic carrying `Code`, `Severity`, `extension`, `contribution`, `related_extension` | `ExtDiag`, `Severity` | Crate-public (`ext_bridge` maps to `ApiError`) | **Implemented** |
| [compat.rs](../../../crates/ravz-extension/src/compat.rs) | `SemVer` & `VersionRange` parser (`^`, `~`, `>=`, `<`, space-separated comparators) against `CURRENT_EXTENSION_API_VERSION = "1.0.0"` | `SemVer`, `VersionRange`, `CURRENT_EXTENSION_API_VERSION` | `stable` | **Implemented** |
| [manifest.rs](../../../crates/ravz-extension/src/manifest.rs) | Hostile-safe manifest parser, reserved namespace check (`EXT-002`/`EXT-009`), capability check (`EXT-007`), experimental opt-in (`EXT-008`), canonical SHA-256 `content_hash` | `ExtensionManifest`, `Capability`, `PlatformTarget`, `DependencySpec` | `stable` | **Implemented** |
| [resolve.rs](../../../crates/ravz-extension/src/resolve.rs) | Order-independent Kahn topological dependency resolver with `(priority DESC, id_ascii ASC)` priority queue and cycle reporting (`EXT-006`) | `resolve_extensions`, `ResolvableExtension`, `ResolutionPlan` | Internal engine | **Implemented** |
| [lifecycle.rs](../../../crates/ravz-extension/src/lifecycle.rs) | Total 8-state lifecycle state machine validating every legal `(ExtensionState, LifecycleTransition)` pair (`EXT-015` on illegal move) | `ExtensionState`, `LifecycleTransition`, `ExtensionStatus` | `stable` | **Implemented** |
| [conflicts.rs](../../../crates/ravz-extension/src/conflicts.rs) | Deterministic `Strict` vs `Lenient` collision tracker across schema kinds, commands, keymaps, input rules, UI items, and node views (`EXT-009`, `EXT-010`) | `ConflictPolicy`, `ConflictTracker` | `stable` | **Implemented** |
| [isolation.rs](../../../crates/ravz-extension/src/isolation.rs) | Rolling 16-call window circuit breaker (`>= 3` fault weight -> `Quarantined` / `EXT-020`), `5,000 µs` post-return budget check (`EXT-014`), explicit `reenable()` reset | `IsolationConfig`, `ExtensionFaultTracker` | Internal engine | **Implemented** |
| [handlers.rs](../../../crates/ravz-extension/src/handlers.rs) | `T2` host-handler port contract, read-only `HandlerContext`, validated `ProposedOp` enum, `CommitEventView`, and `HandlerFault` | `HandlerPort`, `HandlerContext`, `ProposedOp`, `HandlerOutcome`, `HandlerCallReturn`, `HandlerFault` | `experimental` | **Implemented** |
| [contributions/](../../../crates/ravz-extension/src/contributions/mod.rs) | Schema (`AssembledSchema`, `schema_fingerprint`, `canonical_mark_order`), `T1` `CommandTemplate`, `KeyChord` (`Mod`), `O(W*N)` Thompson NFA `LinearPattern`, `ResolvedUiItem`, `NodeView`, `Events`, `Decorations` | `assemble_schema`, `CommandTemplate`, `KeybindingRegistry`, `InputRuleRegistry`, `UiItemRegistry`, `bind_node_views` | Mixed (`T1` `stable`, `T2` `experimental`) | **Implemented** |
| [registry.rs](../../../crates/ravz-extension/src/registry.rs) | `ExtensionHost` coordinator, `StagedPlanSlot` (`DeclarativeTemplateBridge`), atomic staged activation, `DOGFOOD_BUILTINS_MANIFEST_JSON`, persistence stamping | `ExtensionHost`, `ExtensionHandle`, `PreparedCommandCall`, `DOGFOOD_BUILTINS_MANIFEST_JSON` | `ExtensionHandle` `stable`; dogfood `experimental` | **Implemented** |
| [testing/mod.rs](../../../crates/ravz-extension/src/testing/mod.rs) & [fuzz/targets.rs](../../../crates/ravz-extension/fuzz/targets.rs) | `NaiveLifecycleOracle`, `NaiveResolutionOracle`, `NaiveConflictOracle`, `StandardTestHandlerPack`, and 6 deterministic fuzz targets | `StandardTestHandlerPack`, `fuzz_*` | Testing / Dev-only | **Implemented** |
| [ext_bridge.rs](../../../crates/ravz-api/src/ext_bridge.rs) | Bridges `ExtensionHost` & `HostExtensionService` into `RavzRuntime` (`9` `ProtocolRequest` kinds, unlocked `invoke_unlocked_callback`, canonical query encoders) | `HostExtensionService`, `RustExtensionPortRegistry`, `WireExtensionHandlerPort` | `experimental` (`T2` port); wire protocol `stable` | **Implemented** |
| [extensions.ts](../../../packages/core/src/extensions.ts) | `defineExtension` (prototype-pollution & float/NUL/surrogate guard), `createExtensionHandlerCallbacks`, and JS `StandardTestHandlerPack` | `defineExtension`, `createExtensionHandlerCallbacks`, `ExtensionHandlerPort` | `defineExtension` `stable`; `T2` `experimental` | **Implemented** |
| `tools/api-snapshot/*.mjs` | 5-language surface extractors, tier/leak/drift verifier, SemVer diff classifier, 8 negative guard fixtures, executed deprecation dry-run, and API doc generator | `generate-snapshots.mjs`, `verify-snapshots.mjs`, `test-snapshot-guards.mjs`, `test-deprecation-dry-run.mjs`, `generate-api-docs.mjs` | CI / Tooling | **Implemented** |
| [apps/example-extension/](../../../apps/example-extension/src/index.ts) | 3 reference extensions (`acme.alert`, `acme.timestamp`, `acme.badge`) + `test.fault_pack` + zero-engine-edit mechanical acceptance suite | `acmeAlertExtension`, `acmeTimestampExtension`, `acmeBadgeExtension`, `testFaultPackExtension` | Reference App (`@ravz/core` public API only) | **Implemented** |

---

## 4. Extension Execution, Quarantine & Public API Governance Dataflow

### Diagram 2 — Registration, Order-Independent Resolution & Atomic Staged Activation

```mermaid
flowchart LR
    In["CreateConfig.extensions[] (JSON or Object)"] --> Parse["ExtensionManifest::parse_json (ExtensionLimits, EXT-001..004, EXT-007..009)"]
    Parse --> Idemp{"Same (id, content_hash, handler_id)?"}
    Idemp -->|"Identical"| Noop["Idempotent No-Op"]
    Idemp -->|"Different content/handler"| Err003["Reject EXT-003"]
    Idemp -->|"New"| Graph["Kahn Topological Sort + Heap (priority DESC, id_ascii ASC)"]
    Graph -->|"Missing dep / Cycle"| ErrDep["Reject EXT-005 / EXT-006"]
    Graph -->|"Resolved"| Stage["Stage Schema + Views + Commands + Keymaps + InputRules + UI Items"]
    Stage --> Conflict{"Collision under ConflictPolicy?"}
    Conflict -->|"Strict"| Rollback["Abort & Discard Staged Registries (EXT-009 / EXT-010)"]
    Conflict -->|"Lenient"| WarnSkip["Keep Higher-Priority Winner + Record Warning ExtDiag"]
    Conflict -->|"Clean"| Commit["Swap Active Registries + Freeze schemaFingerprint & canonicalMarkOrder"]
    WarnSkip --> Commit
```

### Diagram 3 — Lock-Free `T2` Host Handler Execution & Rolling Quarantine Sequence

```mermaid
sequenceDiagram
    participant Host as Host App (@ravz/core / Swift / Kotlin / C-ABI)
    participant Carrier as ravz-wasm / ravz-uniffi Shim
    participant Slot as EditorSlot (crates/ravz-api)
    participant Ext as ExtensionHost (crates/ravz-extension)
    participant Eng as EditorEngine (crates/ravz-editor)

    Host->>Carrier: call(handle, ext_command "acme.timestamp.insert")
    Carrier->>Slot: Acquire Mutex -> prepare_command_execution (capture immutable HandlerContext)
    Slot->>Slot: Release Mutex & set in_callback = true (BND-007)
    Slot->>Carrier: invoke_unlocked_callback -> HostExtensionService::invoke_handler_json
    alt Host handler re-enters same handle
        Host->>Slot: call(sameHandle, ...)
        Slot-->>Host: Immediate Err(REENTRANT_CALL) — zero deadlock (BND-008)
        Carrier-->>Slot: { status: "fault", faultKind: "reentrant" } -> EXT-016
    else Host handler throws JS/C++ exception
        Carrier-->>Slot: Catch at FFI boundary -> { status: "fault", faultKind: "threw" } (BND-011)
    else Host handler returns ProposedOp[]
        Carrier-->>Slot: { status: "propose", ops: [...], elapsedUs }
    end
    Slot->>Slot: Re-acquire Mutex & clear in_callback
    Slot->>Ext: finish_handler_command (validate ProposedOps against schema & budget)
    alt Valid Proposal
        Ext->>Eng: Stage into StagedPlanSlot -> dispatch_command (atomic undoable commit)
        Eng-->>Host: BatchResult (status: "ok", PatchOps + SliceFlags)
    else Fault / Invalid Proposal (>= 3 fault weight in 16-call rolling window)
        Ext->>Ext: Quarantine extension (state = Faulted, emit EXT-020; editor & siblings unaffected)
        Ext-->>Host: BatchResult (status: "rejected", code: EXT-012..016 / EXT-020)
    end
```

### Diagram 4 — `ExtensionHost`, Contribution Registries & Bridge Class Model

```mermaid
classDiagram
    class ExtensionHost {
        -ExtensionLimits limits
        -ConflictPolicy conflict_policy
        -PlatformTarget platform
        -BTreeMap~String, RegisteredEntry~ entries
        -Vec~String~ resolved_order
        -AssembledSchema assembled_schema
        -KeybindingRegistry keymaps
        -InputRuleRegistry input_rules
        -UiItemRegistry ui_items
        -Vec~ExtDiag~ diagnostics
        +register_manifest(ExtensionManifest, Option~Arc~dyn HandlerPort~~) Result
        +activate_all() Result
        +deactivate(ext_id) Result
        +reenable(ext_id) Result
        +prepare_command_execution(cmd_id, args, doc, sel, mode) Result
        +finish_handler_command(call, HandlerCallReturn, engine) Result
    }
    class RegisteredEntry {
        +ExtensionManifest manifest
        +ExtensionState state
        +Option~Arc~dyn HandlerPort~~ handler_port
        +ExtensionFaultTracker fault_tracker
    }
    class DeclarativeTemplateBridge {
        -StagedPlanSlot staged_slot
        +execute_custom_command(name, args, state) Result~Vec~DocOp~~
        +evaluate_input_rules(block_id, text, cursor) Option~Vec~DocOp~~
    }
    class HostExtensionService {
        <<interface>>
        +handler_identity(extension_id) Option~String~
        +invoke_handler_json(request_json) Result~String, String~
    }

    ExtensionHost *-- RegisteredEntry : owns 0..64
    ExtensionHost --> DeclarativeTemplateBridge : stages validated ops into
    HostExtensionService <|.. WireExtensionHandlerPort : adapts WASM / C-ABI callbacks
    RegisteredEntry o-- HostExtensionService : optional T2 port
```

### Diagram 5 — Five-Language Public API Tier, Snapshot & Deprecation Guard Pipeline

```mermaid
flowchart LR
    Sources["Shipped Public Surfaces (Rust ravz-api | TS @ravz/core | Swift RavzCore | Kotlin dev.ravz.core | Dart Types)"]
    Extract["extractors.mjs (Rust AST/Impl + tsc --declaration Graph + Swift/Kotlin/Dart Parsers)"]
    Tiers["contracts/api/tiers.json & deprecations.json"]
    Snaps["contracts/api/snapshots/{rust,typescript,swift,kotlin,dart}/public-api.snapshot.json"]
    Verify["verify-snapshots.mjs (Tier Agreement + 0 Leak Check + SemVer Diff Classifier)"]
    ReviewLog["docs/api-review-log.md & Generated docs/api/*.md"]

    Sources --> Extract
    Extract --> Verify
    Tiers --> Verify
    Snaps --> Verify
    ReviewLog --> Verify
    Verify -->|"Any unreviewed stable diff, leak, or tier mismatch"| FailCI["Fail CI (API_CHANGE / TOOLING_DRIFT / THIRD_PARTY_TYPE_LEAK)"]
    Verify -->|"0 drift, 100% agreement"| DocsGen["generate-api-docs.mjs --check (Stable vs Experimental separated, Internal omitted)"]
```

---

## 5. Cross-Phase Seams

- **Upstream (`Phases 01–04`):** Consumes `ravz_doc::{BlockRegistry, Document, UnknownBlockPolicy}`, `ravz_editor::{EditorEngine, plugins::Extension}`, `ravz_render::{ViewRegistryBuilder, ViewSpec, PlaceholderDescriptor}`, and `ravz_api::{RavzRuntime, EditorSlot}` without modifying upstream engine crates.
- **Downstream (`Phases 06–11`):**
  - **Phase 06–07 (Web DOM & Complete Editor):** Consumes `editor.queryUiItems()`, `editor.resolveKeymap()`, `defineExtension()`, and `RenderTree` projections of custom `NodeView`s to render extension blocks, slash items, and toolbar buttons automatically.
  - **Phase 08–09 (iOS, Android, React Native & Flutter):** Consumes `RavzEditor.queryExtensions()`, `queryUiItems()`, `executeExtensionCommand()`, and `RavzHostServicesVTable.{on_ext_identity, on_ext_handler}` over the identical wire protocol; Phase 09 expands Dart snapshots from protocol types (`[Default-D2]`) to full `dart:ffi` runtime classes.
  - **Phase 11 (Public Beta & 1.0 Release):** Flips `contracts/api/tiers.json` `freezeStatus` from `"freeze-candidate"` to `"public-beta-semver-locked"` (`[Default-D3]`).
