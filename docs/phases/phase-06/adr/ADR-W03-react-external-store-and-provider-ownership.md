# W03 — React External-Store Subscription, Provider Ownership, and Strict Mode Lifecycle

**Purpose:** Define how `@ravz/react` subscribes to `RavzCoreEditor.store` under React 18 and React 19 concurrent rendering, enforces single-owner disposal (`RCT-001`), and survives `React.StrictMode` double-effect invocation without leaks (`WEB-007`).

- **Status:** Accepted
- **Date Verified:** `2026-12-06`
- **Inputs:** `@ravz/core` `RavzExternalStore` (`ADR-B04`), React `18.3.1` & `19.2.0` verification (`tests/conformance/wasm/react_web_wasm_sdk.test.mjs`, `tests/e2e/web/suite-react-and-a11y.mjs`)

---

## 1. Context

`@ravz/core` owns mutable WASM handles (`RavzCoreEditor`) and exposes an immutable-snapshot external store (`store.getSnapshot()`, `store.subscribeSelector()`). In React 18+ concurrent rendering and `React.StrictMode`, render functions may run multiple times without committing, and commit effects run `setup -> cleanup -> setup` on initial mount in development. Disposing a WASM editor synchronously inside effect cleanup would destroy a live editor mid-mount under Strict Mode, while creating WASM handles during render would leak handles on aborted renders.

---

## 2. Decision

1. **Explicit Exclusive Ownership (`RCT-001`):**
   - `<RavzProvider>` accepts **either** `editor` (host-owned: host creates and disposes; provider never disposes) **or** `createOptions` (provider-owned: provider creates in a commit effect and disposes on final unmount).
   - Passing both or neither throws `RavzError('RCT-001')` immediately.
2. **Strict-Mode-Safe Reference-Counted Microtask Disposal:**
   - Provider-owned editor creation runs exclusively inside `useEffect` (never during render).
   - Effect mount increments `slot.refCount` and clears `slot.disposeScheduled`; effect cleanup decrements `slot.refCount` and schedules `queueMicrotask` disposal only if `slot.refCount === 0` persists after synchronous Strict Mode remount completes.
   - If unmount occurs while `createEditor()` Promise is still in flight, resolution sees `slot.refCount <= 0` and immediately disposes the newly created handle (`verified (automated)` across 100 rapid mount/unmount cycles with `ResourceLedger.assertZero()`).
3. **`useSyncExternalStore` + Referential Stability Guard (`RCT-003`):**
   - All state hooks (`useEditorState`, `useSelection`, `useCapabilities`, `useCommand`, `useUiItems`, `useDiagnostics`) subscribe via React's `useSyncExternalStore` with `SERVER_IDLE_CORE_SNAPSHOT` as `getServerSnapshot`.
   - `useEditorState(selector, isEqual)` memoizes the last selected slice using `isEqual` (default `Object.is`, optional `shallowEqual`) and checks in development whether calling `selector(snapshot)` twice on the identical `CoreSnapshot` produces unequal references, emitting `RCT-003` rather than silently spinning infinite React render loops.
4. **Single Batched Capability & UI-Item Cache Per Revision:**
   - Descendant `ToolbarButton` / `useCommand` hooks register command interest on `RavzProvider`. Per document/selection revision, `RavzProvider` batches capability and `queryUiItems` lookups once and shares the frozen map across all subscribed controls (`1` WASM crossing per keystroke).

---

## 3. Alternatives Considered

- **Creating `RavzCoreEditor` inside `useMemo` / `useState` initializer:** Rejected because aborted concurrent renders and SSR `renderToString` never run `useEffect` cleanup, leaking WASM handles.
- **React peer dependency `< 18.2.0` (`use-sync-external-store` shim package):** Rejected per user decision `A4` and zero-external-npm-dependency law (`ADR-S05`); native `React.useSyncExternalStore` in `>=18.2.0 || ^19.0.0` eliminates third-party shim dependencies.

---

## 4. Consequences

- **Positive:** Zero tearing under concurrent transitions, zero leaks under Strict Mode or mid-init unmount, zero re-renders on unrelated state slices (`modeReRendersOnTextEdit === 0`).
- **Trade-offs:** Consumer schema changes to `createOptions.extensions` require changing `<RavzProvider key={...}>` (`RCT-004`).
