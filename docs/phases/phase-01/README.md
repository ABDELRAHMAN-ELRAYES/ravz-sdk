# Phase 01 — Pillar 1: Block Document Engine

> **Status:** Implemented (`crates/ravz-doc/src/richtext`, `crates/ravz-doc`, `crates/ravz-conformance`, `contracts/schemas/v1/document/`, `tests/conformance/`, `tests/perf/harness/core/`)

## 1. Purpose

Pillar 1 is the single canonical authority for document identity, normalized block storage, parent-child containment, fractional sibling ordering, capability-driven block schemas, normalized UTF-8 rich text, UTF-8 ↔ UTF-16 ↔ extended grapheme coordinate mapping, and versioned JSON serialization.

## 2. Internal Module Architecture

```mermaid
flowchart TD
    subgraph TK["crates/ravz-conformance (Dev-Only — Implemented)"]
        TIds["ids.rs<br/>DeterministicIdGenerator"]
        TPrng["prng.rs<br/>SplitMix64 / XorShift64* + Shrinker"]
        TOrc["oracles.rs<br/>NaiveTreeOracle"]
        TConf["conformance.rs<br/>JSON Vector Runner"]
    end

    subgraph DM["crates/ravz-doc (Implemented — #![forbid(unsafe_code)])"]
        Doc["document.rs<br/>Document + Deleted-ID Guard"]
        Idx["index.rs<br/>Derived ChildrenIndex"]
        Ord["ordering.rs<br/>Base-62 PositionKey + Rebalance"]
        Reg["registry.rs<br/>BlockRegistry (12 Built-Ins)"]
        Blk["block.rs<br/>Block, PropertyMap, MediaRef"]
        Trn["transforms.rs<br/>Insert, Remove, Move, Split, Merge, Type, Patch"]
        Inv["invariants.rs<br/>Cycle, Depth, Schema & Index Validator"]
        Cod["codec.rs & migrations.rs<br/>Iterative Bounded JSON Codec"]
        Ids["ids.rs & error.rs<br/>DocumentId, BlockId, ParentId, DocumentError"]
    end

    subgraph RT["crates/ravz-doc/src/richtext (Implemented — #![forbid(unsafe_code)])"]
        Runs["runs.rs<br/>RichText & InlineSegment"]
        Marks["marks.rs<br/>Mark & Sorted MarkSet"]
        Uni["unicode.rs<br/>UTF-8 <-> UTF-16 & UAX #29 Graphemes"]
        Url["url.rs & error.rs<br/>URL Scheme Allowlist & RichTextError"]
    end

    TK --> DM
    TK --> RT
    Doc --> Idx
    Doc --> Ord
    Doc --> Blk
    Doc --> Ids
    Trn --> Doc
    Trn --> Reg
    Inv --> Doc
    Inv --> Reg
    Cod --> Doc
    Cod --> Reg
    Blk --> Runs
    Blk --> Url
    Runs --> Marks
    Runs --> Uni
    Marks --> Url
```

## 3. Canonical Data Flows

### 3.1 Structural Transformation & Rollback Safety

```mermaid
sequenceDiagram
    participant Caller
    participant Doc as Document (transforms.rs)
    participant Reg as BlockRegistry
    participant Ord as PositionKey / Rebalance
    participant Idx as ChildrenIndex

    Caller->>Doc: transform(args, registry)
    Doc->>Reg: Pre-validate schema, parent ChildConstraint, properties & URLs
    Doc->>Doc: Pre-validate non-zero/non-reused ID, cycle & MAX_NESTING_DEPTH
    alt Any Precondition Fails
        Doc-->>Caller: Err(DocumentError) — Document bit-for-bit unchanged
    else All Preconditions Pass
        Doc->>Ord: PositionKey::between(left, right)
        opt Key > 64 bytes or gap exhausted
            Doc->>Ord: rebalance_children(parent) (localized to 1 parent)
        end
        Doc->>Doc: Update canonical blocks HashMap
        Doc->>Idx: Update derived children_by_parent
        Doc-->>Caller: Ok(result)
    end
```

### 3.2 Untrusted JSON Deserialization Pipeline

```mermaid
flowchart LR
    Raw["Untrusted UTF-8 JSON"] --> Bounds["Pre-check max_payload_bytes"]
    Bounds --> Lex["Iterative Heap-Stack Parser<br/>(depth <= max_json_depth)"]
    Lex --> Mig["MigrationPipeline<br/>(schemaVersion check / upgrade)"]
    Mig --> Build["Decode Blocks & Rebuild ChildrenIndex<br/>(blocks <= max_blocks)"]
    Build --> Val["Document::validate(registry)<br/>(IDs, Cycles, Depth, Schema, URLs)"]
    Val --> Out["Validated Canonical Document"]
```

## 4. Phase 01 Document Index

- [Normative Specification](specification.md)
- [Operations, Resource Limits & Testing](operations-and-testing.md)
- [Phase 01 ADRs (`ADR-D01`..`D10`)](adr/README.md)
