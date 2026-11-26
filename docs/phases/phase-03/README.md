# Phase 03 — C-ABI FFI, Rendering Engine & React Native SDK

> **Status:** Implemented (`bindings/ffi`, `packages/react-native`)

## Context

**What this phase is:** Phase 03 is the **C-ABI FFI Bridge and React Native SDK** layer (`bindings/ffi` + `packages/react-native`) that connects the pure-Rust core engines (Phases 01–02) to host mobile applications.

**What it does:** It wraps the Rust editor behind a panic-safe `extern "C"` ABI with opaque handles and compact `O(touched)` delta wire updates, binds it synchronously into React Native's New Architecture via a C++17 JSI `HostObject`, and provides a zero-dependency React Native UI layer with `useSyncExternalStore` per-block subscriptions, UTF-16/IME/RTL/Emoji input handling, 12 memoized block renderers, per-block error boundaries, themes, and editing overlays.

## 1. Phase 03 Architecture Overview

Phase 03 exposes `ravz-sdk`'s pure-Rust `std` Block Document Engine and Headless Editor Engine through:

1. **`bindings/ffi/` (`ravz-ffi`)** — Hand-written, panic-free `extern "C"` C-ABI binding (`ravz_ffi.h`) with opaque handles, explicit RAII-friendly buffer destructors (`ravz_buffer_free`), precomputed UTF-16 run offsets, and compact delta wire encoding (`FFI-003`).
2. **`packages/react-native/` (`@ravz/react-native`)** — Zero-runtime-dependency React Native New Architecture SDK linking `libravz_ffi` synchronously via C++17 `RavzJsiHostObject`, featuring a targeted `useSyncExternalStore` external store, IME/UTF-16/RTL/Emoji input adapter, 12 built-in memoized block renderers, per-block error boundaries, light/dark themes, and opt-in `src/layout-index/`.

```mermaid
flowchart LR
    subgraph Core["Shared Pure Rust Core (forbid unsafe_code)"]
        P2["ravz-editor (EditorState, Commands, Intents)"]
    end
    subgraph FFI["bindings/ffi (extern C + catch_unwind)"]
        ABI["ravz_ffi.h -> RavzOwnedBuffer + O(touched) Delta"]
    end
    subgraph JSI["packages/react-native/cpp"]
        HO["UniqueEditorHandle / UniqueRavzBuffer + RavzJsiHostObject"]
    end
    subgraph UI["packages/react-native/src (Zero Deps)"]
        AD["InputController (INP-002 IME Lock, INP-003 Selection Guard)"]
        ST["EditorStore (Per-ID Buckets, === Identity)"]
        RD["BuiltInBlocks (12 Renderers + ErrorBoundary + Fallback)"]
        OV["Overlays (Toolbar, Slash Menu, Block Actions, Drop Line)"]
    end

    P2 <--> ABI <--> HO <--> AD
    HO <--> ST
    ST --> RD
    ST --> OV
    AD <--> RD
```

---

## 2. Active IME Composition & UTF-16 Selection Pipeline

```mermaid
sequenceDiagram
    participant OS as OS Keyboard / IME
    participant AD as InputController (JS)
    participant JSI as RavzJsiHostObject (C++)
    participant RS as EditorEngine (Rust)

    OS->>AD: onCompositionStart()
    AD->>JSI: dispatchIntent(StartComposition)
    JSI->>RS: ravz_editor_dispatch_intent()
    RS-->>AD: composition.active = true (Lock TextInput value prop)
    OS->>AD: onCompositionUpdate("ni")
    AD->>JSI: dispatchIntent(UpdateComposition)
    Note over RS: Zero doc mutations, zero undo entries (CMP-001)
    OS->>AD: onCompositionEnd("你好")
    AD->>JSI: dispatchIntent(CommitComposition)
    RS-->>AD: Minimal diff committed + 1 undo group (CMP-002)
    Note over AD: Unlock value prop & sync UTF-16 selection under INP-003 guard
```

---

## 3. Granular Store Reference Identity & Zero Re-Render Flow

`EditorStore` separates notifications into per-block ID buckets (`subscribeBlock`), per-parent child buckets (`subscribeParent`), selection listeners, toolbar listeners, and composition listeners.

```mermaid
flowchart TD
    D["FFI out_delta (~1.1 KiB on 50k doc)"] --> S["EditorStore.applyDelta()"]
    S --> U["Replace ONLY upsertedBlocks & affected parentChildren"]
    U --> N1["Notify subscribeBlock(editedId)"]
    U --> N0["Untouched 999+ blocks keep === reference -> 0 re-renders"]
    S --> Sel{"selectionChanged?"}
    Sel -->|Yes| NS["Notify FormattingToolbar / Active Block Selection"]
```
