# Ravz SDK — Repository and File Structure

**Companion to:** `ravz-sdk-concept-and-phase-plan.md` (the phase numbers below refer to that document).
**Repository form:** one monorepo for the whole SDK (Rust core, bindings, web packages, native projects, contracts, docs, samples).
**Status:** Planned structure. Nothing here exists yet. Every master prompt must audit the real repository first and trust it over this document where they disagree.

---

## 1. How to read this document

### 1.1 Markers

| Marker | Meaning |
|---|---|
| `[P0]` to `[P11]` | The phase that creates this item. **Create it in that phase, not earlier.** |
| `[gen]` | Generated file. Never edited by hand. CI regenerates it and fails on any diff. |
| `[spike]` | Throwaway Phase 0 code. Results are recorded in an ADR; the code is deleted or archived after. |
| `[opt]` | Optional package. Separate from the core so the core stays small. |
| `[cond]` | Conditional. Created only if a measured gate or ADR approves it. |

Do not generate the whole tree up front. A package appears when the phase that needs it starts.

### 1.2 Naming conventions

| Thing | Convention | Example |
|---|---|---|
| Rust crates | `ravz-<name>`, kebab-case | `ravz-doc` |
| npm packages | `@ravz/<name>` | `@ravz/react` |
| Swift modules | `Ravz<Name>` | `RavzEditor` |
| Kotlin packages | `dev.ravz.<name>` | `dev.ravz.editor` |
| Dart package | `ravz_flutter` | |
| Contract files | kebab-case, versioned folder | `contracts/schemas/v1/` |
| ADRs | `<PREFIX><NN>-<slug>.md` | `D02-ordering-key-algorithm.md` |
| Invariant and error codes | `AREA-NNN` | `DOC-001`, `SEL-004`, `READ_ONLY` |

**Verify before committing to names:** check that the `ravz-*` crate names on crates.io, the `@ravz` npm scope, and the `dev.ravz` Android namespace are available. Reserve them in Phase 0.

### 1.3 Where each kind of thing lives

| Kind | Location |
|---|---|
| Authoritative logic | `crates/` (Rust) |
| Language-neutral agreements (schemas, tokens, vectors) | `contracts/` |
| Glue that exposes Rust to a platform | `bindings/` |
| Platform adapters and UI | `packages/` (web, React, RN) and `native/` (iOS, Android, Flutter) |
| Developer tooling and code generators | `tools/` |
| Decisions and documentation | `docs/` |
| Cross-package tests, perf, fuzz corpora | `tests/` |
| Sample apps | `apps/` |

---

## 2. Top-level layout

```text
ravz-sdk/
├── README.md                       [P0]   What Ravz is, status, quick links
├── LICENSE                         [P0]   Chosen license (decision pending, see plan section 18)
├── NOTICE                          [P0]   Third-party attributions (icons, primitives)
├── CONTRIBUTING.md                 [P0]
├── SECURITY.md                     [P0]   Disclosure policy (completed in P11)
├── CODE_OF_CONDUCT.md              [P0]
├── CHANGELOG.md                    [P0]   Generated from release notes
├── Package.swift                   [P4]   Root SwiftPM manifest (SwiftPM cannot consume a subfolder; see 12.3)
│
├── Cargo.toml                      [P0]   Rust workspace manifest
├── Cargo.lock                      [P0]   Committed (binaries and bindings need reproducibility)
├── rust-toolchain.toml             [P0]   Pinned toolchain
├── rustfmt.toml                    [P0]
├── clippy.toml                     [P0]
├── deny.toml                       [P0]   cargo-deny: licenses, advisories, bans, sources
│
├── package.json                    [P0]   JS workspace root (private)
├── pnpm-workspace.yaml             [P0]
├── pnpm-lock.yaml                  [P0]
├── tsconfig.base.json              [P0]
├── eslint.config.js                [P0]
├── .dependency-cruiser.cjs         [P0]   Enforces package boundaries (section 9)
├── .changeset/                     [P11]  Versioning and release notes for JS packages
│
├── crates/                         Rust engines (the authority)        -> section 3
├── bindings/                       Rust-to-platform glue               -> section 4
├── contracts/                      Language-neutral contracts          -> section 5
├── packages/                       TypeScript packages                 -> section 6
├── native/                         iOS, Android, Flutter projects      -> section 7
├── tools/                          Codegen and automation              -> section 8
├── tests/                          Cross-package tests, perf, a11y     -> section 10
├── apps/                           Samples and playground              -> section 11
├── docs/                           Architecture, ADRs, guides          -> section 12
├── spikes/                         [P0][spike] Throwaway experiments
└── .github/                        CI workflows                        -> section 13
```

---

## 3. `crates/` — the Rust engines

Dependency direction (arrows mean "depends on"):

```text
ravz-api ──> ravz-extension ──> ravz-render ──> ravz-editor ──> ravz-doc ──> ravz-base
ravz-interchange ──────────────────────────────────────────────> ravz-doc
ravz-storage-* ────────────────────────────────────────────────> ravz-doc
```

`ravz-base`, `ravz-doc`, `ravz-editor`, and `ravz-render` must compile **without any UI, DOM, or platform crate**. CI enforces this with a no-platform build check.

### 3.1 `crates/ravz-base` `[P1]` — shared primitives

Small, dependency-light building blocks used by every engine crate.

```text
ravz-base/
├── Cargo.toml
└── src/
    ├── lib.rs
    ├── id.rs               # Client-generated, idempotent IDs (BlockId, DocId, OpId, ...)
    ├── error.rs            # Error taxonomy: stable codes, classes (syntax, semantic, limit, security, internal)
    ├── limits.rs           # Limits (size, depth, block count, text length, op count)
    ├── meter.rs            # Resource meter; trips a limit without leaving partial state
    ├── unicode.rs          # Grapheme / code point / UTF-8 / UTF-16 conversions (explicit, tested)
    ├── version.rs          # Version vocabulary types (schema, protocol, revision) kept separate
    └── testing/            # [feature "testing"] shared generators and helpers
```

### 3.2 `crates/ravz-doc` `[P1]` — document engine

```text
ravz-doc/
├── Cargo.toml
├── src/
│   ├── lib.rs                  # Public surface of the crate (tiered exports)
│   ├── model/
│   │   ├── document.rs         # Document: normalized block store, root, metadata
│   │   ├── block.rs            # Block: id, type, properties, parent, ordered children
│   │   ├── tree.rs             # Parent/child relations, traversal (iterative, no input-depth recursion)
│   │   └── refs.rs             # External references (assets, links, embeds) by ID
│   ├── schema/
│   │   ├── schema.rs           # Schema definition and validation entry point
│   │   ├── registry.rs         # Registration of node and mark types (extensible, used by P5)
│   │   ├── builtin.rs          # Built-in block and mark types
│   │   └── rules.rs            # Allowed parent/child, property types, content rules
│   ├── ordering/
│   │   ├── key.rs              # Fractional ordering key (port of the Base-62 PositionKey idea)
│   │   ├── between.rs          # between / before / after with deterministic tie-breaks
│   │   └── rebalance.rs        # Rebalancing when keys grow too long
│   ├── richtext/
│   │   ├── text.rs             # Text storage and indexing (unit defined by ADR D03)
│   │   ├── marks.rs            # Marks (bold, italic, link, code, ...)
│   │   ├── inline.rs           # Inline nodes
│   │   ├── normalize.rs        # Canonical form (merge adjacent equal runs, drop empties)
│   │   └── slice.rs            # Text slices for copy/paste and splitting
│   ├── ops/
│   │   ├── op.rs               # Operation set (create, delete, move, update, text edit, mark change)
│   │   ├── validate.rs         # Operation validation against schema and invariants
│   │   ├── apply.rs            # Application to a document
│   │   └── inverse.rs          # Inverse operations (for history)
│   ├── kernel/
│   │   ├── transaction.rs      # Transaction: atomic group of ops, the ONLY mutation path
│   │   ├── commit.rs           # Atomic commit and rollback (failure leaves document identical)
│   │   └── changeset.rs        # Change description produced by a commit
│   ├── invariants/
│   │   ├── codes.rs            # Registered invariant codes (DOC-001 ...)
│   │   └── check.rs            # Invariant checker (run after every op in tests)
│   ├── serialize/
│   │   ├── format.rs           # Wire format definition (versioned)
│   │   ├── write.rs            # Canonical, deterministic writer
│   │   ├── read.rs             # Hostile-input reader (never panics, preserves unknown data)
│   │   └── fingerprint.rs      # Content fingerprints (never trusted from a client)
│   ├── migrate/
│   │   ├── registry.rs         # Version-to-version upgrade steps
│   │   └── steps/              # One file per schema version step
│   ├── storage_port.rs         # Persistence PORT (trait only; no implementation here)
│   └── testing/                # [feature "testing"] naive oracle model, generators
├── tests/                      # Integration, property, model-based tests
├── fuzz/                       # cargo-fuzz targets: deserialize, apply_ops, migrate
└── benches/                    # Criterion benchmarks across document sizes
```

### 3.3 `crates/ravz-editor` `[P2]` — editor engine (headless)

```text
ravz-editor/
├── Cargo.toml
├── src/
│   ├── lib.rs
│   ├── state/
│   │   ├── state.rs            # Editor state: document + selection + config + derived
│   │   ├── snapshot.rs         # Immutable snapshots handed to subscribers
│   │   └── mode.rs             # Editable / read-only / permission modes
│   ├── selection/
│   │   ├── position.rs         # Block-addressed positions
│   │   ├── range.rs            # Ranges, multi-block selection, node selection
│   │   └── invariants.rs       # SEL-* invariant codes and checks
│   ├── mapping/
│   │   ├── map.rs              # Position mapping through changes (explicit side semantics)
│   │   └── anchor.rs           # Anchors (for later comments and remote cursors)
│   ├── commands/
│   │   ├── command.rs          # Command trait and typed results (applied / n-a / rejected+reason)
│   │   ├── registry.rs         # Command registration (used internally and by P5)
│   │   ├── capability.rs       # Capability and availability computation (toolbar state source)
│   │   └── builtin/            # Built-in commands, one file per family
│   │       ├── text.rs         # insert, delete, split, merge
│   │       ├── marks.rs        # toggle bold / italic / link ...
│   │       ├── blocks.rs       # change type, indent, move
│   │       ├── lists.rs
│   │       └── history.rs      # undo, redo
│   ├── dispatch/
│   │   ├── dispatch.rs         # Atomic dispatch (failed dispatch leaves state identical)
│   │   └── transaction.rs      # Editor transactions (wrap kernel transactions + selection)
│   ├── history/
│   │   ├── stack.rs            # Inverse-based undo/redo stacks
│   │   ├── grouping.rs         # Grouping rules (typing bursts, time, boundaries)
│   │   ├── origin.rs           # Origin tags (local / remote / system); undo never crosses origins
│   │   └── rebase.rs           # Rebase of history over external changes
│   ├── input/
│   │   ├── intent.rs           # Platform-neutral input intents (insert text, delete, split, paste ...)
│   │   ├── composition.rs      # IME composition state machine (commit-on-end, queued external changes)
│   │   └── rules.rs            # Input rules (e.g. "# " becomes heading)
│   ├── clipboard/
│   │   ├── slice.rs            # Typed clipboard slice
│   │   └── fit.rs              # Schema-aware fitting on paste
│   ├── plugins/                # Internal plugin hooks (public API is P5)
│   │   ├── hooks.rs
│   │   └── decorations.rs      # Decorations as data; never enter history
│   ├── seams/                  # Seams for later parts
│   │   ├── commit_stream.rs    # Ordered stream of commits (for persistence/sync)
│   │   ├── remote.rs           # Applying remote operations
│   │   ├── revert.rs
│   │   └── replace.rs          # Whole-document replacement
│   └── testing/                # [feature "testing"] mapping oracle, command fuzz drivers
├── tests/
├── fuzz/                       # fuzz: command sequences with invariant checks after each dispatch
└── benches/
```

### 3.4 `crates/ravz-render` `[P3 — Implemented]` — rendering engine (platform-neutral)

```text
ravz-render/
├── Cargo.toml
├── README.md
├── src/
│   ├── lib.rs
│   ├── config.rs               # [added P3] RenderConfig, FixedPx (Q26.6), OffsetUnit, LinkPolicy, RenderLimits, RenderMeter
│   ├── error.rs                # RenderError mapped to REN-001..028 & runtime codes
│   ├── tree/
│   │   ├── node.rs             # Structurally shared Arc<BlockNode> + iterative Drop, Content, Run
│   │   ├── build.rs            # build_full, build_subtree, build_children_range, canonical JSON encoder
│   │   └── decorations.rs      # project_decorations (clamping/REN-011) & O(k log k) segments_for_block
│   ├── derive/                 # [added P3] Derived structural & contextual semantics
│   │   ├── list.rs             # Contiguous list ordinals, explicit start, MarkerStyle depth cycling
│   │   ├── table.rs            # PropertyMatrix DerivedTableGrid + degraded fallback & ContainerTable coords
│   │   └── context.rs          # compute_block_context & compute_dependency_closure
│   ├── selection.rs            # [added P3] SelectionView projection & lazy SelectionFragmentsIter
│   ├── patch/
│   │   ├── op.rs               # SiblingAnchor, 8 PatchOps, 3 DecorationPatchOps
│   │   ├── diff.rs             # O(n log n) patience-LIS diff_trees & diff_decorations
│   │   └── apply.rs            # Atomic apply_patches & apply_decoration_patches (PATCH_INVALID)
│   ├── session/                # [added P3] Stateful epoch-stepped render driver
│   │   ├── epoch.rs            # RenderEpoch(u64), ResetReason, ResetUpdate, Update, ContextSignals
│   │   ├── compact.rs          # CompactedChanges & O(1)-guarded should_emit_economy_reset
│   │   └── driver.rs           # RenderSession (O(1) TreeUpdate::InPlaceRoots & subtree() pull)
│   ├── style/
│   │   ├── roles.rs            # Closed 38-role vocabulary (contracts/style/roles.json parity)
│   │   ├── tokens.rs           # Semantic token lookup over tokens_generated.rs
│   │   ├── tokens_generated.rs # @generated Q26.6 FixedPx64 & color/font constants
│   │   └── resolve.rs          # Deterministic resolve_role + REN-012 fallback
│   ├── views/
│   │   ├── registry.rs         # Declarative ViewRegistryBuilder -> frozen SHA-256 ViewRegistry (14 built-ins)
│   │   ├── island.rs           # IslandSpec, SizePolicy, IslandFallback, untrusted IslandDescriptor
│   │   └── unknown.rs          # PlaceholderDescriptor & UnknownAtomDescriptor (REN-009)
│   ├── ports/
│   │   ├── a11y.rs             # 23-role Semantics, A11yState, A11yAction, DecorationA11yPolicy
│   │   ├── measure.rs          # BlockMetricsReport, BlockMetricsCache, TextMeasureQuery
│   │   └── geometry.rs         # GeometryPort, HitTestQuery/Result, CaretRectQuery, ScrollRequest
│   ├── reference/
│   │   ├── projection.rs       # Canonical RenderProjection & ASCII diagnostic printer
│   │   └── renderer.rs         # ReferenceRenderer (full-mirror & partial-mirror windowing readiness)
│   ├── testing/                # [feature "testing"]
│   │   ├── oracles.rs          # Naive list, per-scalar segment, selection fragment & a11y oracles
│   │   ├── fake_layout.rs      # Monospace/soft-wrap/island/RTL FakeLayout GeometryPort double
│   │   └── generators.rs       # Seeded random EditorEngine + RenderSession differential runner
│   └── window/                 # [Deferred to P6-P8 per ADR-R03; all 5 readiness invariants implemented]
├── tests/                      # render_tree_and_derive, session_patch_and_model, security_limits_and_fuzz
└── fuzz/                       # 7 structured deterministic fuzz targets (targets.rs)
```

### 3.5 `crates/ravz-extension` `[P5]` — extension host

```text
ravz-extension/
├── Cargo.toml
└── src/
    ├── lib.rs
    ├── manifest.rs             # Extension manifest (id, version, API range, dependencies, capabilities)
    ├── lifecycle.rs            # register -> activate -> deactivate -> dispose
    ├── registry.rs             # Idempotent registration, ordering, dependency resolution
    ├── contributions/
    │   ├── schema.rs           # Custom nodes and marks
    │   ├── commands.rs
    │   ├── keymaps.rs
    │   ├── input_rules.rs
    │   ├── ui_items.rs         # Toolbar / menu items as DATA (rendered by UI packages)
    │   └── node_views.rs       # Custom block view declarations
    ├── conflicts.rs            # Shortcut and name collision rules, reporting
    ├── isolation.rs            # Failure isolation (a failing extension cannot corrupt the document)
    └── compat.rs               # Compatibility range checks
```

### 3.6 `crates/ravz-api` `[P4]` — the public facade

**The only crate that bindings may depend on.** It exposes the coarse-grained, batched public API.

```text
ravz-api/
├── Cargo.toml
└── src/
    ├── lib.rs                  # Tiered exports: stable / experimental / internal
    ├── editor.rs               # Create, dispose, load/replace document, dispatch, query
    ├── events.rs               # Snapshot + patch event stream
    ├── batch.rs                # Batched call and result types
    ├── errors.rs               # Public error taxonomy (stable codes)
    ├── runtime.rs              # Threading and callback marshalling policy hooks
    └── panic_guard.rs          # No panic crosses the boundary; panics become typed errors
```

### 3.7 `crates/ravz-interchange` `[P10]` — import and export

```text
ravz-interchange/
└── src/
    ├── lib.rs
    ├── markdown/
    │   ├── parse.rs            # Markdown to document (hostile-input safe)
    │   ├── write.rs            # Document to Markdown
    │   └── fidelity.rs         # Fidelity policy and diagnostics for unsupported constructs
    ├── html/write.rs           # HTML export (sanitized output rules)
    ├── json/                   # JSON export/import of the native wire format
    └── diagnostics.rs          # Every dropped or altered construct yields a diagnostic
```

### 3.8 `crates/ravz-storage-memory` and `crates/ravz-storage-sqlite` `[P10][opt]`

```text
ravz-storage-memory/   # In-memory implementation of the storage port (tests, samples)
ravz-storage-sqlite/   # SQLite implementation (iOS, Android, desktop). Not shipped for web.
```

Both implement `ravz-doc`'s storage port and must pass the shared storage conformance suite.

### 3.9 `crates/ravz-conformance` `[P0]` — vector runner

Reads `contracts/vectors/`, runs them against the Rust implementation, and provides the harness that each binding reuses. Depends on `ravz-api`.

---

## 4. `bindings/` — Rust to platform glue

Thin crates. No document logic. They wrap `ravz-api` only.

```text
bindings/
├── wasm/                       [P4]   ravz-wasm crate: wasm-bindgen glue, size-optimized build profile
├── uniffi/                     [P4]   ravz-uniffi crate: UniFFI definitions for Swift and Kotlin
├── flutter/                    [P9][cond]   Bridge crate if ADR M02 chooses a Rust-side bridge
└── README.md                   [P4]   Rules: no logic here; boundary-only code; panic safety
```

Build outputs (WASM package, XCFramework, AAR) are produced by `tools/` into `dist/` (git-ignored), then consumed by `packages/` and `native/`.

---

## 5. `contracts/` — the language-neutral agreements

**Authority rule:** Rust is authoritative. Schemas and vectors are generated from or checked against the Rust implementation; every binding must reproduce the vectors exactly. CI regenerates and diffs.

```text
contracts/
├── README.md                   [P0]   Authority, regeneration, versioning rules
├── schemas/
│   └── v1/                     [P0]   JSON Schemas: document, blocks, marks, operations, patches, errors
├── protocol/                   [P4]   Boundary protocol notes: batching, event stream, ordering guarantees
├── errors/
│   └── codes.json              [P0]   Registered error and invariant codes with classes
├── tokens/
│   ├── tokens.json             [P0]   Design tokens (single source of truth for all platforms)
│   └── README.md               [P0]
├── a11y/
│   └── semantics.json          [P3]   Accessibility semantics per node kind
├── icons/                      [P7]   Icon manifest (names, source SVG paths, categories)
└── vectors/
    ├── doc/                    [P1]   Document engine vectors (ops, serialization, migration)
    ├── editor/                 [P2]   Command, selection, mapping, history vectors
    ├── render/                 [P3]   Render tree and patch vectors
    ├── storage/                [P10]  Storage adapter conformance vectors
    └── interchange/            [P10]  Import/export vectors
```

Vector file naming: `<area>-<topic>-<NNN>.json`, each with `input`, `expected`, and the invariant or behavior code it covers.

---

## 6. `packages/` — TypeScript packages

Dependency direction:

```text
@ravz/react-kit ──> @ravz/react ──> @ravz/web ──> @ravz/core ──> @ravz/wasm
        │                                            ▲
        ├──> @ravz/tokens                            │
        └──> @ravz/icons                @ravz/storage-indexeddb (types only)
```

Every package has an `exports` map. **Only what is listed in `exports` is public.** Deep imports are blocked by lint.

### 6.1 `packages/wasm` `[P4][gen]` — `@ravz/wasm`

Generated from `bindings/wasm`. Contains the `.wasm` file and low-level glue. Not documented as public; consumers use `@ravz/core`.

### 6.2 `packages/core` `[P4]` — `@ravz/core`

Typed, ergonomic wrapper over the WASM API. Framework-free.

```text
core/
├── package.json                # exports map, sideEffects: false
└── src/
    ├── index.ts                # Public exports only
    ├── editor.ts               # createEditor, lifecycle, dispose
    ├── store.ts                # External-store contract (subscribe, getSnapshot) with selectors
    ├── commands.ts             # Typed command API (invalid commands fail at compile time)
    ├── events.ts
    ├── errors.ts               # Error classes mapped from the stable taxonomy
    ├── storage.ts              # Storage port types (implemented by adapters or by the developer)
    ├── generated/              # [gen] Types generated from contracts/
    └── internal/               # Not exported
```

### 6.3 `packages/web` `[P6]` — `@ravz/web` (DOM adapter, framework-free)

```text
web/
└── src/
    ├── index.ts
    ├── surface/                # Editing surface (contenteditable or EditContext per ADR W01)
    ├── renderer/               # Applies render patches to the DOM (DOM is a projection)
    ├── input/
    │   ├── beforeinput.ts      # Browser input events to intents
    │   ├── keyboard.ts
    │   ├── composition.ts      # IME handling aligned with the engine state machine
    │   ├── clipboard.ts
    │   └── dnd.ts              # Drag and drop
    ├── selection/              # DOM <-> editor selection synchronization (ADR W02)
    ├── geometry/               # Implements measure/geometry ports in the browser
    ├── a11y/                   # ARIA mapping from the semantics contract
    ├── islands/                # Custom block islands
    ├── security/               # Sanitization helpers, Trusted Types support
    └── telemetry/              # Performance marks (off by default)
```

### 6.4 `packages/react` `[P6]` — `@ravz/react` (Layer 1: headless)

**No CSS in this package.**

```text
react/
└── src/
    ├── index.ts
    ├── provider/
    │   ├── RavzProvider.tsx    # Explicit ownership and disposal; Strict Mode safe; no duplicate init
    │   └── context.ts
    ├── hooks/
    │   ├── useEditor.ts
    │   ├── useEditorState.ts   # Selector-based subscription (no whole-editor re-render)
    │   ├── useSelection.ts
    │   ├── useCommands.ts
    │   ├── useCapabilities.ts
    │   └── useEditorEvent.ts
    ├── content/
    │   └── EditorContent.tsx   # Mounts the surface from @ravz/web
    ├── primitives/             # Headless components; state via data-* attributes
    │   ├── toolbar/            # Toolbar, Group, Button, Toggle, Dropdown, Separator, CustomItem
    │   ├── menu/               # Wraps the vetted primitives library (not re-exported)
    │   ├── dialog/
    │   ├── tooltip/
    │   └── floating/           # Floating/selection toolbar positioning
    ├── ssr.ts                  # SSR safety helpers ("use client" boundaries live in files that need them)
    └── internal/
```

### 6.5 `packages/react-kit` `[P7]` — `@ravz/react-kit` (Layers 2 and 3)

```text
react-kit/
└── src/
    ├── index.ts
    ├── RavzEditor.tsx          # The Complete Editor (imports ONLY @ravz/react public API)
    ├── toolbar/
    │   ├── DefaultToolbar.tsx
    │   ├── config.ts           # Declarative toolbar configuration schema
    │   ├── resolve.ts          # Config + capabilities -> visible controls (engine-backed only)
    │   └── overflow.tsx
    ├── layout/                 # Embedded, full-width, modal-safe layouts
    ├── theme/
    │   ├── ThemeProvider.tsx
    │   └── themes.ts           # light, dark, high-contrast, custom
    ├── icons/                  # Icon slot and replacement mechanism
    └── styles/
        └── ravz.css            # One prefixed stylesheet inside @layer ravz (built from tokens)
```

Lint rule: files under `react-kit/` may import only `@ravz/react`, `@ravz/tokens`, `@ravz/icons`, and their own modules.

### 6.6 `packages/tokens` `[P0 stub, P7 full][gen]` — `@ravz/tokens`

Generated from `contracts/tokens/tokens.json`: CSS variables, a TypeScript token map.

### 6.7 `packages/icons` `[P7]` — `@ravz/icons`

```text
icons/
├── svg/                        # Source SVGs (about 40; Lucide-derived; license notice in NOTICE)
├── src/                        # [gen] React components generated from svg/
└── README.md
```

### 6.8 `packages/storage-indexeddb` `[P10][opt]` — `@ravz/storage-indexeddb`

IndexedDB implementation of the storage port for web. Passes the storage conformance suite.

### 6.9 `packages/react-native` `[P9]` — `@ravz/react-native`

```text
react-native/
├── src/                        # Typed JS API and Fabric component spec
├── ios/                        # Native glue that hosts the Phase 8 iOS views
├── android/                    # Native glue that hosts the Phase 8 Android views
└── package.json
```

### 6.10 `packages/testing` `[P6]` — `@ravz/testing`

Shared test utilities for TypeScript packages (render helpers, fake storage, vector runner for TypeScript). Private; not published.

---

## 7. `native/` — iOS, Android, Flutter

### 7.1 `native/ios` `[P8]`

```text
ios/
├── Package.swift               # (or the root one; see section 12.3)
├── Sources/
│   ├── RavzCore/               # [gen] UniFFI-generated Swift bindings + thin ergonomic layer
│   ├── RavzEditor/             # Adapter: UITextInput integration, selection handles, keyboard, a11y
│   │   ├── Input/              # Marked text (IME), hardware keyboard, paste, drag/drop
│   │   ├── Selection/
│   │   ├── Renderer/           # Implements render contract with TextKit
│   │   ├── Geometry/           # Measure and hit-test ports
│   │   └── Accessibility/      # VoiceOver, Dynamic Type
│   └── RavzUI/                 # Native composable components and the native Complete Editor
│       ├── Toolbar/
│       ├── Theme/              # [gen] tokens as Swift
│       └── Icons/              # [gen] icon assets
├── Tests/
└── Example/                    # Minimal sample project (full samples live in apps/)
```

### 7.2 `native/android` `[P8]`

```text
android/
├── build.gradle.kts / settings.gradle.kts
├── ravz-core/                  # [gen] UniFFI Kotlin bindings + ergonomic layer; jniLibs per ABI
├── ravz-editor/                # Adapter: InputConnection, IME composition, selection handles, a11y
│   └── src/main/kotlin/dev/ravz/editor/
│       ├── input/
│       ├── selection/
│       ├── renderer/
│       ├── geometry/
│       └── accessibility/      # TalkBack, font scaling
├── ravz-ui/                    # Native composable components and the native Complete Editor
│   └── src/main/kotlin/dev/ravz/ui/
│       ├── toolbar/
│       ├── theme/              # [gen] tokens as Kotlin
│       └── icons/              # [gen] vector drawables
└── tests/ (unit + instrumented)
```

### 7.3 `native/flutter` `[P9]`

```text
flutter/
├── pubspec.yaml                # package: ravz_flutter
├── lib/
│   ├── ravz_flutter.dart       # Public exports
│   ├── src/
│   │   ├── editor_controller.dart
│   │   ├── editor_view.dart    # Platform-view embedding of the native views (ADR M02)
│   │   ├── commands.dart
│   │   ├── theme.dart          # [gen] tokens as Dart
│   │   └── generated/          # [gen] Dart types from contracts
├── ios/ and android/           # Plugin glue
└── test/ and integration_test/
```

---

## 8. `tools/` — codegen and automation

```text
tools/
├── codegen/                    [P0]   contracts -> TS types, Swift, Kotlin, Dart types
├── tokens-gen/                 [P0]   tokens.json -> CSS, TS, Swift, Kotlin, Dart
├── icons-gen/                  [P7]   SVG -> React, Android drawables, iOS assets, Flutter assets
├── vectors/                    [P1]   Regenerate vectors from Rust; diff check
├── arch-check/                 [P0]   Rust no-platform build checks, forbidden import checks
├── api-snapshot/               [P5]   Public API surface snapshot (Rust, TS, Swift, Kotlin, Dart)
├── size-report/                [P0]   WASM and native binary size reports
├── build/                      [P4]   Builds WASM package, XCFramework, AAR into dist/
├── bench-compare/              [P1]   Compares benchmark runs against the recorded baseline
└── release/                    [P11]  Versioning, signing, provenance, publishing scripts
```

---

## 9. Architecture enforcement

| Rule | Mechanism |
|---|---|
| Core Rust crates have no platform or UI dependencies | CI builds `ravz-base`, `ravz-doc`, `ravz-editor`, `ravz-render` with a restricted target and dependency check |
| Crate dependency direction | `cargo-deny` bans plus a workspace graph check in `tools/arch-check` |
| Bindings depend only on `ravz-api` | Workspace graph check |
| TS packages import only public entry points | `exports` maps plus `dependency-cruiser` |
| `react-kit` uses only the public composable API | `dependency-cruiser` rule and an ESLint restriction |
| Headless packages contain no CSS | Lint check on file extensions and imports in `react/` |
| Generated files are never hand-edited | CI regenerates and fails on diff |
| No accidental public API changes | API snapshots in `tools/api-snapshot`, reviewed on change |
| Swift and Kotlin layering | SwiftPM target dependencies, Gradle module dependencies, and a lint rule per language |

---

## 10. `tests/` — cross-package tests

```text
tests/
├── conformance/                # Runs contracts/vectors through every binding
│   ├── rust/                   [P1]
│   ├── wasm/                   [P4]
│   ├── ios/                    [P8]
│   ├── android/                [P8]
│   ├── react-native/           [P9]
│   └── flutter/                [P9]
├── e2e/
│   ├── web/                    [P6]   Playwright (Chromium, Firefox, WebKit): full + composable flows
│   └── mobile/                 [P8]   Device and simulator flows
├── a11y/                       [P6]   Automated checks plus manual screen-reader test scripts
├── input-matrix/               [P6]   IME, keyboard, platform matrix with recorded honest results
├── perf/
│   ├── corpus/                 [P1]   Documents of defined sizes and shapes
│   ├── harness/                [P1]   Measurement harness
│   └── baselines/              [P1]   Recorded baselines (budgets ratified from these in P11)
├── security/
│   ├── xss-corpus/             [P6]
│   └── hostile-inputs/         [P1]   Malformed documents, deep nesting, huge sizes
└── visual/                     [P7]   Visual regression snapshots
```

Fuzz targets live next to the code in each crate's `fuzz/` directory; shared corpora go under `tests/security/hostile-inputs/`. Unit tests stay inside each crate/package.

---

## 11. `apps/` — samples and playground

```text
apps/
├── playground-web/             [P6]   Developer playground (may use Tailwind; the SDK does not)
├── example-react-complete/     [P7]   <RavzEditor> in a few lines
├── example-react-composable/   [P6]   Custom layout built from Layer 1 only
├── example-ios/                [P8]
├── example-android/            [P8]
├── example-react-native/       [P9]
├── example-flutter/            [P9]
├── example-extension/          [P5]   A custom block and a custom command as extensions
└── docs-site/                  [P11]  Documentation site generated from docs/
```

All samples must compile in CI against the real public API. Examples shown in documentation are extracted from these samples.

---

## 12. `docs/`

```text
docs/
├── README.md                   [P0]   Index
├── architecture/
│   ├── overview.md             [P0]   Layers, ownership table, dependency rules
│   ├── ownership.md            [P0]
│   ├── platform-matrix.md      [P0]   Supported browsers, OS versions, devices (verified vs unverified)
│   ├── rendering-strategy.md   [P3]
│   ├── boundary-and-threading.md [P4]
│   └── persistence-and-sync-seams.md [P10]
├── adr/
│   ├── README.md               [P0]   Index by prefix: S D E R B X W K N M P H
│   └── <PREFIX><NN>-<slug>.md  Each ADR: context, decision, alternatives, reasons, when to revisit
├── phases/
│   ├── phase-00/               [P0]   specification.md, spike-results.md, verification-report.md
│   ├── phase-01/ ... phase-11/        One folder per phase, created by that phase
│   └── (each phase folder: specification.md, operations-and-testing.md, verification-report.md)
├── api/                        [P5]   Generated API reference per language
├── guides/
│   ├── getting-started-*.md    [P7]   One per platform
│   ├── composable-editor.md    [P6]
│   ├── complete-editor.md      [P7]
│   ├── theming-and-tokens.md   [P7]
│   ├── extensions.md           [P5]
│   ├── storage-adapters.md     [P10]
│   └── troubleshooting.md      [P11]
├── invariants.md               [P1]   Catalog of invariant and error codes (generated from contracts/errors)
├── risk-register.md            [P0]
└── glossary.md                 [P0]
```

### 12.3 Distribution notes (decide in Phase 0, execute in Phase 4 and Phase 11)

- **SwiftPM** cannot consume a package from a repository subfolder. Options: a root `Package.swift` that points to binary XCFramework release assets, or a small distribution-mirror repository. Record in ADR B05.
- **Android** publishes AARs to a Maven repository; **Flutter** publishes to pub.dev; **React Native** and web packages publish to npm; **Rust crates** publish to crates.io only if the license and ADR decide it.
- Versions move in lockstep across all artifacts for v1 (one SDK version) unless an ADR says otherwise, because the wire protocol and engine must match.

---

## 13. `.github/` — CI

```text
.github/
├── workflows/
│   ├── rust.yml                [P0]   fmt, clippy, tests, cargo-deny, no-platform build check
│   ├── js.yml                  [P0]   lint, typecheck, unit tests, dependency-cruiser
│   ├── contracts.yml           [P0]   regenerate schemas/types/tokens/vectors; fail on diff
│   ├── fuzz.yml                [P1]   scheduled fuzz runs (time-boxed), corpus upload
│   ├── bench.yml               [P1]   benchmarks; compare to baselines
│   ├── bindings.yml            [P4]   build WASM, XCFramework, AAR; size report; conformance
│   ├── web-e2e.yml             [P6]   Playwright matrix
│   ├── mobile.yml              [P8]   simulators/emulators; device-farm jobs (manual or scheduled)
│   ├── api-snapshot.yml        [P5]   fails on unreviewed public API changes
│   ├── docs-examples.yml       [P7]   compile all samples and doc examples
│   └── release.yml             [P11]  signed, reproducible, provenance-attached releases
├── CODEOWNERS                  [P0]   Ownership by area (engines, bindings, adapters, contracts)
└── pull_request_template.md    [P0]   Checklist: invariants, tests, docs, API snapshot, ADR link
```

---

## 14. `spikes/` `[P0][spike]`

```text
spikes/
├── README.md                   # Rules: throwaway; results go to docs/phases/phase-00/spike-results.md
├── wasm-boundary/              # Rust -> WASM size, call cost, React integration
├── uniffi-boundary/            # Swift and Kotlin build, call cost, panic handling, threading
├── rn-route/                   # Minimum React Native call path
├── flutter-route/              # Minimum Flutter call path
├── mobile-text-input-ios/      # UITextInput + IME against a toy model
├── mobile-text-input-android/  # InputConnection + IME against a toy model
├── rendering-design-a-vs-b/    # Same toy model, both strategies
└── web-editing-surface/        # contenteditable vs EditContext on target browsers
```

After Phase 0 each spike is deleted or moved to an archive branch. Production code never imports from `spikes/`.

---

## 15. Git and build hygiene

```text
.gitignore must cover:
  target/            Rust build output
  dist/              Built WASM, XCFramework, AAR
  node_modules/
  **/build/          Gradle/Xcode build output
  *.xcuserstate, .gradle/, .idea/, .vscode/ (except shared settings)
Committed lockfiles: Cargo.lock, pnpm-lock.yaml
```

- Generated files marked `[gen]` are **committed** only if consumers need them without running codegen (decide per package in Phase 4); otherwise they are produced in CI. Either way, CI proves they are up to date.
- Large binaries (corpora, baselines) use Git LFS or are stored outside the repo with checksums, decided in Phase 1.

---

## 16. Phase-by-phase creation checklist

| Phase | Creates |
|---|---|
| P0 | Root config files, workspace, `contracts/` (schemas v1 stub, errors, tokens stub, README), `tools/codegen`, `tools/tokens-gen`, `tools/arch-check`, `tools/size-report`, `crates/ravz-conformance`, `spikes/`, `docs/` skeleton and ADR index, CI for Rust/JS/contracts |
| P1 | `ravz-base`, `ravz-doc`, `contracts/vectors/doc`, `tests/perf`, `tests/security/hostile-inputs`, `tools/vectors`, `tools/bench-compare`, fuzz and bench workflows |
| P2 | `ravz-editor`, `contracts/vectors/editor` |
| P3 | `ravz-render`, `contracts/vectors/render`, `contracts/a11y` |
| P4 | `ravz-api`, `bindings/wasm`, `bindings/uniffi`, `packages/wasm`, `packages/core`, `tools/build`, root `Package.swift`, bindings CI, `tests/conformance/wasm` |
| P5 | `ravz-extension`, `tools/api-snapshot`, `apps/example-extension`, API snapshot CI |
| P6 | `packages/web`, `packages/react`, `packages/testing`, `apps/playground-web`, `apps/example-react-composable`, `tests/e2e/web`, `tests/a11y`, `tests/input-matrix`, `tests/security/xss-corpus` |
| P7 | `packages/react-kit`, `packages/tokens` (full), `packages/icons`, `tools/icons-gen`, `contracts/icons`, `apps/example-react-complete`, `tests/visual`, docs-examples CI |
| P8 | `native/ios`, `native/android`, `tests/conformance/ios|android`, `tests/e2e/mobile`, `apps/example-ios`, `apps/example-android` |
| P9 | `packages/react-native`, `native/flutter`, `bindings/flutter` (if chosen), samples, conformance for both |
| P10 | `ravz-interchange`, `ravz-storage-memory`, `ravz-storage-sqlite`, `packages/storage-indexeddb`, `contracts/vectors/storage|interchange` |
| P11 | `.changeset/`, `tools/release`, `apps/docs-site`, completed `SECURITY.md`, troubleshooting guide, release workflow |

---

## 17. Mismatches and decisions to confirm

1. **Names:** `ravz-*`, `@ravz/*`, and `dev.ravz` availability is unverified. Reserve them in Phase 0.
2. **Single repo vs split repos:** this structure assumes one monorepo through v1. SwiftPM and Flutter distribution may need mirror repos (section 12.3).
3. **Generated files committed or not:** deferred to Phase 4 (section 15).
4. **License:** drives `LICENSE`, `deny.toml` rules, and crates.io publishing.
5. **Task runner for JS** (plain pnpm scripts vs Turborepo or Nx): decided in ADR S05; the tree does not depend on it.
6. **Oracles live inside each crate** under a `testing` feature, not in one shared crate, to avoid circular dev-dependencies. `ravz-base/testing` holds only generic generators.
7. **The existing Go/React Ravz repository** is a separate repository. Its web app becomes the first consumer of this SDK (`apps/` samples are independent of it).
