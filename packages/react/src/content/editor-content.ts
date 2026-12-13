"use client";

/**
 * `<EditorContent />`: Empty Host Element & Island Portal Bridge (`@ravz/react/src/content/editor-content.ts`, §9.4, §13.2).
 *
 * - Renders ONE empty `<div data-ravz-host="true">` on both server and client (zero hydration mismatch).
 * - Never renders document text or block structure through React.
 * - Mounts `@ravz/web` `createSurface` in a commit-phase `useEffect` once the editor reaches `ready`.
 * - Renders developer custom island components strictly inside `[data-ravz-island]` containers via
 *   `ReactDOM.createPortal`, wrapped in `IslandErrorBoundary` so a throwing island never crashes the editor (`§13.2.7`).
 */

import {
  Component,
  createElement,
  forwardRef,
  Fragment,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ComponentType,
  type CSSProperties,
  type ErrorInfo,
  type ForwardedRef,
  type ReactElement,
  type ReactNode,
} from 'react';
import { createPortal } from 'react-dom';
import { RavzError } from '@ravz/core';
import {
  createSurface,
  type AccessibleSurfaceName,
  type AssetResolver,
  type ClipboardCodec,
  type FileIntakeHandler,
  type MountedIslandInstance,
  type PlatformAssistOptions,
  type Surface,
  type SurfaceFocusOptions,
  type TabKeyPolicy,
  type TelemetryOptions,
  type UrlSecurityPolicy,
} from '@ravz/web';
import { useRavzMessages } from '../i18n/context';
import { RavzInternalContext } from '../provider/provider';

/** @public */
export interface IslandComponentProps {
  readonly blockId: string;
  readonly kind: string;
  readonly props: Readonly<Record<string, unknown>>;
  readonly editable: boolean;
}

/** @public */
export type IslandRendererMap = Readonly<Record<string, ComponentType<IslandComponentProps>>>;

/** @public */
export interface EditorContentHandle {
  readonly hostElement: HTMLDivElement | null;
  readonly surface: Surface | null;
  focus(options?: SurfaceFocusOptions): void;
  blur(): void;
}

/** @public */
export interface EditorContentProps {
  readonly accessibleName: AccessibleSurfaceName;
  readonly id?: string | undefined;
  readonly className?: string | undefined;
  readonly style?: CSSProperties | undefined;
  readonly readOnly?: boolean | undefined;
  readonly autoFocus?: boolean | undefined;
  readonly placeholder?: string | undefined;
  readonly lang?: string | undefined;
  readonly dir?: 'ltr' | 'rtl' | 'auto' | undefined;
  readonly platformAssist?: PlatformAssistOptions | undefined;
  readonly tabPolicy?: TabKeyPolicy | undefined;
  readonly resolveAsset?: AssetResolver | undefined;
  readonly urlPolicy?: UrlSecurityPolicy | undefined;
  readonly clipboardCodecs?: readonly ClipboardCodec[] | undefined;
  readonly onFiles?: FileIntakeHandler | undefined;
  readonly islands?: IslandRendererMap | undefined;
  readonly onLinkActivate?: ((href: string) => void) | undefined;
  readonly telemetry?: TelemetryOptions | undefined;
  /** Forbidden: React never reconciles children inside the editable host (`§9.4.1`). */
  readonly children?: never;
}

interface IslandBoundaryProps {
  readonly blockId: string;
  readonly kind: string;
  readonly onFault: (blockId: string, kind: string, err: unknown) => void;
  readonly children?: ReactNode;
}

interface IslandBoundaryState {
  readonly faulted: boolean;
}

class IslandErrorBoundary extends Component<IslandBoundaryProps, IslandBoundaryState> {
  public constructor(props: IslandBoundaryProps) {
    super(props);
    this.state = { faulted: false };
  }

  public static getDerivedStateFromError(): IslandBoundaryState {
    return { faulted: true };
  }

  public componentDidCatch(error: unknown, _info: ErrorInfo): void {
    this.props.onFault(this.props.blockId, this.props.kind, error);
  }

  public render(): ReactNode {
    if (this.state.faulted) {
      return createElement(
        'span',
        { 'data-ravz-island-fault': 'true', role: 'note' },
        `[Island render error: ${this.props.kind}]`,
      );
    }
    return this.props.children ?? null;
  }
}

function assignForwardedRef<T>(ref: ForwardedRef<T>, value: T | null): void {
  if (typeof ref === 'function') {
    ref(value);
  } else if (ref && typeof ref === 'object') {
    ref.current = value;
  }
}

/** @public */
export const EditorContent = forwardRef<EditorContentHandle, EditorContentProps>(
  function EditorContentInner(
    props: EditorContentProps,
    forwardedRef: ForwardedRef<EditorContentHandle>,
  ): ReactElement {
    const ctx = useContext(RavzInternalContext);
    if (!ctx) {
      throw new RavzError(
        'RCT-002',
        'semantic',
        'RCT-002: <EditorContent /> must be rendered inside a <RavzProvider>',
      );
    }

    const catalogMessages = useRavzMessages();
    const hostDivRef = useRef<HTMLDivElement | null>(null);
    const surfaceRef = useRef<Surface | null>(null);
    const [mountedIslands, setMountedIslands] = useState<ReadonlyMap<string, MountedIslandInstance>>(
      () => new Map(),
    );

    const latestPropsRef = useRef(props);
    latestPropsRef.current = props;

    useEffect(() => {
      const hostEl = hostDivRef.current;
      const editor = ctx.editor;
      if (!hostEl || !editor || editor.isDisposed || ctx.status !== 'ready') {
        return;
      }

      const islandKinds = latestPropsRef.current.islands
        ? Object.keys(latestPropsRef.current.islands)
        : [];

      const curProps = latestPropsRef.current;
      const surfOpts = {
        editor,
        accessibleName: curProps.accessibleName,
        ...(curProps.readOnly !== undefined ? { readOnly: curProps.readOnly } : {}),
        ...(curProps.placeholder !== undefined ? { placeholder: curProps.placeholder } : {}),
        ...(curProps.lang !== undefined ? { lang: curProps.lang } : {}),
        ...(curProps.dir !== undefined ? { dir: curProps.dir } : {}),
        ...(curProps.platformAssist !== undefined ? { platformAssist: curProps.platformAssist } : {}),
        ...(curProps.tabPolicy !== undefined ? { tabPolicy: curProps.tabPolicy } : {}),
        messages: catalogMessages,
        ...(curProps.resolveAsset !== undefined ? { resolveAsset: curProps.resolveAsset } : {}),
        ...(curProps.urlPolicy !== undefined ? { urlPolicy: curProps.urlPolicy } : {}),
        ...(curProps.clipboardCodecs !== undefined ? { clipboardCodecs: curProps.clipboardCodecs } : {}),
        ...(curProps.onFiles !== undefined ? { onFiles: curProps.onFiles } : {}),
        ...(curProps.onLinkActivate !== undefined ? { onLinkActivate: curProps.onLinkActivate } : {}),
        ...(curProps.telemetry !== undefined ? { telemetry: curProps.telemetry } : {}),
        onFocusToolbar: () => ctx.focusRegisteredToolbar(),
        onDiagnostic: (d: { code: string; detail: string }) => ctx.emitWebDiagnostic(d),
        islandHost:
          islandKinds.length > 0
            ? {
                supportedKinds: islandKinds,
                onMount(inst: MountedIslandInstance) {
                  setMountedIslands((prev) => {
                    const next = new Map(prev);
                    next.set(inst.blockId, inst);
                    return next;
                  });
                },
                onUpdate(inst: MountedIslandInstance) {
                  setMountedIslands((prev) => {
                    const next = new Map(prev);
                    next.set(inst.blockId, inst);
                    return next;
                  });
                },
                onUnmount(blockId: string) {
                  setMountedIslands((prev) => {
                    if (!prev.has(blockId)) return prev;
                    const next = new Map(prev);
                    next.delete(blockId);
                    return next;
                  });
                },
              }
            : undefined,
      };

      const surface = ctx.testHooks?.mountSurface
        ? ctx.testHooks.mountSurface(hostEl, surfOpts)
        : createSurface(hostEl, surfOpts);

      surfaceRef.current = surface;
      ctx.setActiveSurface(surface);

      if (curProps.autoFocus) {
        surface.focus({ preventScroll: true });
      }

      return () => {
        setMountedIslands(new Map());
        ctx.setActiveSurface(null);
        surfaceRef.current = null;
        surface.dispose();
      };
    }, [ctx.editor, ctx.status]);

    // Sync `readOnly` prop updates dynamically onto `RavzCoreEditor`
    useEffect(() => {
      if (props.readOnly === undefined || !ctx.editor || ctx.editor.isDisposed || ctx.status !== 'ready') {
        return;
      }
      const desired = props.readOnly ? 'readOnly' : 'editable';
      if (ctx.editor.store.getSnapshot().mode !== desired) {
        ctx.editor.callBatch([{ kind: 'set_mode', payload: { mode: desired } }]);
      }
    }, [props.readOnly, ctx.editor, ctx.status]);

    const handleObj = useMemo<EditorContentHandle>(
      () => ({
        get hostElement() {
          return hostDivRef.current;
        },
        get surface() {
          return surfaceRef.current;
        },
        focus(opts?: SurfaceFocusOptions) {
          surfaceRef.current?.focus(opts);
        },
        blur() {
          surfaceRef.current?.blur();
        },
      }),
      [],
    );

    useEffect(() => {
      assignForwardedRef(forwardedRef, handleObj);
      return () => assignForwardedRef(forwardedRef, null);
    }, [forwardedRef, handleObj]);

    const islandPortals: ReactElement[] = [];
    if (props.islands && mountedIslands.size > 0) {
      for (const inst of mountedIslands.values()) {
        const IslandComp = props.islands[inst.kind];
        if (!IslandComp) continue;
        islandPortals.push(
          createPortal(
            createElement(
              IslandErrorBoundary,
              {
                key: `err-${inst.blockId}`,
                blockId: inst.blockId,
                kind: inst.kind,
                onFault: (bid: string, kind: string, err: unknown) => {
                  ctx.emitReactDiagnostic(
                    'RND-CUSTOM-RENDER-FAILED',
                    `Island component '${kind}' (block ${bid}) threw: ${err instanceof Error ? err.message : String(err)}`,
                    'error',
                  );
                },
              },
              createElement(IslandComp, {
                blockId: inst.blockId,
                kind: inst.kind,
                props: inst.props,
                editable: inst.editable,
              }),
            ),
            inst.container,
            `portal-${inst.blockId}`,
          ),
        );
      }
    }

    const hostDiv = createElement('div', {
      ref: hostDivRef,
      id: props.id,
      className: props.className,
      style: props.style,
      'data-ravz-host': 'true',
    });

    if (islandPortals.length === 0) {
      return hostDiv;
    }
    return createElement(Fragment, null, hostDiv, ...islandPortals);
  },
);
EditorContent.displayName = 'EditorContent';
