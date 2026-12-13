# Ravz SDK — System Architecture

## 1. Product Purpose & Subsystem Implementation Matrix

`ravz-sdk` is an embeddable, cross-platform block-based document editor SDK engineered around a single **pure-Rust `std` core** (`zero` external Rust or runtime npm dependencies). Host applications own persistence, databases, authentication, workspaces, and network transport (`SYS-ADR-002`); `ravz-sdk` owns canonical document structure, editing transactions, undo/redo history, platform-neutral view-model projection, and language-neutral conformance contracts.

| Subsystem | Repository Path | Responsibility | Status |
| --- | --- | --- | --- |
| **Base & Document Engine** | `crates/ravz-doc` | Typed IDs, generated `Code` table, `Meter`/`Limits`, normalized `HashMap<BlockId, Block>`, base-62 `PositionKey`, 14 built-in block schemas, UTF-8/UTF-16/grapheme `RichText`, journaled `kernel`, bounded JSON codec, SHA-256 fingerprints, `DocumentStorage` port | **Implemented** (Phase 01) |
| **Headless Editor Engine** | `crates/ravz-editor` | `EditorEngine` single dispatch funnel, `Selection` + grapheme snapping + `AnchorTable`, 35 `Command`s + `CapabilitiesCache`, IME `CompositionState` + `InputRuleSet`, `Clock`-grouped `HistoryStack` + rebasing, `DocumentSlice` clipboard, `DecorationSet`, `EditorSnapshot` / `CommitSink` / `LayoutQuery` seams | **Implemented** (Phase 02) |
| **Platform-Neutral Rendering Engine** | `crates/ravz-render` | Structurally shared `RenderTree` (`Arc<BlockNode>`), declarative `ViewRegistry` (14 built-ins + islands + unknown placeholders), derived list/table/`Semantics` (23 `A11yRole`s), 38 style roles + `Q26.6` token resolver, two-channel `PatchOp`/`DecorationPatchOp` + `SelectionView`, `O(1)` `RenderSession`, `GeometryPort` + `BlockMetricsCache`, `ReferenceRenderer` | **Implemented** (Phase 03; `window/` **Planned** via `ADR-R03`) |
| **Public Runtime Facade** | `crates/ravz-api` | `#![forbid(unsafe_code)]` public boundary over `ravz-doc` + `ravz-editor` + `ravz-render`: protocol negotiation, `O(1)` `HandleRegistry`, `Ready`/`Faulted`/`Disposed` state machine, atomic `group` rollback, `(epoch, seq)` event stream + backpressure, lock-free host callbacks, cooperative cancellation | **Implemented** (Phase 04) |
| **Platform Bindings & Core Wrappers** | `bindings/{wasm,uniffi}`, `packages/{wasm,core}`, `native/{ios,android}` | Narrow 5-function pure-`std` carriers (`ravz-wasm`, `ravz-uniffi`), `@ravz/core` typed TS client + selector store, Swift `RavzCore`, Kotlin `dev.ravz.core`, and single-source TS/Swift/Kotlin/Dart codegen | **Implemented** (Phase 04; mobile device runs pending) |
| **Conformance & Oracle Runner** | `crates/ravz-conformance` | Dev-only deterministic ID/clock/PRNG shrinker, `NaiveTreeOracle`, `FullCloneTxOracle`, `MarkerPositionOracle`, and `doc` + `editor` + `render` + `api` + `skeleton` JSON vector harnesses | **Implemented** (Phases 00–04) |
| **Language-Neutral Contracts** | `contracts/` | Draft 2020-12 schemas (`document`, `editor`, `render`, `boundary`), `errors/codes.json` (139 codes), `tokens/tokens.json`, `style/roles.json`, `a11y/semantics.json`, and 122 conformance vectors | **Implemented** (Phases 00–04) |
| **Extension Host & Public API Governance** | `crates/ravz-extension`, `tools/api-snapshot` | `T1` declarative + `T2` quarantined host handlers (`EXT-001`..`EXT-022`), 7-surface API snapshots & tier enforcement | **Implemented** (Phase 05; extended in Phase 06) |
| **Web DOM Adapter & Headless React Layer** | `packages/web` (`@ravz/web`), `packages/react` (`@ravz/react`), `packages/testing` (`@ravz/testing`) | Single `contenteditable="true"` surface, atomic `PatchOp`/`DomBlockIndex` renderer, `P1`/`P2` input & IME pipeline, UTF-16 selection sync + open `ShadowRoot`/`iframe`, `Q26.6` `GeometryPort`, 23-role ARIA + live announcer, Strict-CSP/Trusted-Types safety, `RavzProvider`, selector hooks, headless `Toolbar`/`Menu`/`Dialog`/`Tooltip`/`FloatingLayer`/`SelectionToolbar`, SSR + `hydrateRoot` | **Implemented** (Phase 06; Safari/WebKit & live IME/AT hardware runs pending) |
| **Architecture & Contract Gates** | `tools/{arch-check,contracts-check,vectors,tokens-gen,bench-compare}` | Automated zero-dep audit, inward DAG check, no-graphics/shaping check, schema/vector provenance/float-free validators, and codegen drift gates | **Implemented** |

---

## 2. System Context, Tiers, Runtime Topology & End-to-End Data Flow

### Diagram 1 — System Context (L0)

```mermaid
flowchart LR
    Author["End User (Typing, IME, Touch/Pointer, Screen Reader)"] --> HostApp["Host Application (Owns Auth, DB, Cloud/Offline Sync, Routing)"]
    HostApp -->|"Embeds SDK Views or Headless Primitives"| SDK["Ravz SDK Boundary (Rust Core + Contracts + Platform Adapters)"]
    SDK -->|"CommitSink / encode_document JSON"| HostStorage["Host Persistence & Sync Transport (External to SDK)"]
    HostStorage -->|"decode_document / apply_remote / revert_pending"| SDK
    SDK -. "Native Text Stack, IME & A11y Tree" .-> OS["Browser DOM / iOS UIKit / Android Views / Flutter Engine"]
```

### Diagram 2 — Logical Multi-Tier SDK Architecture

```mermaid
flowchart TD
    subgraph HostTier["Tier 4: Host Application (Out of SDK Scope - SYS-ADR-002)"]
        HostPersist["Databases, Filesystem, AuthN/AuthZ, Network Sync & Workspaces"]
    end

    subgraph AdapterTier["Tier 3: Platform Adapters & UI Kits"]
        WebUI["@ravz/web & @ravz/react Headless Primitives (Phase 06: Implemented)"]
        LegacyRN["packages/react-native (Legacy Active) -> P7 Web Styled, P8 Native, P9 Flutter"]
    end

    subgraph BoundaryTier["Tier 2: Bindings, Public Facade & Extension Host"]
        Facade["crates/ravz-api, ravz-extension, ravz-wasm, ravz-uniffi, @ravz/core (Implemented)"]
    end

    subgraph CoreTier["Tier 1: Pure-Rust std Shared Core (Implemented - Zero External Crates)"]
        Render["crates/ravz-render (Phase 03: RenderTree, Derive, Patch, Session, Ports)"]
        Editor["crates/ravz-editor (Phase 02: Dispatch, Selection, Commands, IME, History, Plugins)"]
        Doc["crates/ravz-doc (Phase 01: Model, Schema, Ordering, RichText, Kernel, Codec)"]
    end

    subgraph ContractTier["Cross-Cutting Authority: contracts/ & docs/architecture/ (Implemented)"]
        Contracts["JSON Schemas + codes.json + adapter-contract.md + headless-components.md"]
    end

    HostPersist <--> WebUI
    WebUI --> Facade --> Render
    Render --> Editor --> Doc
    CoreTier -. "Verified in CI" .-> Contracts
```

### Diagram 3 — Runtime Process & Threading Topology

```mermaid
flowchart LR
    subgraph HostProc["Host Application Process (Browser Tab or Mobile App Process)"]
        subgraph UIThread["Main / UI Thread (Platform Owned)"]
            NativeView["Native Text Views, IME Buffer, Selection Handles & A11y Nodes"]
            PlatformMirror["Platform Renderer Mirror & GeometryPort Adapter"]
        end

        subgraph SDKCore["In-Process Synchronous Rust Engine (Single-Writer, Send + Sync Snapshots)"]
            EngInst["EditorEngine (Single-Writer Dispatch)"]
            RenSess["RenderSession (Epoch-Stepped In-Place State)"]
            SnapPool["Immutable Arc<BlockNode>, RenderTree & EditorSnapshot (Send + Sync)"]
        end

        subgraph BgWorker["Optional Host Background Worker / Thread"]
            SerTask["encode_document / decode_document / Search / Persistence IO"]
        end
    end

    NativeView -->|"InputIntent / Command / HitTestResult"| EngInst
    EngInst -->|"EditorState + ChangeSet"| RenSess
    RenSess -->|"Epoch Update (4.24 us p50 at 100k)"| PlatformMirror
    PlatformMirror -->|"Surgical Span & Anchor Updates"| NativeView
    EngInst -->|"O(1) Clone"| SnapPool
    RenSess -->|"Arc<BlockNode> Share"| SnapPool
    SnapPool -. "Lock-free read across threads" .-> SerTask
```

### Diagram 4 — End-to-End SDK Data Flow (Canonical Phase 01–03 Pipeline vs Legacy Bridge)

```mermaid
flowchart LR
    subgraph V2Pipeline["Canonical Phase 01–03 Engine Pipeline (Implemented in Rust & Conformance)"]
        Intent["InputIntent / Command"] --> Dispatch["ravz-editor EditorEngine::dispatch (RollbackJournal + Normalizers)"]
        Dispatch --> CS["Committed EditorState + ChangeSet + CommitEntry"]
        CS --> Session["ravz-render RenderSession::update (CompactedChanges + Closure)"]
        Session --> Delta["Update (RenderEpoch, Anchor PatchOps, DecorationOps, SelectionView)"]
        Delta --> RefConsumer["ReferenceRenderer (Full/Partial Mirror; Web/Mobile Adapters P6-P9)"]
    end

    subgraph LegacyPath["Active Pre-Phase-0 Bridge Path (Legacy - Preserved Until Phases 04/06/08)"]
        RNInput["React / RN Event"] --> CAbi["bindings/ffi (catch_unwind + parentPatches Delta)"]
        CAbi --> LegacyStore["EditorStore Per-Block Subscriptions (packages/react & react-native)"]
    end

    Dispatch -. "Also backs legacy FFI" .-> CAbi
```

---

## 3. Authoritative Ownership Map

Every state domain has **one** authoritative owner ([`ownership.md`](ownership.md)):

| State Domain | Authoritative Owner | Forbidden to Own | Exposed Interface | Status |
| --- | --- | --- | --- | --- |
| Block identity, containment, `PositionKey`, `RichText`, schema, codec | `crates/ravz-doc` | `ravz-editor`, `ravz-render`, UI state, JSON files | `Document`, `DocumentSnapshot`, `BlockRegistry`, `encode_document`, `decode_document` | **Implemented** |
| Atomic transactions, `RollbackJournal`, `PositionMap`, `ChangeSet` | `crates/ravz-doc/src/kernel` | UI event handlers, renderers | `TransactionExecutor`, `PositionMap`, `ChangeSet` | **Implemented** |
| Selection, `AnchorTable`, `Capabilities`, IME `CompositionState`, `HistoryStack`, `DecorationSet`, `DocumentSlice` | `crates/ravz-editor` | `ravz-render` (projects read-only views only), native `TextInput` undo | `EditorEngine`, `EditorSnapshot`, `Command`, `InputIntent`, `CommitSink`, `LayoutQuery` | **Implemented** |
| `RenderTree`, derived list/table/a11y `Semantics`, style-role resolution, `RenderEpoch`, `PatchOp`s, `ViewRegistry`, `GeometryPort` | `crates/ravz-render` | `ravz-doc`, `ravz-editor`, ad-hoc per-platform TS/Swift/Kotlin/Dart diffing | `RenderSession`, `build_full`, `apply_patches`, `resolve_role`, `GeometryPort`, `BlockMetricsCache`, `ReferenceRenderer` | **Implemented** |
| Glyph shaping, UAX #9 BiDi visual order, line wrapping, OS IME, screen-reader nodes | Host Platform Adapters | All Rust `crates/*` (`ADR-R01`) | Native implementations of `GeometryPort`, `LayoutQuery`, and `BlockMetricsReport` | **Legacy** (Web/RN) / **Planned** (P6–P9) |
| Language-neutral schemas, error registry, design tokens, conformance vectors | `contracts/` | Hand-edited generated files (`S10`) | `contracts/schemas/v1/**`, `codes.json`, `tokens.json`, `roles.json`, `semantics.json`, `vectors/**` | **Implemented** |
| Persistence, databases, authN/authZ, cloud/offline sync, workspaces | Host Application | Anywhere inside `ravz-sdk` (`SYS-ADR-002`) | Host implementations of `DocumentStorage` and `CommitSink` | Excluded by design |

### Diagram 5 — Authoritative Ownership Map

```mermaid
flowchart LR
    DocCrate["crates/ravz-doc"] -->|"Owns"| DomDoc["Block IDs, Hierarchy, PositionKey, UTF-8 RichText & Codec"]
    EdCrate["crates/ravz-editor"] -->|"Owns"| DomEd["Selection, Anchors, Commands, IME State, History & Raw Decorations"]
    RenCrate["crates/ravz-render"] -->|"Owns"| DomRen["RenderTree, List/Table/A11y Semantics, Style Roles, Epochs & Patches"]
    ContDir["contracts/"] -->|"Owns"| DomCont["Schemas, Error Codes, Seed Tokens & Conformance Vectors"]
    PlatAdapters["Platform Adapters"] -->|"Owns"| DomPlat["Native Text Shaping, Line Wrapping, OS IME & Screen-Reader Nodes"]
    HostApp["Host Application"] -->|"Owns"| DomHost["Databases, Auth, Cloud/Offline Sync & Workspaces"]
```

---

## 4. Dependency Rules & Automated Boundary Enforcement

### Diagram 6 — Module Dependencies & Forbidden Imports

```mermaid
flowchart TD
    Conf["crates/ravz-conformance (dev-only)"] -->|"Allowed"| Ren["crates/ravz-render"]
    Conf -->|"Allowed"| Ed["crates/ravz-editor"]
    Conf -->|"Allowed"| Doc["crates/ravz-doc"]
    Ren -->|"Allowed"| Ed
    Ren -->|"Allowed"| Doc
    Ed -->|"Allowed"| Doc
    Doc -->|"Allowed"| Std["Rust std ONLY"]

    Doc -. "FORBIDDEN: upward dep" .-> Ed
    Ed -. "FORBIDDEN: upward dep" .-> Ren
    Ren -. "FORBIDDEN: runtime dep" .-> Conf
    Ren -. "FORBIDDEN: shaping/GPU/DOM (rustybuzz, wgpu, web-sys)" .-> ExtCrates["External Crates / OS / Time / IO"]
    Ed -. "FORBIDDEN: crates.io, unsafe, unwrap, std::fs/net/time" .-> ExtCrates
    Doc -. "FORBIDDEN: crates.io, unsafe, unwrap, std::fs/net/time" .-> ExtCrates
```

Enforced automatically on every `make check` run:
1. **`tools/arch-check/verify-zero-deps.sh`:** Fails if `Cargo.lock` contains any `source =` or any `Cargo.toml` depends on non-workspace crates, or if `package.json` adds runtime `dependencies`.
2. **`tools/arch-check/verify-architecture.sh`:** Verifies `#![forbid(unsafe_code)]`, clippy `deny(unwrap_used, expect_used, panic)` in library code, zero `std::{fs,net,env,process,time}` imports in `ravz-doc` / `ravz-editor` / `ravz-render`, inward `cargo tree` edges, and `catch_unwind` at every `extern "C"` FFI symbol.
3. **`tools/arch-check/verify-phase0-rules.mjs` & `test-enforcement.mjs`:** Enforces `allowed-edges.json`, `checkNoGraphicsOrShapingDeps` on `ravz-render`, spike isolation, and CSS-free headless entrypoints—proven against both passing and negative failing fixtures.

---

## 5. Global Security & Hostile-Input Model

- **Bounded Iterative Parsing & Traversal:** `parse_json_bounded` (`CodecLimits`), `decode_slice_json`, and all `ravz-render` traversals/drops use explicit heap stacks with zero untrusted recursion (`3,000`-deep `BlockNode` drop verified on a `256 KiB` stack).
- **Hard-Capped Resource Meters:** `ravz-doc::Meter`, `EditorConfig`, and `RenderLimits` (`REN-019`..`REN-028`) bound blocks, depth, runs, decorations, segments, patch ops, update bytes, attribute bytes, island bytes, diagnostics, and selection fragments, plus cooperative `CancellationHook` (`SER-CANCELLED`).
- **URL Scheme Allowlisting (`TXT-UNSAFE-URL`, `REN-015`):** `javascript:`, `vbscript:`, `data:`, `file:`, `blob:`, and protocol-relative `//` URLs are rejected at authoring/codec boundaries and classified `Unsafe` (inert, non-navigable) in `ravz-render`.
- **Inert Unknown & Untrusted Island Containment (`REN-009`, `REN-027`):** Forward-compatible unknown blocks render as non-editable `Placeholder`s; custom island property snapshots carry `"untrusted": true` so platform adapters never inject raw HTML/script sinks.
- **Unwind & Rollback Safety:** `RollbackJournal` (`ravz-editor`), staged candidate commits (`RenderSession` / `apply_patches`), and `catch_unwind` (`bindings/ffi` -> `INTERNAL_PANIC`) prevent partial state corruption or UB across FFI boundaries.

---

## 6. Global Verification & Operational Gates

- **Contract & Codegen Parity (`make phase0-check`):** Verifies Draft 2020-12 schemas, `codes.json` ↔ `codes_generated.rs` ↔ `docs/invariants.md` zero-drift, `tokens.json` ↔ 6 generated platform/Rust token files, non-circular vector provenance, and float-free render vectors.
- **Privacy-Safe Telemetry (`TelemetryPort`):** `ravz-editor` telemetry events emit only numeric IDs, counts, and static `Code`s—never user document text.
- **Performance & Memory Gates (`make bench` / `make ffi-asan`):** Enforces `O(1)` incremental typing (`4.24 µs` p50 at `100k` blocks in `ravz-render`, `5.67 µs` p50 at `50k` blocks in `ravz-editor`), regression comparison (`tools/bench-compare/compare.mjs`), and `0` ASan/LSan leaks across 1,000 FFI lifecycles.
