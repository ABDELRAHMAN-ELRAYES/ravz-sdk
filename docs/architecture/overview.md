# Ravz SDK — System Architecture

## 1. Architectural Vision

`ravz-sdk` is a standalone, embeddable block-based document editor SDK engineered so that **one shared pure-Rust `std` core** owns all canonical document structures, invariants, rich-text coordinates, and editing semantics across React Native, Native Android, Native iOS, and Flutter.

Consuming applications (such as Tally, the first external consumer) embed `ravz-sdk` as an independent library without architectural coupling.

## 2. Four-Layer, Three-Pillar Topology

```mermaid
flowchart TD
    Host["Consuming Application (Host Owned)<br/>Persistence, Auth, Sync, Workspaces, Navigation"]
    Pub["Layer 4: Public SDK Facade (Implemented: Part 3)<br/>createEditor, EditorSurface, DocumentView, Themes, Registries"]
    Ren["Layer 3 / Pillar 3: Rendering Engine (Implemented: Part 3)<br/>Per-Block EditorStore, 12 Block Renderers, RichText Spans, Overlays"]
    Int["Layer 2 / Pillar 3: Platform Integration & C-ABI (Implemented: Part 3; Native Mobile Part 6)<br/>Native Input, IME Lock, UTF-16 <-> UTF-8 Sync, JSI HostObject / C-ABI"]

    subgraph Core["Layer 1: Shared Rust Core (Pure Rust std — Zero External Crates)"]
        P2["Pillar 2: Headless Editor Engine (Implemented: Part 2)<br/>crates/ravz-editor, crates/ravz-doc/src/kernel, crates/ravz-editor/src/history, crates/ravz-editor/src/plugins"]
        DM["Pillar 1: Block Document Engine (Implemented: Part 1)<br/>crates/ravz-doc — Normalized Store, PositionKey, Registry, Transforms, Codec"]
        RT["Pillar 1: Rich-Text Model (Implemented: Part 1)<br/>crates/ravz-doc/src/richtext — Marks, Runs, Normalization, UTF-8 <-> UTF-16, Graphemes, URL Safety"]
    end

    Host --> Pub
    Pub --> Ren
    Pub --> Int
    Int -->|"ChangeSet Deltas"| Ren
    Int -->|"Compact Intents / C-ABI"| P2
    P2 --> DM
    DM --> RT
```

## 3. Authoritative Ownership Matrix

| Concept / State | Authoritative Owner | Status | Must Never Be Owned By |
| --- | --- | --- | --- |
| Canonical UTF-8 `RichText`, `MarkSet`, URL allowlist, UTF-8 ↔ UTF-16 ↔ grapheme mapping | `crates/ravz-doc/src/richtext` | **Implemented** | JS strings, native text views |
| `DocumentId`, `BlockId`, `ParentId`, `IdGenerator` port, deleted-ID non-reuse guard | `crates/ravz-doc` (`ids`, `document`) | **Implemented** | UI list indices, platform adapters |
| Normalized `HashMap<BlockId, Block>` + child-owned `parent_id` & base-62 `PositionKey` | `crates/ravz-doc` (`document`, `ordering`) | **Implemented** | Competing persisted child arrays |
| Derived `children_by_parent` hierarchy index | `crates/ravz-doc` (`index`) | **Implemented** | Serialized wire payloads |
| Capability-based `BlockRegistry` & 12 built-in block validators | `crates/ravz-doc` (`registry`) | **Implemented** | View renderers |
| Versioned deterministic JSON codec & `MigrationPipeline` | `crates/ravz-doc` (`codec`, `migrations`) | **Implemented** | Host DB/storage drivers |
| Language-neutral JSON Schemas & conformance vectors | `contracts/`, `tests/conformance/` | **Implemented** | Ad-hoc platform-only tests |
| Localized `RollbackJournal`, `PositionMap`, `ChangeSet`, `TransactionExecutor` | `crates/ravz-doc/src/kernel` | **Implemented** | UI event handlers |
| `Clock`-injected grouped `HistoryStack` & eviction bounds | `crates/ravz-editor/src/history` | **Implemented** | Native `TextInput` undo buffers |
| `Extension` contract, declarative cross-FFI manifest, sealed post-init registry, `DecorationSet` | `crates/ravz-editor/src/plugins` | **Implemented (Part 2 & Part 4)** | Serialized document snapshots |
| `EditorState`, `EditorMode`, `Command`s, `Selection`, `InputIntent`, `CompositionState`, `DocumentSlice` | `crates/ravz-editor` | **Implemented (Part 2 & Part 4)** | React / UIKit / Compose state |
| `extern "C"` C-ABI (`ravz_editor_create_with_extensions`, `parentPatches` delta), `catch_unwind` fences | `bindings/ffi` | **Implemented (Parts 3–5)** | `crates/*` crates |
| React Native JSI bridge, views, custom renderers, `createTheme`, IME adapter, self-contained npm release package | `packages/react-native` *(other platforms Part 6)* | **Implemented (Parts 3–5 — RN)** | `crates/*` crates |
| Scale/BiDi/RSS soak suites (`tests/perf/stress`), cross-compile & standalone `.tgz` consumer verification | `tests/perf/stress`, `tools/{build,arch-check,release,size-report}`, `.github/workflows` | **Implemented (Part 5)** | Runtime library dependencies |
| Persistence, autosave, databases, auth, cloud/offline sync | Consuming Application | Excluded by design | Anywhere inside `ravz-sdk` |

## 4. Inward Dependency Laws & CI Enforcement

```mermaid
flowchart LR
    Bench["tests/perf/harness/core<br/>(ravz-core-bench)"] --> TK["crates/ravz-conformance<br/>(ravz-conformance, dev-only)"]
    Bench --> EE["crates/ravz-editor"]
    TK --> EE
    EE --> HIS["crates/ravz-editor/src/history"]
    EE --> EXT["crates/ravz-editor/src/plugins"]
    EE --> TX["crates/ravz-doc/src/kernel"]
    HIS --> TX
    EXT --> TX
    HIS --> DM["crates/ravz-doc"]
    EXT --> DM
    TX --> DM
    Arch["tools/arch-check"] --> DM
    DM --> RT["crates/ravz-doc/src/richtext"]
    RT --> Std["Rust std ONLY"]
```

Enforced automatically on every build via `make check`:

1. **Zero External Dependencies (`tools/arch-check/verify-zero-deps.sh`):** Rejects any `source = ` entry in `Cargo.lock` and any non-path dependency in `Cargo.toml`.
2. **Pure Core Isolation (`tools/arch-check/verify-architecture.sh`):**
   - `#![forbid(unsafe_code)]` required in every crate root (`rich-text`, `document-model`, `transactions`, `history`, `extensions`, `editor-engine`, `test-kit`).
   - `#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic))]` enforced across all 6 domain crates.
   - `std::fs`, `std::net`, `std::env`, `std::process`, `SystemTime`, and `Instant` are forbidden inside all 6 domain crates (`Clock` port handles time).
   - `transactions`, `history`, and `extensions` are verified via `cargo tree` never to depend on `editor-engine` or `test-kit`.

## 5. Security & Untrusted Input Boundaries

- **Iterative Bounded JSON Parsing:** `codec::parse_json_bounded` uses an explicit heap stack capped at `CodecLimits::max_json_depth` (`64` by default) with zero call-stack recursion over untrusted input depth.
- **Pre-Allocation Payload & Batch Caps:** Enforces `CodecLimits`, `MAX_OPS_PER_TX` (`4,096`), `MAX_NORMALIZE_PASSES` (`4`), `MAX_HISTORY_DEPTH` (`200`), `MAX_PASTE_BLOCKS` (`5,000`), and `MAX_SLICE_DEPTH` (`16`).
- **URL Scheme Allowlist:** Links (`Mark::Link`), media references (`MediaRef`), and pasted `DocumentSlice`s reject `javascript:`, `vbscript:`, `data:`, protocol-relative `//`, and embedded ASCII control characters (`TXT-UNSAFE-URL`).
- **Structural Cycle & Depth Guards:** Floyd cycle detection and `MAX_NESTING_DEPTH` (`32`) prevent infinite tree traversals on moves, pastes, and imports.
