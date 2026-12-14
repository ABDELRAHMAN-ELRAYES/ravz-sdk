"use client";

/**
 * `<RavzEditor>`: The Complete Editor Component for React (`@ravz/react-kit/src/RavzEditor.ts`, §11, §12, ADR-K06).
 *
 * Composed STRICTLY from `@ravz/react` public Layer 1 API, `@ravz/tokens`, `@ravz/icons`,
 * and public Layer 2 exports (`ThemeProvider`, `IconProvider`, `DefaultToolbar`, `KitSelectionToolbar`,
 * `LinkPopover`, `ImageDialog`, `TableInsertDialog`, `TableControls`, `SlashMenu`, `BlockHandle`).
 *
 * Uncontrolled-only per `ADR-W04`: `defaultDocument` initializes once; `onChange` emits summaries;
 * imperative `getDocument()` / `replaceDocument()` handle persistence and whole-document swaps.
 */

import {
  createElement,
  forwardRef,
  useCallback,
  useEffect,
  useImperativeHandle,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type ForwardedRef,
  type ReactElement,
  type ReactNode,
} from 'react';
import {
  assertSingleReactCopy,
  commands,
  EditorContent,
  isRavzError,
  isServerRenderEnvironment,
  PROTOCOL_VERSION,
  RavzError,
  RavzProvider,
  useCapabilityDetails,
  useCommands,
  useEditorEvent,
  useEditorStatus,
  useOptionalEditor,
  useSelection,
  type CoreWasmLoadOptions,
  type CreateCoreEditorOptions,
  type DocumentStoragePort,
  type EditorContentHandle,
  type EditorMode,
  type ExtensionDefinition,
  type PlatformShortcutHint,
  type RavzCoreEditor,
} from '@ravz/react';
import {
  extractDocumentJson,
  summarizeSelection,
  type ChangeInfo,
  type DocumentSource,
  type RavzEditorHandle,
  type SelectionSummary,
} from './handle';
import { formatMessage, resolveMessages } from './i18n/format';
import type { MessageRef, PartialKitMessages } from './i18n/messages';
import { IconProvider, type IconOverrides } from './icons/icons';
import {
  ChromeSurfaceBoundary,
  DefaultErrorFallback,
  DefaultLoadingFallback,
  ShellErrorBoundary,
  type ShellState,
} from './shell/boundaries';
import type { PartClassNames } from './styles/parts';
import { BlockHandle } from './surfaces/block-handle';
import { ImageDialog, type AssetAdapter } from './surfaces/image-dialog';
import { LinkPopover } from './surfaces/link-popover';
import { PageTitle, type PageTitleOptions } from './surfaces/page-title';
import { InsertPanel, OutlinePanel } from './surfaces/panels';
import { KitSelectionToolbar } from './surfaces/selection-toolbar';
import { SlashMenu } from './surfaces/slash-menu';
import { TableAxisMenu } from './surfaces/table-axis-menu';
import { TableInsertDialog } from './surfaces/table-controls';
import {
  applyThemeToElement,
  isThemeDefinition,
  ThemeProvider,
  useKitTheme,
  type ThemeDefinition,
  type ThemeName,
} from './theme/theme';
import {
  classifyContainerWidth,
  type SizeClass,
  type ToolbarConfig,
} from './toolbar/config';
import type { BuiltInItemId } from './toolbar/items';
import { DefaultToolbar } from './toolbar/toolbar-ui';

/** @public */
export interface LayoutOptions {
  readonly height?: string | number | undefined;
  readonly minHeight?: string | number | undefined;
  readonly maxHeight?: string | number | undefined;
  readonly width?: string | number | undefined;
  readonly scrollMode?: 'internal' | 'host' | undefined;
  readonly contentWidth?: 'full' | 'readable' | undefined;
  /** Document canvas presentation: `'flow'` (flat) or `'page'` (elevated paper sheet on tinted canvas). */
  readonly canvas?: 'flow' | 'page' | undefined;
  /** Portal target for floating menus/popovers/dialogs. Default: `'root'` (safe inside host modals, §12.3). */
  readonly portal?: 'root' | 'body' | HTMLElement | undefined;
}

/** @public */
export interface RavzEditorPanelsConfig {
  readonly outline?: boolean | undefined;
  readonly insert?: boolean | undefined;
}

/** @public */
export interface RavzEditorProps {
  // Document and ownership (uncontrolled-only per ADR-W04)
  readonly defaultDocument?: DocumentSource | undefined;
  readonly editor?: RavzCoreEditor | undefined;
  readonly extensions?: readonly (ExtensionDefinition | Record<string, unknown> | string)[] | undefined;
  readonly wasm?: CoreWasmLoadOptions | undefined;
  readonly storage?: DocumentStoragePort | undefined;

  // Mode
  readonly readOnly?: boolean | undefined;
  readonly mode?: EditorMode | undefined;

  // Presentation
  readonly theme?: ThemeName | ThemeDefinition | undefined;
  readonly toolbar?: ToolbarConfig | undefined;
  readonly layout?: LayoutOptions | undefined;
  readonly className?: string | undefined;
  readonly style?: CSSProperties | undefined;
  readonly classNames?: PartClassNames | undefined;
  readonly icons?: IconOverrides | undefined;
  readonly messages?: PartialKitMessages | undefined;
  readonly dir?: 'ltr' | 'rtl' | 'auto' | undefined;
  readonly locale?: string | undefined;
  readonly placeholder?: MessageRef | string | undefined;
  readonly accessibleName?: string | undefined;
  /** Editable non-block Page Title above the document blocks. Default: `true` (block-first mode). */
  readonly pageTitle?: boolean | PageTitleOptions | undefined;
  readonly onTitleChange?: ((title: string) => void) | undefined;
  readonly header?: ReactNode | undefined;
  readonly panels?: RavzEditorPanelsConfig | undefined;
  readonly statusSlot?: ReactNode | undefined;
  readonly fallback?: ReactNode | ((state: ShellState) => ReactNode) | undefined;

  // Behavior
  readonly autoFocus?: boolean | 'start' | 'end' | undefined;
  readonly shortcuts?: Readonly<Record<string, string | null>> | undefined;
  readonly assets?: AssetAdapter | undefined;
  readonly spellCheck?: boolean | undefined;
  readonly enableSlashMenu?: boolean | undefined;
  readonly enableBlockHandle?: boolean | undefined;
  /** Explicit platform hint override for shortcut formatting (`'apple' | 'standard'`). */
  readonly platform?: PlatformShortcutHint | undefined;

  // Notifications (summaries only, never document text)
  readonly onReady?: ((handle: RavzEditorHandle) => void) | undefined;
  readonly onChange?: ((info: ChangeInfo) => void) | undefined;
  readonly onSelectionChange?: ((summary: SelectionSummary) => void) | undefined;
  readonly onFocus?: (() => void) | undefined;
  readonly onBlur?: (() => void) | undefined;
  readonly onError?: ((error: RavzError) => void) | undefined;
}

interface InnerShellProps {
  readonly outerProps: RavzEditorProps;
  readonly forwardedRef: ForwardedRef<RavzEditorHandle>;
  readonly onRetryInit: () => void;
}

function RavzEditorInnerShell(props: InnerShellProps): ReactElement {
  const { outerProps, forwardedRef, onRetryInit } = props;
  const themeCtx = useKitTheme();
  const editorStatus = useEditorStatus();
  const editor = useOptionalEditor();
  const capabilities = useCapabilityDetails();
  const selection = useSelection();
  const { dispatch, executeExtensionCommand } = useCommands();

  const rootRef = useRef<HTMLDivElement | null>(null);
  const contentContainerRef = useRef<HTMLDivElement | null>(null);
  const contentHandleRef = useRef<EditorContentHandle | null>(null);
  const [rootPortalEl, setRootPortalEl] = useState<HTMLDivElement | null>(null);
  const appliedCustomVarsRef = useRef<readonly string[]>([]);

  const [sizeClass, setSizeClass] = useState<SizeClass>('wide');
  const [linkPopoverOpen, setLinkPopoverOpen] = useState(false);
  const [imageDialogOpen, setImageDialogOpen] = useState(false);
  const [tableDialogOpen, setTableDialogOpen] = useState(false);
  const [resolvedPlatform, setResolvedPlatform] = useState<PlatformShortcutHint>(
    outerProps.platform ?? 'unknown',
  );
  const [externalPortalEl, setExternalPortalEl] = useState<HTMLElement | null>(null);

  // Store latest callbacks in refs to guarantee zero stale closures and zero re-subscriptions (§11.2)
  const callbacksRef = useRef({
    onReady: outerProps.onReady,
    onChange: outerProps.onChange,
    onSelectionChange: outerProps.onSelectionChange,
    onFocus: outerProps.onFocus,
    onBlur: outerProps.onBlur,
    onError: outerProps.onError,
  });
  callbacksRef.current = {
    onReady: outerProps.onReady,
    onChange: outerProps.onChange,
    onSelectionChange: outerProps.onSelectionChange,
    onFocus: outerProps.onFocus,
    onBlur: outerProps.onBlur,
    onError: outerProps.onError,
  };

  const reportError = useCallback((err: RavzError) => {
    try {
      callbacksRef.current.onError?.(err);
    } catch (cbErr) {
      if (typeof console !== 'undefined') {
        console.error('[ravz] onError callback threw:', cbErr);
      }
    }
  }, []);

  const safeInvoke = useCallback(
    (label: string, fn: (() => void) | undefined) => {
      if (!fn) return;
      try {
        fn();
      } catch (err) {
        const ravzErr = new RavzError(
          'HOST_CALLBACK_FAILED',
          'semantic',
          `CALLBACK_ERROR in ${label}: ${err instanceof Error ? err.message : String(err)}`,
        );
        if (typeof console !== 'undefined') {
          console.error(`[ravz] ${ravzErr.message}`);
        }
        reportError(ravzErr);
      }
    },
    [reportError],
  );

  // Hydration-safe platform detection (§14.4)
  useEffect(() => {
    if (outerProps.platform) {
      setResolvedPlatform(outerProps.platform);
      return;
    }
    if (typeof navigator !== 'undefined') {
      const apple = /Mac|iPhone|iPad|iPod/i.test(navigator.platform || navigator.userAgent);
      setResolvedPlatform(apple ? 'apple' : 'standard');
    } else {
      setResolvedPlatform('standard');
    }
  }, [outerProps.platform]);

  // Apply theme CSSOM vars to [data-ravz-root]
  useEffect(() => {
    appliedCustomVarsRef.current = applyThemeToElement(
      rootRef.current,
      themeCtx.theme,
      appliedCustomVarsRef.current,
    );
  }, [themeCtx.theme]);

  // Manage portal container scope inheritance (§6.4, §12.3)
  const portalMode = outerProps.layout?.portal ?? 'root';
  useEffect(() => {
    if (portalMode === 'root') {
      setExternalPortalEl(null);
      if (rootPortalEl) {
        applyThemeToElement(rootPortalEl, themeCtx.theme);
      }
      return;
    }
    const hostDoc = rootRef.current?.ownerDocument;
    if (!hostDoc) return;
    const parentTarget = portalMode === 'body' ? hostDoc.body : portalMode;
    if (!parentTarget) return;
    const wrapper = hostDoc.createElement('div');
    wrapper.setAttribute('data-ravz-portal', 'true');
    wrapper.setAttribute('data-dir', themeCtx.dir);
    wrapper.setAttribute('dir', themeCtx.dir);
    applyThemeToElement(wrapper, themeCtx.theme);
    parentTarget.appendChild(wrapper);
    setExternalPortalEl(wrapper);
    return () => {
      wrapper.remove();
      setExternalPortalEl(null);
    };
  }, [portalMode, rootPortalEl, themeCtx.theme, themeCtx.dir]);

  // Container ResizeObserver for `data-size` fallback (`§7.6`, `§12.5`)
  useEffect(() => {
    const el = rootRef.current;
    if (!el || typeof ResizeObserver === 'undefined') return;
    let rafId = 0;
    const ro = new ResizeObserver((entries) => {
      const w = entries[0]?.contentRect.width;
      if (typeof w !== 'number' || w <= 0) return;
      if (rafId) cancelAnimationFrame(rafId);
      rafId = requestAnimationFrame(() => {
        const next = classifyContainerWidth(w);
        setSizeClass((prev) => (prev === next ? prev : next));
      });
    });
    ro.observe(el);
    return () => {
      if (rafId) cancelAnimationFrame(rafId);
      ro.disconnect();
    };
  }, []);

  // Build stable imperative handle (`§11.3`)
  const handleRef = useRef<RavzEditorHandle | null>(null);
  const stableHandle = useMemo<RavzEditorHandle>(() => {
    const h: RavzEditorHandle = {
      focus(opts) {
        contentHandleRef.current?.focus(opts);
      },
      blur() {
        contentHandleRef.current?.blur();
      },
      getDocument() {
        if (!editor || editor.isDisposed) return null;
        return editor.exportDocument().documentJson;
      },
      replaceDocument(source: DocumentSource) {
        if (!editor || editor.isDisposed) return;
        const json = extractDocumentJson(source);
        if (json !== undefined) {
          editor.replaceDocument(json);
        }
      },
      run(request) {
        if (!editor || editor.isDisposed) return null;
        return editor.dispatch(request);
      },
      canRun(commandName) {
        if (!editor || editor.isDisposed || capabilities.readOnly) return false;
        return !(commandName in capabilities.refusalReasons);
      },
      undo() {
        if (!editor || editor.isDisposed) return null;
        return editor.dispatch(commands.undo());
      },
      redo() {
        if (!editor || editor.isDisposed) return null;
        return editor.dispatch(commands.redo());
      },
      getSelectionSummary() {
        return summarizeSelection(selection);
      },
      getEditor() {
        return editor && !editor.isDisposed ? editor : null;
      },
    };
    handleRef.current = h;
    return h;
  }, [editor, capabilities.readOnly, capabilities.refusalReasons, selection]);

  useImperativeHandle(forwardedRef, () => stableHandle, [stableHandle]);

  // Fire `onReady` once per ready editor instance
  const readyFiredForRef = useRef<RavzCoreEditor | null>(null);
  useEffect(() => {
    if (editorStatus.status === 'ready' && editor && readyFiredForRef.current !== editor) {
      readyFiredForRef.current = editor;
      safeInvoke('onReady', () => callbacksRef.current.onReady?.(stableHandle));
    }
  }, [editorStatus.status, editor, stableHandle, safeInvoke]);

  // Fire `onChange` with summary only (never document text, §11.2)
  useEditorEvent('change', (events, snap) => {
    const summary: ChangeInfo = Object.freeze({
      revision: snap.revision,
      eventCount: events.length,
      mode: snap.mode,
    });
    safeInvoke('onChange', () => callbacksRef.current.onChange?.(summary));
  });

  // Fire `onSelectionChange` with summary only
  const prevSelSummaryRef = useRef<string>('');
  useEffect(() => {
    const summary = summarizeSelection(selection);
    const key = `${summary.kind}:${summary.blockId}:${summary.isCollapsed}:${summary.selectedBlockCount}`;
    if (key !== prevSelSummaryRef.current) {
      prevSelSummaryRef.current = key;
      safeInvoke('onSelectionChange', () => callbacksRef.current.onSelectionChange?.(summary));
    }
  }, [selection, safeInvoke]);

  // Report provider initialization errors
  useEffect(() => {
    if (editorStatus.status === 'error' && editorStatus.error) {
      reportError(editorStatus.error);
    }
  }, [editorStatus.status, editorStatus.error, reportError]);

  const effectiveReadOnly =
    outerProps.readOnly !== undefined
      ? outerProps.readOnly
      : outerProps.mode === 'readOnly';

  const scrollMode = outerProps.layout?.scrollMode ?? 'internal';
  const contentWidth = outerProps.layout?.contentWidth ?? 'full';
  const toolbarPlacement =
    outerProps.toolbar === false
      ? 'none'
      : typeof outerProps.toolbar === 'object' && outerProps.toolbar.placement
        ? outerProps.toolbar.placement
        : 'top';

  // Keep floating selection toolbar enabled in block-first mode unless explicitly turned off
  const selectionToolbarConfig =
    typeof outerProps.toolbar === 'object' && outerProps.toolbar.selectionToolbar !== undefined
      ? outerProps.toolbar.selectionToolbar
      : undefined;

  // Listen for `Mod+K` link popover shortcut emitted by the surface
  useEffect(() => {
    const root = rootRef.current;
    if (!root) return;
    const onOpenLink = (): void => setLinkPopoverOpen(true);
    root.addEventListener('ravz:open-link-popover', onOpenLink);
    return () => root.removeEventListener('ravz:open-link-popover', onOpenLink);
  }, []);

  const activePortalTarget: Element | null =
    portalMode === 'root' ? rootPortalEl : externalPortalEl;

  const rootStyle: CSSProperties = {
    ...(outerProps.layout?.height !== undefined ? { height: outerProps.layout.height } : {}),
    ...(outerProps.layout?.minHeight !== undefined ? { minHeight: outerProps.layout.minHeight } : {}),
    ...(outerProps.layout?.maxHeight !== undefined ? { maxHeight: outerProps.layout.maxHeight } : {}),
    ...(outerProps.layout?.width !== undefined ? { width: outerProps.layout.width } : {}),
    ...outerProps.style,
  };

  const placeholderText =
    outerProps.placeholder !== undefined
      ? typeof outerProps.placeholder === 'string'
        ? outerProps.placeholder
        : formatMessage(themeCtx.messages, outerProps.placeholder)
      : themeCtx.messages['editor.placeholder'];

  const handleSelectionToolbarAction = useCallback(
    (id: BuiltInItemId) => {
      if (id === 'link') {
        setLinkPopoverOpen(true);
        return;
      }
      if (id === 'bold' || id === 'italic' || id === 'underline' || id === 'strikethrough' || id === 'code') {
        dispatch(commands.toggleMark(id));
      }
    },
    [dispatch],
  );

  const handleChangeBlockType = useCallback(
    (blockType: string, properties?: Record<string, unknown>) => {
      if (!capabilities.activeBlockId) return;
      dispatch(commands.changeBlockType(capabilities.activeBlockId, blockType, properties));
    },
    [capabilities.activeBlockId, dispatch],
  );

  const handleExtensionAction = useCallback(
    (commandId: string) => {
      executeExtensionCommand(commandId);
    },
    [executeExtensionCommand],
  );

  const isLoading = editorStatus.status === 'idle' || editorStatus.status === 'initializing' || isServerRenderEnvironment();
  const isError = editorStatus.status === 'error' && editorStatus.error !== null;

  const loadingNode =
    typeof outerProps.fallback === 'function'
      ? outerProps.fallback({ status: 'loading' })
      : outerProps.fallback !== undefined
        ? outerProps.fallback
        : createElement(DefaultLoadingFallback, {
            messages: themeCtx.messages,
            className: outerProps.classNames?.loading,
          });

  const errorNode =
    isError && editorStatus.error
      ? typeof outerProps.fallback === 'function'
        ? outerProps.fallback({ status: 'error', error: editorStatus.error, retry: onRetryInit })
        : outerProps.fallback !== undefined
          ? outerProps.fallback
          : createElement(DefaultErrorFallback, {
              error: editorStatus.error,
              messages: themeCtx.messages,
              onRetry: onRetryInit,
              className: outerProps.classNames?.error,
            })
      : null;

  const rootClassName = [outerProps.className, outerProps.classNames?.root].filter(Boolean).join(' ') || undefined;

  return createElement(
    'div',
    {
      ref: rootRef,
      className: rootClassName,
      style: rootStyle,
      dir: themeCtx.dir,
      lang: themeCtx.locale,
      'data-ravz-root': 'true',
      'data-ravz-part': 'root',
      'data-ravz-theme': isThemeDefinition(themeCtx.theme) ? themeCtx.theme.extends : themeCtx.theme,
      'data-ravz-scroll-mode': scrollMode,
      'data-ravz-content-width': contentWidth,
      'data-ravz-canvas': outerProps.layout?.canvas ?? 'flow',
      'data-ravz-toolbar-placement': toolbarPlacement,
      'data-ravz-readonly': effectiveReadOnly ? 'true' : undefined,
      'data-size': sizeClass,
      'data-dir': themeCtx.dir,
      'aria-busy': isLoading ? true : undefined,
      onFocus: () => safeInvoke('onFocus', callbacksRef.current.onFocus),
      onBlur: (ev: { relatedTarget: EventTarget | null }) => {
        const next = ev.relatedTarget as Node | null;
        if (next && rootRef.current?.contains(next)) return;
        safeInvoke('onBlur', callbacksRef.current.onBlur);
      },
    },
    createElement(
      ShellErrorBoundary,
      {
        messages: themeCtx.messages,
        fallback: outerProps.fallback,
        classNames: outerProps.classNames,
        onError: reportError,
      },
      outerProps.toolbar !== undefined && outerProps.toolbar !== false && toolbarPlacement !== 'none'
        ? createElement(
            ChromeSurfaceBoundary,
            {
              surfaceName: 'toolbar',
              showFallback: true,
              fallbackText: themeCtx.messages['editor.surfaceFallback'],
              onError: reportError,
            },
            createElement(DefaultToolbar, {
              config: outerProps.toolbar,
              sizeClass,
              platform: resolvedPlatform,
              shortcuts: outerProps.shortcuts,
              hasAssetAdapter: Boolean(outerProps.assets),
              onOpenLinkPopover: () => setLinkPopoverOpen(true),
              onOpenImageDialog: () => setImageDialogOpen(true),
              onOpenTableDialog: () => setTableDialogOpen(true),
              onCallbackError: (itemId: string, err: unknown) => {
                reportError(
                  new RavzError(
                    'HOST_CALLBACK_FAILED',
                    'semantic',
                    `CALLBACK_ERROR in toolbar item '${itemId}': ${err instanceof Error ? err.message : String(err)}`,
                  ),
                );
              },
              classNames: outerProps.classNames,
              portalContainer: activePortalTarget,
            }),
          )
        : null,
      createElement(
        'div',
        {
          style: {
            display: 'flex',
            flex: '1 1 auto',
            minHeight: 0,
            overflow: 'hidden',
          },
        },
        !isLoading && !isError && outerProps.panels?.outline
          ? createElement(
              ChromeSurfaceBoundary,
              { surfaceName: 'outline-panel', onError: reportError },
              createElement(OutlinePanel, { className: outerProps.classNames?.['outline-panel'] }),
            )
          : null,
        createElement(
          'div',
          {
            style: {
              flex: '1 1 auto',
              minWidth: 0,
              minHeight: 0,
              display: 'flex',
              flexDirection: 'column',
              overflowY: scrollMode === 'internal' ? 'auto' : 'visible',
            },
            onClick: (ev: { target: EventTarget | null; currentTarget: EventTarget | null }) => {
              // Clicking empty space below the last block focuses the editing surface
              if (ev.target === ev.currentTarget) {
                contentHandleRef.current?.focus();
              }
            },
          },
          outerProps.header !== undefined
            ? createElement(
                'div',
                {
                  className: outerProps.classNames?.header,
                  'data-ravz-part': 'header',
                },
                outerProps.header,
              )
            : null,
          createElement(
            'div',
            {
              ref: contentContainerRef,
              className: outerProps.classNames?.content,
              'data-ravz-part': 'content',
            },
            outerProps.pageTitle !== false
              ? createElement(PageTitle, {
                  placeholder:
                    typeof outerProps.pageTitle === 'object'
                      ? outerProps.pageTitle.placeholder
                      : undefined,
                  defaultTitle:
                    typeof outerProps.pageTitle === 'object'
                      ? outerProps.pageTitle.defaultTitle
                      : undefined,
                  readOnly: effectiveReadOnly,
                  className: outerProps.classNames?.['page-title'],
                  onTitleChange: outerProps.onTitleChange,
                  onFocusFirstBlock: () => contentHandleRef.current?.focus(),
                })
              : null,
            isError ? errorNode : null,
            isLoading && !isError ? loadingNode : null,
            createElement(EditorContent, {
              ref: contentHandleRef,
              accessibleName: outerProps.accessibleName ?? themeCtx.messages['editor.accessibleName'],
              readOnly: effectiveReadOnly,
              autoFocus: Boolean(outerProps.autoFocus),
              placeholder: placeholderText,
              dir: themeCtx.dir,
              lang: themeCtx.locale,
              resolveAsset: outerProps.assets?.resolve,
              platformAssist:
                outerProps.spellCheck !== undefined
                  ? { spellcheck: outerProps.spellCheck }
                  : undefined,
            }),
            !isLoading && !isError && (outerProps.enableBlockHandle ?? true)
              ? createElement(
                  ChromeSurfaceBoundary,
                  { surfaceName: 'block-handle', onError: reportError },
                  createElement(BlockHandle, {
                    containerRef: contentContainerRef,
                    classNames: outerProps.classNames,
                    portalContainer: activePortalTarget,
                  }),
                )
              : null,
          ),
        ),
        !isLoading && !isError && outerProps.panels?.insert
          ? createElement(
              ChromeSurfaceBoundary,
              { surfaceName: 'insert-panel', onError: reportError },
              createElement(InsertPanel, {
                readOnly: effectiveReadOnly,
                className: outerProps.classNames?.['insert-panel'],
              }),
            )
          : null,
      ),
      !isLoading && !isError
        ? createElement(
            ChromeSurfaceBoundary,
            { surfaceName: 'selection-toolbar', onError: reportError },
            createElement(KitSelectionToolbar, {
              config: selectionToolbarConfig,
              platform: resolvedPlatform,
              shortcuts: outerProps.shortcuts,
              onBuiltInAction: handleSelectionToolbarAction,
              onChangeBlockType: handleChangeBlockType,
              onExtensionAction: handleExtensionAction,
              classNames: outerProps.classNames,
              portalContainer: activePortalTarget,
            }),
          )
        : null,
      !isLoading && !isError && (outerProps.enableSlashMenu ?? true)
        ? createElement(
            ChromeSurfaceBoundary,
            { surfaceName: 'slash-menu', onError: reportError },
            createElement(SlashMenu, {
              hasAssetAdapter: Boolean(outerProps.assets),
              onRequestImage: () => setImageDialogOpen(true),
              onRequestTable: () => setTableDialogOpen(true),
              classNames: outerProps.classNames,
              portalContainer: activePortalTarget,
            }),
          )
        : null,
      !isLoading && !isError
        ? createElement(
            ChromeSurfaceBoundary,
            { surfaceName: 'link-popover', onError: reportError },
            createElement(LinkPopover, {
              open: linkPopoverOpen,
              onOpenChange: setLinkPopoverOpen,
              classNames: outerProps.classNames,
              portalContainer: activePortalTarget,
            }),
          )
        : null,
      !isLoading && !isError && outerProps.assets
        ? createElement(
            ChromeSurfaceBoundary,
            { surfaceName: 'image-dialog', onError: reportError },
            createElement(ImageDialog, {
              open: imageDialogOpen,
              onOpenChange: setImageDialogOpen,
              assets: outerProps.assets,
              classNames: outerProps.classNames,
              portalContainer: activePortalTarget,
            }),
          )
        : null,
      !isLoading && !isError
        ? createElement(
            ChromeSurfaceBoundary,
            { surfaceName: 'table-axis-menu', onError: reportError },
            createElement(TableAxisMenu, {
              portalContainer: activePortalTarget,
            }),
          )
        : null,
      !isLoading && !isError
        ? createElement(
            ChromeSurfaceBoundary,
            { surfaceName: 'table-dialog', onError: reportError },
            createElement(TableInsertDialog, {
              open: tableDialogOpen,
              onOpenChange: setTableDialogOpen,
              classNames: outerProps.classNames,
              portalContainer: activePortalTarget,
            }),
          )
        : null,
      outerProps.statusSlot !== undefined
        ? createElement(
            'div',
            {
              className: outerProps.classNames?.['status-slot'],
              'data-ravz-part': 'status-slot',
            },
            outerProps.statusSlot,
          )
        : null,
    ),
    portalMode === 'root'
      ? createElement('div', {
          ref: setRootPortalEl,
          'data-ravz-portal': 'true',
          'data-ravz-theme': isThemeDefinition(themeCtx.theme) ? themeCtx.theme.extends : themeCtx.theme,
          'data-dir': themeCtx.dir,
          dir: themeCtx.dir,
        })
      : null,
  );
}

/**
 * Complete, ready-to-use React document editor composed strictly from `@ravz/react` public APIs (`§11`).
 * @public
 */
export const RavzEditor = forwardRef<RavzEditorHandle, RavzEditorProps>(function RavzEditorOuter(
  props: RavzEditorProps,
  forwardedRef: ForwardedRef<RavzEditorHandle>,
): ReactElement {
  const [retryKey, setRetryKey] = useState(0);
  const initialDocJsonRef = useRef<string | undefined>(extractDocumentJson(props.defaultDocument));

  // Runtime peer-copy & protocol compatibility check (§3.2 Rule 3, §17.2, §17.4)
  useEffect(() => {
    assertSingleReactCopy();
    if (PROTOCOL_VERSION !== '1.0' && typeof console !== 'undefined') {
      console.error(`[ravz/react-kit] Unsupported protocol version '${PROTOCOL_VERSION}'; expected '1.0'.`);
    }
  }, []);

  // Warn if `defaultDocument` changes after mount without changing `key` (§11.4)
  useEffect(() => {
    const nextJson = extractDocumentJson(props.defaultDocument);
    if (nextJson !== initialDocJsonRef.current && typeof console !== 'undefined') {
      console.warn(
        '[ravz/react-kit] `defaultDocument` changed after mount and was ignored. Use ref.current.replaceDocument() or change `key`.',
      );
    }
  }, [props.defaultDocument]);

  const createOptions = useMemo<CreateCoreEditorOptions | undefined>(() => {
    if (props.editor !== undefined) return undefined;
    const mode: EditorMode =
      props.readOnly === true || props.mode === 'readOnly' ? 'readOnly' : 'editable';
    return {
      ...(initialDocJsonRef.current !== undefined ? { documentJson: initialDocJsonRef.current } : {}),
      editorMode: mode,
      ...(props.extensions !== undefined ? { extensions: props.extensions } : {}),
      ...(props.wasm !== undefined ? { wasm: props.wasm } : {}),
    };
  }, [props.editor, props.extensions, props.wasm]);

  const resolvedMsgs = useMemo(() => resolveMessages(props.messages), [props.messages]);

  const providerProps =
    props.editor !== undefined
      ? {
          editor: props.editor,
          onDiagnostic: (d: { code: string; severity: string; detail: string }) => {
            if (d.severity === 'error') {
              props.onError?.(new RavzError('INVALID_ARGUMENT', 'semantic', `${d.code}: ${d.detail}`));
            }
          },
        }
      : {
          key: `ravz-owned-${retryKey}`,
          createOptions,
          onDiagnostic: (d: { code: string; severity: string; detail: string }) => {
            if (d.severity === 'error') {
              props.onError?.(new RavzError('INVALID_ARGUMENT', 'semantic', `${d.code}: ${d.detail}`));
            }
          },
        };

  return createElement(
    ThemeProvider,
    {
      theme: props.theme ?? 'elegant',
      dir: props.dir ?? 'ltr',
      locale: props.locale ?? 'en',
      messages: resolvedMsgs,
    },
    createElement(
      IconProvider,
      { icons: props.icons },
      createElement(
        RavzProvider,
        providerProps,
        createElement(RavzEditorInnerShell, {
          outerProps: props,
          forwardedRef,
          onRetryInit: () => setRetryKey((k) => k + 1),
        }),
      ),
    ),
  );
});
RavzEditor.displayName = 'RavzEditor';
