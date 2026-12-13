"use client";

/**
 * Selector-Based Hooks over `@ravz/core` External Store (`@ravz/react/src/hooks/hooks.ts`, §9.3, ADR-W03).
 *
 * - Tear-free concurrent React rendering via `useSyncExternalStore` + `SERVER_IDLE_CORE_SNAPSHOT`.
 * - Slice-isolated subscriptions (`useSelection` never re-renders on unrelated slice changes).
 * - Development selector-stability verification (`RCT-003`).
 * - Single batched engine capability call per revision (`§9.3.4`).
 */

import {
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useSyncExternalStore,
} from 'react';
import {
  commands,
  RavzError,
  type BoundaryEventWire,
  type CommandDispatchOutcome,
  type CommandPayload,
  type CoreSnapshot,
  type MarkKindWire,
  type RavzCoreEditor,
  type ResolvedUiItemWire,
  type WireSelection,
} from '@ravz/core';
import { normalizeEngineSelectionWire } from '../internal/selection-view';
import {
  RavzInternalContext,
  type EditorLifecycleStatus,
  type InternalProviderContextValue,
  type RavzDiagnosticItem,
} from '../provider/provider';
import { isDevelopmentMode, SERVER_IDLE_CORE_SNAPSHOT } from '../ssr';

function useRequiredProviderContext(): InternalProviderContextValue {
  const ctx = useContext(RavzInternalContext);
  if (!ctx) {
    throw new RavzError(
      'RCT-002',
      'semantic',
      'RCT-002: Ravz hook must be called inside a <RavzProvider>',
    );
  }
  return ctx;
}

/**
 * Shallow object/array equality comparator for selector results (`§9.3.3`).
 * @public
 */
export function shallowEqual<T>(a: T, b: T): boolean {
  if (Object.is(a, b)) return true;
  if (typeof a !== 'object' || a === null || typeof b !== 'object' || b === null) {
    return false;
  }
  if (Array.isArray(a) && Array.isArray(b)) {
    if (a.length !== b.length) return false;
    for (let i = 0; i < a.length; i++) {
      if (!Object.is(a[i], b[i])) return false;
    }
    return true;
  }
  const keysA = Object.keys(a);
  const keysB = Object.keys(b);
  if (keysA.length !== keysB.length) return false;
  const recA = a as Record<string, unknown>;
  const recB = b as Record<string, unknown>;
  for (const k of keysA) {
    if (!Object.prototype.hasOwnProperty.call(recB, k) || !Object.is(recA[k], recB[k])) {
      return false;
    }
  }
  return true;
}

/** @public */
export interface EditorStatusSnapshot {
  readonly status: EditorLifecycleStatus;
  readonly isReady: boolean;
  readonly error: RavzError | null;
}

/**
 * Returns the provider's lifecycle status (`idle`, `initializing`, `ready`, `error`, `disposing`, `disposed`).
 * Safe to call during SSR and before WASM initialization completes (`§9.1`).
 * @public
 */
export function useEditorStatus(): EditorStatusSnapshot {
  const ctx = useRequiredProviderContext();
  const actualStatus: EditorLifecycleStatus =
    ctx.editor && ctx.editor.isDisposed ? 'disposed' : ctx.status;
  return useMemo(
    () =>
      Object.freeze({
        status: actualStatus,
        isReady: actualStatus === 'ready' && ctx.editor !== null && !ctx.editor.isDisposed,
        error: ctx.error,
      }),
    [actualStatus, ctx.editor, ctx.error],
  );
}

/**
 * Nullable editor accessor returning `RavzCoreEditor | null` while initializing or on the server (`§9.1`).
 * Throws `RCT-002` outside `<RavzProvider>` and `RCT-005` if the editor has been disposed.
 * @public
 */
export function useOptionalEditor(): RavzCoreEditor | null {
  const ctx = useRequiredProviderContext();
  if (ctx.editor && ctx.editor.isDisposed) {
    throw new RavzError('RCT-005', 'semantic', 'RCT-005: Cannot access a disposed RavzCoreEditor');
  }
  return ctx.editor;
}

/**
 * Strict editor accessor returning a ready `RavzCoreEditor` (`§9.1`).
 * Throws `RCT-002` outside `<RavzProvider>`, `RCT-005` if disposed, or `INVALID_ARGUMENT` if called before `status === 'ready'`.
 * @public
 */
export function useEditor(): RavzCoreEditor {
  const ctx = useRequiredProviderContext();
  if (ctx.editor && ctx.editor.isDisposed) {
    throw new RavzError('RCT-005', 'semantic', 'RCT-005: Cannot access a disposed RavzCoreEditor');
  }
  if (!ctx.editor || ctx.status !== 'ready') {
    throw new RavzError(
      'INVALID_ARGUMENT',
      'semantic',
      `useEditor() requires status === 'ready' (current status: '${ctx.status}'). Guard with useEditorStatus().isReady or use useOptionalEditor().`,
    );
  }
  return ctx.editor;
}

/**
 * Subscribes to a derived slice of `CoreSnapshot` with `isEqual` memoization and dev-mode `RCT-003`
 * unstable-selector detection (`§9.3.1`–`§9.3.3`).
 * @public
 */
export function useEditorState<T>(
  selector: (snapshot: CoreSnapshot) => T,
  isEqual: (a: T, b: T) => boolean = Object.is,
): T {
  const ctx = useRequiredProviderContext();
  const editor = ctx.editor;

  const selectorRef = useRef(selector);
  selectorRef.current = selector;
  const equalRef = useRef(isEqual);
  equalRef.current = isEqual;

  const cacheRef = useRef<{ hasVal: boolean; snap: CoreSnapshot | null; val: T | undefined }>({
    hasVal: false,
    snap: null,
    val: undefined,
  });
  const warnedUnstableRef = useRef(false);

  const subscribe = useCallback(
    (onStoreChange: () => void) => {
      if (!editor || editor.isDisposed) return () => {};
      return editor.store.subscribe(() => {
        if (editor.isDisposed) return;
        const nextSnap = editor.store.getSnapshot();
        const nextVal = selectorRef.current(nextSnap);
        if (!cacheRef.current.hasVal || !equalRef.current(cacheRef.current.val as T, nextVal)) {
          cacheRef.current = { hasVal: true, snap: nextSnap, val: nextVal };
          onStoreChange();
        } else {
          cacheRef.current.snap = nextSnap;
        }
      });
    },
    [editor],
  );

  const getSnapshot = useCallback((): T => {
    const rawSnap =
      editor && !editor.isDisposed ? editor.store.getSnapshot() : SERVER_IDLE_CORE_SNAPSHOT;
    if (cacheRef.current.hasVal && cacheRef.current.snap === rawSnap) {
      return cacheRef.current.val as T;
    }
    const first = selectorRef.current(rawSnap);
    if (isDevelopmentMode() && !warnedUnstableRef.current) {
      const second = selectorRef.current(rawSnap);
      if (!equalRef.current(first, second)) {
        warnedUnstableRef.current = true;
        ctx.emitReactDiagnostic(
          'RCT-003',
          'RCT-003: Selector passed to useEditorState returned a fresh unequal value on identical CoreSnapshot input. Memoize object literals or pass shallowEqual.',
          'warning',
        );
      }
    }
    if (cacheRef.current.hasVal && equalRef.current(cacheRef.current.val as T, first)) {
      cacheRef.current.snap = rawSnap;
      return cacheRef.current.val as T;
    }
    cacheRef.current = { hasVal: true, snap: rawSnap, val: first };
    return first;
  }, [editor, ctx]);

  const getServerSnapshot = useCallback((): T => {
    return selectorRef.current(SERVER_IDLE_CORE_SNAPSHOT);
  }, []);

  return useSyncExternalStore(subscribe, getSnapshot, getServerSnapshot);
}

/**
 * Subscribes exclusively to the normalized `WireSelection` slice (`§9.3.2`–`§9.3.3`).
 * Components using `useSelection()` do not re-render when unrelated metadata/capabilities change.
 * @public
 */
export function useSelection(): WireSelection {
  return useEditorState(
    (snap) => normalizeEngineSelectionWire(snap.selection),
    shallowWireSelectionEqual,
  );
}

function shallowWireSelectionEqual(a: WireSelection, b: WireSelection): boolean {
  if (a.kind !== b.kind) return false;
  if (a.kind === 'none') return true;
  if (a.kind === 'collapsed' && b.kind === 'collapsed') {
    return (
      a.position.blockId === b.position.blockId &&
      a.position.offset.value === b.position.offset.value
    );
  }
  if (a.kind === 'range' && b.kind === 'range') {
    return (
      a.anchor.blockId === b.anchor.blockId &&
      a.anchor.offset.value === b.anchor.offset.value &&
      a.focus.blockId === b.focus.blockId &&
      a.focus.offset.value === b.focus.offset.value
    );
  }
  if (a.kind === 'blocks' && b.kind === 'blocks') {
    return a.blockIds.length === b.blockIds.length && a.blockIds.every((x, i) => x === b.blockIds[i]);
  }
  return false;
}

/** @public */
export interface EditorCommandDispatcher {
  readonly dispatch: (command: CommandPayload) => CommandDispatchOutcome;
  readonly executeExtensionCommand: (commandId: string, args?: Record<string, unknown>) => CommandDispatchOutcome;
  readonly commands: typeof commands;
}

/**
 * Returns a referentially stable command dispatcher bound to the enclosing provider (`§9.3.2`).
 * Throws `RCT-005` if invoked after disposal.
 * @public
 */
export function useCommands(): EditorCommandDispatcher {
  const ctx = useRequiredProviderContext();
  return useMemo<EditorCommandDispatcher>(
    () =>
      Object.freeze({
        commands,
        dispatch(command: CommandPayload): CommandDispatchOutcome {
          if (!ctx.editor || ctx.editor.isDisposed || ctx.status === 'disposed') {
            throw new RavzError('RCT-005', 'semantic', 'RCT-005: Cannot dispatch command on a disposed editor');
          }
          const out = ctx.editor.dispatch(command);
          const surf = ctx.getActiveSurface();
          if (surf && !surf.isDisposed) {
            // Keep DOM selection synced if blurred command ran
          }
          return out;
        },
        executeExtensionCommand(commandId: string, args?: Record<string, unknown>): CommandDispatchOutcome {
          if (!ctx.editor || ctx.editor.isDisposed || ctx.status === 'disposed') {
            throw new RavzError('RCT-005', 'semantic', 'RCT-005: Cannot execute extension command on a disposed editor');
          }
          return ctx.editor.executeExtensionCommand(commandId, args);
        },
      }),
    [ctx],
  );
}

/** @public */
export interface BoundCommandState {
  readonly enabled: boolean;
  readonly active: boolean;
  readonly run: (args?: Record<string, unknown>) => CommandDispatchOutcome;
}

const BUILTIN_MARK_COMMANDS: Readonly<Record<string, MarkKindWire>> = {
  'mark:bold': 'bold',
  'mark:italic': 'italic',
  'mark:underline': 'underline',
  'mark:strikethrough': 'strikethrough',
  'mark:code': 'code',
};

function mapCanonicalEngineCommandName(commandId: string): string {
  if (commandId.startsWith('mark:')) return 'ToggleMark';
  if (commandId === 'undo') return 'Undo';
  if (commandId === 'redo') return 'Redo';
  return commandId;
}

/**
 * Subscribes to `{ run, enabled, active }` for a built-in (`Undo`, `Redo`, `mark:bold`, etc.) or
 * extension command ID (`acme.alert.insert`), sharing the provider's single batched capability query (`§9.3.4`).
 * @public
 */
export function useCommand(
  commandId: string,
  options?: { readonly returnFocusToSurface?: boolean | undefined },
): BoundCommandState {
  const ctx = useRequiredProviderContext();
  const engineCmdName = mapCanonicalEngineCommandName(commandId);

  useEffect(() => {
    return ctx.registerCapabilityInterest(engineCmdName);
  }, [ctx, engineCmdName]);

  const stateSlice = useEditorState(
    (snap) => {
      if (!ctx.editor || ctx.editor.isDisposed) {
        return { enabled: false, active: false };
      }
      if (snap.mode === 'readOnly') {
        return { enabled: false, active: false };
      }
      if (commandId === 'Undo' || commandId === 'undo') {
        return { enabled: snap.history.canUndo, active: false };
      }
      if (commandId === 'Redo' || commandId === 'redo') {
        return { enabled: snap.history.canRedo, active: false };
      }
      const batched = ctx.getBatchedCapabilities(snap.revision);
      const enabled = batched[engineCmdName] ?? (snap.mode === 'editable');
      const markName = BUILTIN_MARK_COMMANDS[commandId];
      let active = false;
      if (markName) {
        active = isMarkActiveAtCurrentSelection(snap, markName);
      } else {
        const extItem = ctx.getCachedUiItems(snap.revision).find((i) => i.commandId === commandId);
        if (extItem) {
          return { enabled: extItem.enabled, active: extItem.active };
        }
      }
      return { enabled, active };
    },
    shallowEqual,
  );

  const returnFocus = options?.returnFocusToSurface ?? true;

  const run = useCallback(
    (args?: Record<string, unknown>): CommandDispatchOutcome => {
      if (!ctx.editor || ctx.editor.isDisposed || ctx.status === 'disposed') {
        throw new RavzError('RCT-005', 'semantic', 'RCT-005: Cannot run command on a disposed editor');
      }
      let out: CommandDispatchOutcome;
      const mark = BUILTIN_MARK_COMMANDS[commandId];
      if (mark) {
        out = ctx.editor.dispatch(commands.toggleMark(mark));
      } else if (commandId === 'Undo' || commandId === 'undo') {
        out = ctx.editor.dispatch(commands.undo());
      } else if (commandId === 'Redo' || commandId === 'redo') {
        out = ctx.editor.dispatch(commands.redo());
      } else if (commandId.includes('.')) {
        out = ctx.editor.executeExtensionCommand(commandId, args);
      } else {
        out = ctx.editor.dispatch({ name: commandId } as CommandPayload);
      }
      if (returnFocus) {
        ctx.getActiveSurface()?.focus({ preventScroll: true });
      }
      return out;
    },
    [ctx, commandId, returnFocus],
  );

  return useMemo(
    () =>
      Object.freeze({
        enabled: stateSlice.enabled,
        active: stateSlice.active,
        run,
      }),
    [stateSlice.enabled, stateSlice.active, run],
  );
}

function isMarkActiveAtCurrentSelection(snap: CoreSnapshot, mark: MarkKindWire): boolean {
  if (!snap.renderTree) return false;
  const sel = normalizeEngineSelectionWire(snap.selection);
  const targetBlockId =
    sel.kind === 'collapsed'
      ? sel.position.blockId
      : sel.kind === 'range'
        ? sel.anchor.blockId
        : null;
  if (!targetBlockId) return false;

  const findBlock = (nodes: CoreSnapshot['renderTree'] extends infer R ? (R extends { root: infer A } ? A : never) : never): any => {
    for (const n of nodes as readonly any[]) {
      if (String(n.id) === targetBlockId) return n;
      const sub = findBlock(n.children ?? []);
      if (sub) return sub;
    }
    return null;
  };
  const blk = findBlock(snap.renderTree.root);
  if (!blk || !Array.isArray(blk.content?.runs)) return false;

  const targetRole = `inline.${mark === 'textColor' ? 'text_color' : mark}`;
  if (sel.kind !== 'collapsed' && sel.kind !== 'range') return false;
  const off = sel.kind === 'collapsed' ? sel.position.offset.value : Math.min(sel.anchor.offset.value, sel.focus.offset.value);
  let pos = 0;
  for (const r of blk.content.runs) {
    const len = r.hardBreak || r.atom ? 1 : String(r.text ?? '').length;
    const end = pos + len;
    if ((off > pos && off <= end) || (off === 0 && pos === 0 && len > 0)) {
      const styles = Array.isArray(r.styles) ? r.styles : [];
      return styles.some((s: unknown) => {
        if (typeof s === 'string') return s === mark || s === targetRole;
        if (s && typeof s === 'object') {
          const role = String((s as { role?: unknown }).role ?? '');
          return role === mark || role === targetRole;
        }
        return false;
      });
    }
    pos = end;
  }
  return false;
}

/**
 * Batch-subscribes to multiple command availability booleans in ONE boundary call per commit (`§9.3.4`).
 * @public
 */
export function useCapabilities(commandIds: readonly string[]): Readonly<Record<string, boolean>> {
  const ctx = useRequiredProviderContext();
  const sortedKey = commandIds.slice().sort().join(',');

  useEffect(() => {
    const releases = commandIds.map((id) => ctx.registerCapabilityInterest(mapCanonicalEngineCommandName(id)));
    return () => {
      for (const r of releases) r();
    };
  }, [ctx, sortedKey]);

  return useEditorState((snap) => {
    if (!ctx.editor || ctx.editor.isDisposed || snap.mode === 'readOnly') {
      const disabledMap: Record<string, boolean> = {};
      for (const id of commandIds) disabledMap[id] = false;
      return Object.freeze(disabledMap);
    }
    const batched = ctx.getBatchedCapabilities(snap.revision);
    const out: Record<string, boolean> = {};
    for (const id of commandIds) {
      if (id === 'Undo' || id === 'undo') out[id] = snap.history.canUndo;
      else if (id === 'Redo' || id === 'redo') out[id] = snap.history.canRedo;
      else out[id] = batched[mapCanonicalEngineCommandName(id)] ?? true;
    }
    return Object.freeze(out);
  }, shallowEqual);
}

/**
 * Subscribes to boundary commit/patch/snapshot events using the latest-handler ref pattern
 * (zero stale closures, zero re-subscription per render, `§9.3.5`).
 * @public
 */
export function useEditorEvent(
  eventKind: BoundaryEventWire['kind'] | 'change',
  handler: (events: readonly BoundaryEventWire[], snapshot: CoreSnapshot) => void,
): void {
  const ctx = useRequiredProviderContext();
  const handlerRef = useRef(handler);
  handlerRef.current = handler;

  useEffect(() => {
    const editor = ctx.editor;
    if (!editor || editor.isDisposed) return;
    let lastSeq = editor.store.getSnapshot().seq;
    let lastRev = editor.store.getSnapshot().revision;

    return editor.store.subscribe(() => {
      if (editor.isDisposed) return;
      const snap = editor.store.getSnapshot();
      if (eventKind === 'change') {
        if (snap.revision !== lastRev) {
          lastRev = snap.revision;
          lastSeq = snap.seq;
          handlerRef.current(snap.lastEvents, snap);
        }
        return;
      }
      if (snap.seq !== lastSeq) {
        lastSeq = snap.seq;
        const matched = snap.lastEvents.filter((e) => e.kind === eventKind);
        if (matched.length > 0) {
          handlerRef.current(matched, snap);
        }
      }
    });
  }, [ctx.editor, eventKind]);
}

/**
 * Subscribes to structured diagnostics emitted by extensions (`EXT-*`), the web adapter (`WEB-*`),
 * and the React headless layer (`RCT-*`) (`§9.2.6`, `§13.1`).
 * @public
 */
export function useDiagnostics(): readonly RavzDiagnosticItem[] {
  const ctx = useRequiredProviderContext();
  const emptyServer = useCallback((): readonly RavzDiagnosticItem[] => Object.freeze([]), []);
  return useSyncExternalStore(
    ctx.subscribeAuxDiagnostics,
    ctx.getDiagnosticsSnapshot,
    emptyServer,
  );
}

/**
 * Returns Phase 5 resolved extension UI items (`toolbar`, `slash`, `menu`, etc.) as plain data
 * with live `enabled`, `active`, and `shortcutHint` state (`§9.5`, `§13.3`).
 * @public
 */
export function useUiItems(location?: string): readonly ResolvedUiItemWire[] {
  const ctx = useRequiredProviderContext();
  return useEditorState(
    (snap) => {
      // Combine `revision` and selection key so active/enabled refresh on selection changes too
      const selKey = JSON.stringify(snap.selection);
      return ctx.getCachedUiItems(`${snap.revision}:${selKey}:${snap.mode}`, location);
    },
    (a, b) => a.length === b.length && a.every((item, i) => shallowEqual(item, b[i])),
  );
}
