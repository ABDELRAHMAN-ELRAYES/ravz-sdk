# Phase 05 — Normative Specification (`ravz-extension` & Public API Governance)

> **Authority:** Normative source of truth is `crates/ravz-extension`, `crates/ravz-api/src/ext_bridge.rs`, and `tools/api-snapshot/` paired with executable contracts in:
> - Extension Schemas (`v1`, Draft 2020-12): [`extension-manifest.schema.json`](../../../contracts/schemas/v1/extension/extension-manifest.schema.json) · [`contributions.schema.json`](../../../contracts/schemas/v1/extension/contributions.schema.json) · [`ext-diagnostics.schema.json`](../../../contracts/schemas/v1/extension/ext-diagnostics.schema.json) · [`ext-query.schema.json`](../../../contracts/schemas/v1/extension/ext-query.schema.json) · [`test-handler-pack.schema.json`](../../../contracts/schemas/v1/extension/test-handler-pack.schema.json)
> - API Governance Schemas & Registries: [`tiers.schema.json`](../../../contracts/schemas/v1/api/tiers.schema.json) · [`deprecations.schema.json`](../../../contracts/schemas/v1/api/deprecations.schema.json) · [`snapshot.schema.json`](../../../contracts/schemas/v1/api/snapshot.schema.json) · [`tiers.json`](../../../contracts/api/tiers.json) · [`deprecations.json`](../../../contracts/api/deprecations.json)
> - Error & Limit Registry: [`codes.json`](../../../contracts/errors/codes.json) (`EXT-001`..`EXT-022`, `LIM-EXT-*`, rendered to [`docs/invariants.md`](../../invariants.md))
> - Conformance Vectors: `contracts/vectors/extension/**` (`25` single-vector files across `7` categories)

---

## 1. Manifest Contract, Compatibility & Topological Resolution (`manifest.rs`, `compat.rs`, `resolve.rs`)

### 1.1 Hostile-Safe Manifest Validation & Canonical Identity
1. **Bounded Iterative Parse:** Manifests parse via `ravz_doc::parse_json_bounded` under `ExtensionLimits` (`max_manifest_bytes = 262,144 B` -> `LIM-EXT-MANIFEST-BYTES`, `max_json_depth = 16` -> `LIM-EXT-DEPTH`, `max_string_bytes = 256` -> `LIM-EXT-STRING`). Duplicate object keys, floating-point numbers, NUL bytes, lone UTF-16 surrogates, unknown fields (`additionalProperties: false`), and JS prototype-pollution keys (`__proto__`, `constructor`, `prototype`) fail immediately with `EXT-001` / `LIM-EXT-STRING`.
2. **Namespace Ownership (`[Default-D4]`, `EXT-002`, `EXT-009`):**
   - Third-party extension IDs must match `^[a-z][a-z0-9_-]*(\.[a-z][a-z0-9_-]*)+$` (`1..=64` ASCII bytes).
   - Prefixes `ravz.`, `ravz-`, `core.`, and `inline.` are reserved exclusively for first-party built-in dogfooding (`DOGFOOD_BUILTINS_MANIFEST_JSON`). Third-party manifests using reserved IDs fail with `EXT-002`; contributions that do not start with `<extension_id>.` fail with `EXT-009`.
3. **API Compatibility (`EXT-004`) & Experimental Opt-In (`EXT-008`):**
   - `ravzApi` SemVer range is evaluated against `CURRENT_EXTENSION_API_VERSION = "1.0.0"` (`contracts/versions.json`). Non-matching ranges fail registration with `EXT-004`.
   - Declaring any contribution without its corresponding capability in `capabilities[]` fails with `EXT-007`.
   - Declaring `handlers`, `events`, or `decorations` without `"usesExperimental": true` fails with `EXT-008`; valid experimental extensions emit an informational warning diagnostic (`EXT-008`, `severity: "warning"`).
4. **Idempotent Registration (`EXT-003`):**
   - `content_hash = sha256_hex(canonical_json(manifest))`.
   - Re-registering `(id, content_hash, handler_identity)` when identical is an `O(1)` idempotent no-op. Re-registering `id` with a different `content_hash` or different `handler_identity` fails with `EXT-003`.

### 1.2 Order-Independent Dependency Resolution
- Given any permutation of registered manifests, `resolve_extensions` constructs the dependency DAG over `dependencies: [{ id, range, optional }]`:
  - Missing or version-incompatible non-optional dependency -> `Err(EXT-005)`.
  - Missing optional dependency -> omitted cleanly without error.
  - Cycle in dependency graph -> `Err(EXT-006)` with deterministic cycle participant diagnostic.
- Ready zero-indegree nodes are popped from a deterministic priority queue keyed by **`(priority DESC, id_ascii ASC)`**, guaranteeing identical `resolvedOrder`, `schemaFingerprint`, and `canonicalMarkOrder` for any input registration order.

---

## 2. Lifecycle State Machine & Conflict Resolution (`lifecycle.rs`, `conflicts.rs`)

### Diagram 1 — Total 8-State Extension Lifecycle State Machine

```mermaid
stateDiagram-v2
    [*] --> Registered : register_manifest() [valid schema & ravzApi]
    Registered --> Resolved : resolve_extensions() [DAG + SemVer satisfied]
    Resolved --> Activating : activate() [stage contributions]
    Activating --> Active : Commit staged registries
    Activating --> Faulted : Activation / conflict failure
    Active --> Deactivating : deactivate() [0 active required dependents]
    Deactivating --> Inactive : Unmount dynamic contributions
    Inactive --> Activating : activate() [re-enable clean]
    Active --> Faulted : Rolling circuit breaker tripped (EXT-020)
    Faulted --> Activating : reenable_extension() [reset fault window]
    Registered --> Disposed : dispose_extension()
    Resolved --> Disposed : dispose_extension()
    Inactive --> Disposed : dispose_extension()
    Faulted --> Disposed : dispose_extension()
    Disposed --> [*]
```

- **Illegal Lifecycle Transitions (`EXT-015`):** Every `(state, transition)` pair not shown above—including calling `deactivate` on an extension while an active non-optional dependent relies on it, or activating a `Disposed` extension—returns `Err(EXT-015)` without mutating state.
- **Conflict Resolution (`ConflictPolicy::Strict` vs `ConflictPolicy::Lenient`):**

### Diagram 2 — Topological Resolution, Conflict Policy & Staged Rollback Algorithm

```mermaid
flowchart TD
    Start["activate_all() over Registered / Resolved entries"] --> Resolve["Run Kahn Topological Sort (priority DESC, id_ascii ASC)"]
    Resolve --> CloneStage["Clone Staged Registries (Schema, Views, Commands, Keymaps, InputRules, UI)"]
    CloneStage --> Loop["For each ext in resolved_order"]
    Loop --> CheckSlot{"Contribution slot or chord+when already owned?"}
    CheckSlot -->|"No"| Claim["Insert into Staged Registry (owner = ext.id)"]
    CheckSlot -->|"Yes"| Policy{"conflict_policy"}
    Policy -->|"Strict"| Abort["Discard ALL staged registries; keep prior Active set untouched; return Err(EXT-009 / EXT-010)"]
    Policy -->|"Lenient"| SkipLose["Retain first/higher-priority owner; skip colliding item; append Warning ExtDiag (EXT-009 / EXT-010)"]
    Claim & SkipLose --> Next{"More extensions?"}
    Next -->|"Yes"| Loop
    Next -->|"No"| Swap["Atomically install Staged Registries & transition entries to Active"]
```

---

## 3. Contribution Point Contracts (`contributions/`)

| Contribution | Capability | Tier | Normative Rules & Bounds |
| --- | --- | --- | --- |
| **Custom Schema (`blocks`, `inlines`, `marks`)** | `"schema"` | `stable` | Fixed at editor creation (`EXT-017` if registered post-create). Computes deterministic `schemaFingerprint` (SHA-256) and `canonicalMarkOrder` (built-in marks first in canonical order, followed by extension marks sorted by `(priority DESC, mark_kind_ascii ASC)`). |
| **`T1` Declarative Commands (`template`)** | `"commands"` | `stable` | Max `16` steps (`LIM-EXT-TEMPLATE-STEPS`); non-Turing-complete (`insert_text`, `insert_block`, `change_block_type`, `update_properties`, `toggle_mark`, `insert_inline_atom`) with typed `$param` bindings, defaults, and `when` predicates (`editable`, `selectionNonEmpty`, `blockKind`, `all`/`any`). |
| **`T2` Host-Handler Commands (`handler`)** | `"commands"` + `"handlers"` | `experimental` | Requires `usesExperimental: true`. Handler receives immutable `HandlerContext` with **zero locks held** and returns `Propose { ops: ProposedOp[] }`, `NotApplicable`, or `Rejected`. Core validates every `ProposedOp` against `AssembledSchema` (`EXT-012`/`EXT-013`) before committing atomically via `StagedPlanSlot`. |
| **Keymaps (`keymaps`)** | `"keymaps"` | `stable` | Platform-neutral `Mod` (`Meta` on `apple`, `Ctrl` on `standard`), 1- or 2-stroke sequences, `when` context filter, and mandatory suppression (`commandId: null`) whenever IME `CompositionState` is active. |
| **Input Rules (`inputRules`)** | `"input_rules"` | `stable` | Evaluated on trailing UTF-8 window `W <= 64 B` (`max_pattern_window = 64`, `max_pattern_bytes = 128`, `LIM-EXT-PATTERN`) after character insertion outside IME composition. Supports `block_prefix`, `inline_delimited`, and `linear` (pure-`std` Thompson NFA in `O(W * N)` time, zero backtracking; stacked quantifiers `(a+)+`, groups, lookaround, and backreferences rejected at registration with `EXT-008`). Undo reverts only the rule transform first. |
| **Plain-Data UI Items (`uiItems`)** | `"ui_items"` | `stable` | Pure data (`button`, `menu_item`, `slash_item`): mandatory non-empty `label` and `accessibleName`, `group`, `order`, live `enabled`/`active` evaluated from linked command's `when`/`activeWhen`, and `shortcutHint` derived automatically from active keymaps. Non-matching `platforms` emit `EXT-021` warning and omit the item. |
| **Node Views (`nodeViews`)** | `"node_views"` | `stable` | Maps custom block kinds to `ravz_render::ViewSpec` (`semanticsRole`, `viewClass`, `blockRole`, `contentMapping`, `attrMappings`, or `island` with mandatory fallback). |
| **Post-Commit Events (`events`)** | `"events"` + `"handlers"` | `experimental` | Read-only post-commit notifications (`CommitEventView { revision, touched_block_count, selection_changed, origin_extension }`). Cannot mutate state or block commits; throwing observers record a fault toward quarantine (`EXT-014`/`EXT-020`). |
| **Transient Decorations (`decorations`)** | `"decorations"` + `"handlers"` | `experimental` | Returns bounded `Decoration[]` projected through `ravz-render` (`REN-011` clamping, zero document persistence). |

### Diagram 3 — Pure-`std` `O(W * N)` Input Rule Evaluation & Atomic `StagedPlanSlot` Commit

```mermaid
sequenceDiagram
    participant User as Host Intent (insert_text)
    participant Api as RavzRuntime (crates/ravz-api)
    participant Eng as EditorEngine (crates/ravz-editor)
    participant NFA as InputRuleRegistry (Thompson NFA)
    participant Slot as StagedPlanSlot (DeclarativeTemplateBridge)

    User->>Api: intent { intentKind: "insert_text", text: " " }
    Api->>Eng: dispatch_intent (commits character ' ' as History Entry #1)
    Api->>NFA: match_trailing_window(block_text[..cursor], max 64B, composition == None)
    alt Match found (e.g. ":::alert ")
        NFA-->>Api: Matched InputRuleAction (ConvertBlock -> acme.alert.banner, delete prefix)
        Api->>Slot: Stage validated DocOps into StagedPlanSlot
        Api->>Eng: dispatch_command(Command::Custom) [commits transform as History Entry #2]
        Note over Eng: Single Undo reverts rule transform to literal ":::alert "!
    else No match or IME active
        NFA-->>Api: None (0 extra operations)
    end
    Api-->>User: BatchResult (1 boundary crossing, combined PatchOps)
```

---

## 4. Boundary Wire Extensions, Quarantine & Persistence Interplay (`ext_bridge.rs`)

### 4.1 Boundary Protocol Extensions (`v1.0` Additive Capabilities `"ext_host.v1"`, `"ext_handlers.v1"`)
- **`CreateConfig` Additive Fields:** `extensions`, `conflictPolicy` (`"strict"` | `"lenient"`), `extensionPlatform` (`"web"` | `"ios"` | `"android"` | `"macos"` | `"linux"` | `"windows"`), `includeBuiltinDogfood`, `preserveUnknownBlocks`. When all are empty/default, `RavzRuntime::create` takes the **zero-allocation `0`-extension fast path**.
- **`ProtocolRequest` Additive Variants (`9`):** `register_extension`, `activate_extension`, `deactivate_extension`, `dispose_extension`, `reenable_extension`, `ext_command`, `query_extensions`, `query_ui_items`, `resolve_keymap`.
- **Rolling Circuit-Breaker Quarantine (`isolation.rs`):**
  - Single handler call exceeding `5,000 µs` (`5 ms` provisional `handler_budget_us`) emits budget warning `EXT-014` and adds fault weight `1`.
  - Handler panic/throw (`EXT-012`/`EXT-014`), re-entrancy (`EXT-016`), or malformed/invalid proposal (`EXT-012`/`EXT-013`) records fault weight `1` in a bounded `16`-call rolling window (`IsolationConfig`).
  - Reaching total fault weight `>= 3` within the rolling `16`-call window transitions the extension to `ExtensionState::Faulted` (`quarantined: true`), emits `EXT-020` once, and disables its dynamic handler contributions while keeping pure `T1` schema/views and all sibling extensions `Active`. Only an explicit `reenable_extension` call resets quarantine.

### 4.2 Persistence Interplay (`[ADR-X07]`, `EXT-018`, `EXT-019`)

### Diagram 4 — Degradable Persistence Save, Inert Unknown Load & Lossless Reload

```mermaid
stateDiagram-v2
    [*] --> AuthoredWithExt : Export document containing acme.alert.banner #40;kindVersion 1#41;
    AuthoredWithExt --> StampedJSON : Stamp metadata#91;#34;ext.usedExtensions#34;#93; & metadata#91;#34;ext.kindVersions#34;#93;
    StampedJSON --> LoadedWithoutExt : Open with preserveUnknownBlocks = true #40;acme.alert absent#41;
    LoadedWithoutExt --> InertPreserved : Emit EXT-019 warning + project ViewClass#58;#58;Placeholder + preserve raw props/children
    InertPreserved --> ResavedJSON : Edit surrounding paragraphs & export_document
    ResavedJSON --> ReloadedWithExt : Reopen with acme.alert v1 registered
    ReloadedWithExt --> LosslessRestored : Full acme.alert.banner ViewSpec & properties restored #40;EXT-018 if kindVersion mismatched#41;
```

---

## 5. Public API Tiers, Snapshot Diff Classifier & Deprecation Policy (`tools/api-snapshot/`)

### Diagram 5 — Snapshot Diff Classification & Deprecation Window Decision Tree

```mermaid
flowchart TD
    Diff["classifySnapshotDiff(committedSnap, liveSnap, deprecations.json, sdkVersion)"] --> Ver{"extractorVersion equal?"}
    Ver -->|"No"| ToolDrift["TOOLING_DRIFT (distinct from API_CHANGE)"]
    Ver -->|"Yes"| SymCheck["Compare every symbol (tier, kind, signature, members, deprecated)"]
    SymCheck -->|"Stable removed"| HasDep{"In deprecations.json?"}
    HasDep -->|"No"| BreakRem["BREAKING_REMOVAL (Fail CI)"]
    HasDep -->|"sdkVersion < removeNoEarlierThan"| PremRem["PREMATURE_DEPRECATION_REMOVAL (Fail CI)"]
    HasDep -->|"sdkVersion >= removeNoEarlierThan"| PlanRem["PLANNED_MAJOR_REMOVAL (Requires docs/api-review-log.md)"]
    SymCheck -->|"Stable sig/member broken or tier downgraded"| BreakSig["BREAKING_SIGNATURE_CHANGE / BREAKING_TIER_DOWNGRADE"]
    SymCheck -->|"Stable deprecated false -> true"| DepRec{"Matching deprecations.json + native attr?"}
    DepRec -->|"No"| MissDep["MISSING_DEPRECATION_RECORD (Fail CI)"]
    DepRec -->|"Yes"| DepAdd["DEPRECATION_ADDED (Non-breaking; requires review log)"]
    SymCheck -->|"New stable symbol or member"| AddStab["ADDITIVE_STABLE / ADDITIVE_MEMBER (Requires review log)"]
    SymCheck -->|"Experimental / Internal changed"| ExpChg["EXPERIMENTAL_MODIFIED (Allowed in minor; snapshot update required)"]
```

---

## 6. Registered Extension Error & Limit Codes (`EXT-001`..`EXT-022`, `LIM-EXT-*`)

| Code | Class | Severity / Trigger |
| --- | --- | --- |
| `EXT-001` | `syntax` | Malformed manifest JSON, unknown key, float, duplicate key, or prototype-pollution key (`__proto__`/`constructor`/`prototype`). |
| `EXT-002` | `semantic` | Invalid extension ID syntax or unauthorized use of reserved first-party namespace (`ravz.*`, `ravz-*`, `core.*`, `inline.*`). |
| `EXT-003` | `semantic` | Duplicate extension registration with differing `content_hash` or differing `handler_identity`. |
| `EXT-004` | `unsupported` | Manifest `ravzApi` SemVer range incompatible with host `CURRENT_EXTENSION_API_VERSION` (`1.0.0`). |
| `EXT-005` | `semantic` | Missing or SemVer-incompatible required extension dependency. |
| `EXT-006` | `semantic` | Circular dependency detected in extension resolution graph. |
| `EXT-007` | `security` | Contribution declared without declaring corresponding capability in `manifest.capabilities`. |
| `EXT-008` | `semantic` | Invalid contribution contract, forbidden backtracking metacharacter in `linear` input rule, or missing `usesExperimental: true`. |
| `EXT-009` | `semantic` | Schema/command/contribution ID namespace violation or collision (`Error` in `Strict`, `Warning` in `Lenient`). |
| `EXT-010` | `semantic` | Keybinding `(chord, when)` collision between extensions (`Error` in `Strict`, `Warning` in `Lenient`). |
| `EXT-011` | `semantic` | Input rule collision or invalid delimiter/prefix specification. |
| `EXT-012` | `syntax` | Malformed or empty `T2` host-handler response/proposal payload. |
| `EXT-013` | `semantic` | `T2` host-handler proposed unknown block/inline kind or schema-invalid property value. |
| `EXT-014` | `internal` | `T2` host handler threw/panicked or exceeded single-call execution budget (`10,000 µs`). |
| `EXT-015` | `semantic` | Illegal lifecycle state transition (e.g., deactivating an extension required by an active dependent). |
| `EXT-016` | `semantic` | Prohibited synchronous re-entrant editor call from inside an active `T2` host handler (`REENTRANT_CALL`). |
| `EXT-017` | `unsupported` | Attempted post-creation registration of a schema-contributing extension (`blocks`, `inlines`, `marks`, `nodeViews`). |
| `EXT-018` | `semantic` | Loaded document `ext.kindVersions` entry mismatches registered extension `kindVersion` (warning diagnostic). |
| `EXT-019` | `unsupported` | Loaded document references missing extension in `ext.usedExtensions` under `preserveUnknownBlocks` (warning diagnostic). |
| `EXT-020` | `internal` | Extension quarantined (`Faulted`) after tripping rolling circuit breaker (`>= 3` faults in `5` calls). |
| `EXT-021` | `unsupported` | Platform-filtered contribution omitted on non-matching `extensionPlatform` (informational warning). |
| `EXT-022` | `semantic` | Unknown extension ID or unknown extension command ID referenced in request. |
| `LIM-EXT-*` | `limit` | Pre-allocation / structural ceiling exceeded (`MANIFEST-BYTES`, `DEPTH`, `EXTENSIONS`, `DEPENDENCIES`, `CONTRIBUTIONS`, `HANDLERS`, `TEMPLATE-STEPS`, `INPUT-WINDOW`, `STRING`, `PROPOSAL-OPS`, `DECORATIONS`, `DIAGNOSTICS`). |
