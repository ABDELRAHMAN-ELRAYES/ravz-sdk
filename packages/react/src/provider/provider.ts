"use client";

/**
 * `RavzProvider`: Explicit Editor Lifecycle Ownership, Status State Machine, Batched Capability
 * & Query Cache, and Strict-Mode-Safe Reference-Counted Deferred Disposal
 * (`@ravz/react/src/provider/provider.ts`, §9.1–§9.3, ADR-W03).
 */

import {
  createContext,
  createElement,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactElement,
  type ReactNode,
} from 'react';
import {
  createEditor,
  isRavzError,
  RavzError,
  type CreateCoreEditorOptions,
  type ExtensionDiagnosticWire,
  type RavzCoreEditor,
  type ResolvedUiItemWire,
} from '@ravz/core';
import type { Surface, SurfaceOptions, WebDiagnosticEvent } from '@ravz/web';
import { isDevelopmentMode } from '../ssr';

/** @public */
export type EditorLifecycleStatus =
  | 'idle'
  | 'initializing'
  | 'ready'
  | 'error'
  | 'disposing'
  | 'disposed';

/** @public */
export interface RavzDiagnosticItem {
  readonly source: 'extension' | 'web' | 'react';
  readonly code: string;
  readonly severity: 'error' | 'warning';
  readonly detail: string;
}

/** @public */
export interface RavzProviderProps {
  /** Pre-created host-owned editor. Mutually exclusive with `createOptions` (`RCT-001`). */
  readonly editor?: RavzCoreEditor | undefined;
  /** Options for a provider-owned editor created in commit effect and disposed on final unmount (`RCT-001`). */
  readonly createOptions?: CreateCoreEditorOptions | undefined;
  readonly onDiagnostic?: ((diagnostic: RavzDiagnosticItem) => void) | undefined;
  readonly children?: ReactNode | undefined;
}

export interface InternalProviderSlot {
  editor: RavzCoreEditor | null;
  inFlight: Promise<RavzCoreEditor> | null;
  refCount: number;
  disposeScheduled: boolean;
  disposed: boolean;
  releaseEditorLedger: (() => void) | null;
  initialExtensionsSig: string;
}

export interface ReactLedgerTestHooks {
  readonly acquireEditor?: (label: string) => () => void;
  readonly mountSurface?: (container: HTMLElement, options: SurfaceOptions) => Surface;
}

export interface InternalProviderContextValue {
  readonly status: EditorLifecycleStatus;
  readonly editor: RavzCoreEditor | null;
  readonly error: RavzError | null;
  readonly testHooks: ReactLedgerTestHooks | undefined;
  readonly registerCapabilityInterest: (commandId: string) => () => void;
  readonly getBatchedCapabilities: (revision: string) => Readonly<Record<string, boolean>>;
  readonly getCachedUiItems: (revision: string, kind?: string) => readonly ResolvedUiItemWire[];
  readonly getDiagnosticsSnapshot: () => readonly RavzDiagnosticItem[];
  readonly subscribeAuxDiagnostics: (listener: () => void) => () => void;
  readonly emitReactDiagnostic: (code: string, detail: string, severity?: 'error' | 'warning') => void;
  readonly emitWebDiagnostic: (diag: WebDiagnosticEvent) => void;
  readonly setActiveSurface: (surface: Surface | null) => void;
  readonly getActiveSurface: () => Surface | null;
  readonly setToolbarFocusCallback: (cb: (() => boolean) | null) => void;
  readonly focusRegisteredToolbar: () => boolean;
}

export const RavzInternalContext = createContext<InternalProviderContextValue | null>(null);

export const RavzLedgerTestingContext = createContext<ReactLedgerTestHooks | undefined>(undefined);

function computeExtensionsSignature(exts: CreateCoreEditorOptions['extensions']): string {
  if (!exts || exts.length === 0) return '[]';
  return exts
    .map((e) => {
      if (typeof e === 'string') return e;
      if (e && typeof e === 'object' && 'manifest' in e && e.manifest && typeof e.manifest === 'object') {
        return String((e.manifest as { id?: unknown }).id ?? JSON.stringify(e.manifest));
      }
      return JSON.stringify(e);
    })
    .join('|');
}

/**
 * Provides a `RavzCoreEditor` instance to descendant hooks and headless primitives (`ADR-W03`).
 *
 * Ownership rule (`RCT-001`):
 * - Pass `createOptions` -> `RavzProvider` creates, owns, and disposes the editor.
 * - Pass `editor` -> Host application owns and disposes the editor; `RavzProvider` never disposes it.
 * - Passing both or neither throws `RavzError('RCT-001')`.
 *
 * @public
 */
export function RavzProvider(props: RavzProviderProps): ReactElement {
  const hasEditorProp = props.editor !== undefined;
  const hasOptionsProp = props.createOptions !== undefined;
  if (hasEditorProp === hasOptionsProp) {
    throw new RavzError(
      'RCT-001',
      'semantic',
      'RCT-001: RavzProvider requires exactly one of `editor` (host-owned) or `createOptions` (provider-owned)',
    );
  }

  const testingHooks = useContext(RavzLedgerTestingContext);

  const [status, setStatus] = useState<EditorLifecycleStatus>(() => {
    if (props.editor) {
      return props.editor.isDisposed ? 'disposed' : 'ready';
    }
    return 'idle';
  });
  const [ownedEditor, setOwnedEditor] = useState<RavzCoreEditor | null>(null);
  const [initError, setInitError] = useState<RavzError | null>(null);

  const activeEditor = props.editor ?? ownedEditor;

  // Auxiliary diagnostics store (extension + web + react diagnostics)
  const auxDiagnosticsRef = useRef<RavzDiagnosticItem[]>([]);
  const auxListenersRef = useRef<Set<() => void>>(new Set());
  const notifyAuxListeners = (): void => {
    for (const l of Array.from(auxListenersRef.current)) l();
  };

  const onDiagnosticRef = useRef(props.onDiagnostic);
  onDiagnosticRef.current = props.onDiagnostic;

  const recordDiagnostic = (item: RavzDiagnosticItem): void => {
    if (auxDiagnosticsRef.current.some((d) => d.code === item.code && d.detail === item.detail)) {
      return;
    }
    if (auxDiagnosticsRef.current.length >= 128) {
      auxDiagnosticsRef.current = auxDiagnosticsRef.current.slice(1);
    }
    auxDiagnosticsRef.current = Object.freeze([...auxDiagnosticsRef.current, Object.freeze(item)]) as unknown as RavzDiagnosticItem[];
    onDiagnosticRef.current?.(item);
    queueMicrotask(notifyAuxListeners);
  };

  // Fixed-at-creation `extensions` prop identity check (`§9.2.7`, `RCT-004`)
  const slotRef = useRef<InternalProviderSlot | null>(null);
  if (slotRef.current === null) {
    slotRef.current = {
      editor: null,
      inFlight: null,
      refCount: 0,
      disposeScheduled: false,
      disposed: false,
      releaseEditorLedger: null,
      initialExtensionsSig: computeExtensionsSignature(props.createOptions?.extensions),
    };
  } else if (hasOptionsProp && isDevelopmentMode()) {
    const nextSig = computeExtensionsSignature(props.createOptions?.extensions);
    if (nextSig !== slotRef.current.initialExtensionsSig) {
      recordDiagnostic({
        source: 'react',
        code: 'RCT-004',
        severity: 'warning',
        detail:
          'RCT-004: createOptions.extensions changed after creation and was ignored; change RavzProvider `key` to recreate with a new schema',
      });
    }
  }

  // Strict-Mode-safe commit-phase creation & reference-counted deferred disposal (`§9.2.2`–`§9.2.3`)
  useEffect(() => {
    if (props.editor) {
      setStatus(props.editor.isDisposed ? 'disposed' : 'ready');
      return;
    }

    const slot = slotRef.current!;
    slot.refCount += 1;
    slot.disposeScheduled = false;
    slot.disposed = false;

    if (slot.editor && !slot.editor.isDisposed) {
      setOwnedEditor(slot.editor);
      setStatus('ready');
    } else if (!slot.inFlight) {
      setStatus('initializing');
      const createOpts = props.createOptions!;
      const p = createEditor(createOpts);
      slot.inFlight = p;

      p.then(
        (ed) => {
          slot.inFlight = null;
          if (slot.refCount <= 0 || slot.disposed) {
            ed.dispose();
            return;
          }
          slot.editor = ed;
          slot.releaseEditorLedger = testingHooks?.acquireEditor
            ? testingHooks.acquireEditor(`provider-editor:${ed.handleId}`)
            : null;
          // Seed initial extension diagnostics (`EXT-018`, `EXT-019`, etc.)
          try {
            const extInfo = ed.queryExtensions();
            for (const d of extInfo.diagnostics) {
              recordDiagnostic({
                source: 'extension',
                code: d.code,
                severity: d.severity,
                detail: d.canonical,
              });
            }
          } catch {
            // Ignore if no extensions active
          }
          setOwnedEditor(ed);
          setStatus('ready');
        },
        (err: unknown) => {
          slot.inFlight = null;
          if (slot.refCount <= 0) return;
          const ravzErr = isRavzError(err)
            ? err
            : new RavzError(
                'INVALID_ARGUMENT',
                'internal',
                err instanceof Error ? err.message : String(err),
              );
          setInitError(ravzErr);
          setStatus('error');
        },
      );
    }

    return () => {
      slot.refCount -= 1;
      if (slot.refCount > 0 || slot.disposeScheduled) return;
      slot.disposeScheduled = true;

      // Defer disposal to microtask so React Strict Mode synchronous `mount -> cleanup -> remount`
      // cancels the teardown cleanly and preserves the single editor instance (`§9.2.3`)!
      queueMicrotask(() => {
        if (slot.refCount > 0 || !slot.disposeScheduled) return;
        slot.disposed = true;
        if (slot.editor) {
          const toDispose = slot.editor;
          slot.editor = null;
          toDispose.dispose();
          slot.releaseEditorLedger?.();
          slot.releaseEditorLedger = null;
        }
      });
    };
  }, [props.editor]);

  // Per-revision single batched capability & UI-item caches (`§9.3.4`)
  const subscribedCmdIdsRef = useRef<Map<string, number>>(new Map());
  const capCacheRef = useRef<{ rev: string; key: string; map: Readonly<Record<string, boolean>> }>({
    rev: '',
    key: '',
    map: Object.freeze({}),
  });
  const uiCacheRef = useRef<{ rev: string; items: readonly ResolvedUiItemWire[] }>({
    rev: '',
    items: Object.freeze([]),
  });

  const activeSurfaceRef = useRef<Surface | null>(null);
  const toolbarFocusCbRef = useRef<(() => boolean) | null>(null);

  const ctxValue = useMemo<InternalProviderContextValue>(() => {
    const resolvedStatus: EditorLifecycleStatus =
      activeEditor && activeEditor.isDisposed ? 'disposed' : status;

    return {
      status: resolvedStatus,
      editor: activeEditor ?? null,
      error: initError,
      testHooks: testingHooks,

      registerCapabilityInterest(commandId: string): () => void {
        const prev = subscribedCmdIdsRef.current.get(commandId) ?? 0;
        subscribedCmdIdsRef.current.set(commandId, prev + 1);
        return () => {
          const cur = subscribedCmdIdsRef.current.get(commandId) ?? 0;
          if (cur <= 1) subscribedCmdIdsRef.current.delete(commandId);
          else subscribedCmdIdsRef.current.set(commandId, cur - 1);
        };
      },

      getBatchedCapabilities(revision: string): Readonly<Record<string, boolean>> {
        if (!activeEditor || activeEditor.isDisposed) return Object.freeze({});
        const ids = Array.from(subscribedCmdIdsRef.current.keys()).sort();
        const key = ids.join(',');
        if (capCacheRef.current.rev === revision && capCacheRef.current.key === key) {
          return capCacheRef.current.map;
        }
        // Single coarse-grained boundary call for ALL subscribed command IDs (`§9.3.4`)
        try {
          const batchRes = activeEditor.callBatch([
            { kind: 'query_capabilities', payload: { commands: ids } },
          ]);
          const first = batchRes.results[0];
          const rawCmds =
            first && first.status === 'ok' && first.data.commands && typeof first.data.commands === 'object'
              ? (first.data.commands as Record<string, boolean>)
              : {};
          const frozen = Object.freeze({ ...rawCmds });
          capCacheRef.current = { rev: revision, key, map: frozen };
          return frozen;
        } catch {
          return capCacheRef.current.map;
        }
      },

      getCachedUiItems(revision: string, kind?: string): readonly ResolvedUiItemWire[] {
        if (!activeEditor || activeEditor.isDisposed) return Object.freeze([]);
        if (uiCacheRef.current.rev !== revision) {
          try {
            const res = activeEditor.queryUiItems();
            uiCacheRef.current = { rev: revision, items: Object.freeze([...res.items]) };
            // Also refresh extension diagnostics if quarantine occurred (`EXT-020`)
            const extState = activeEditor.queryExtensions();
            syncExtensionDiagnostics(extState.diagnostics);
          } catch {
            return Object.freeze([]);
          }
        }
        if (kind !== undefined) {
          return Object.freeze(uiCacheRef.current.items.filter((i) => i.kind === kind));
        }
        return uiCacheRef.current.items;
      },

      getDiagnosticsSnapshot(): readonly RavzDiagnosticItem[] {
        return auxDiagnosticsRef.current;
      },

      subscribeAuxDiagnostics(listener: () => void): () => void {
        auxListenersRef.current.add(listener);
        return () => {
          auxListenersRef.current.delete(listener);
        };
      },

      emitReactDiagnostic(code: string, detail: string, severity: 'error' | 'warning' = 'warning'): void {
        recordDiagnostic({ source: 'react', code, severity, detail });
      },

      emitWebDiagnostic(diag: WebDiagnosticEvent): void {
        recordDiagnostic({
          source: 'web',
          code: diag.code,
          severity: diag.code.startsWith('LIM-') || diag.code === 'WEB-014' ? 'error' : 'warning',
          detail: diag.detail,
        });
      },

      setActiveSurface(surface: Surface | null): void {
        activeSurfaceRef.current = surface;
      },

      getActiveSurface(): Surface | null {
        return activeSurfaceRef.current;
      },

      setToolbarFocusCallback(cb: (() => boolean) | null): void {
        toolbarFocusCbRef.current = cb;
      },

      focusRegisteredToolbar(): boolean {
        return toolbarFocusCbRef.current ? toolbarFocusCbRef.current() : false;
      },
    };
  }, [activeEditor, status, initError, testingHooks]);

  function syncExtensionDiagnostics(diags: readonly ExtensionDiagnosticWire[]): void {
    for (const d of diags) {
      recordDiagnostic({
        source: 'extension',
        code: d.code,
        severity: d.severity,
        detail: d.canonical,
      });
    }
  }

  return createElement(RavzInternalContext.Provider, { value: ctxValue }, props.children);
}
