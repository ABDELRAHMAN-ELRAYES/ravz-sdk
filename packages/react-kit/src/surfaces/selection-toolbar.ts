"use client";

/**
 * Floating Selection Toolbar (`@ravz/react-kit/src/surfaces/selection-toolbar.ts`, §10.4, ADR-K07).
 *
 * Visibility rules:
 * - Shown only for non-collapsed text range selections while editable.
 * - Hidden during IME composition, during pointer drag (appears on pointerup), when selection
 *   collapses, when editor blurs (unless focus moves inside this toolbar), and when selection
 *   rect scrolls outside the visible container/viewport.
 * - Off by default on coarse touch pointers unless `config.showOnTouch === true`.
 * - Keyboard reachable via `Alt+Shift+T`; `Escape` dismisses and returns focus to the editor.
 */

import {
  createElement,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactElement,
} from 'react';
import {
  FloatingLayer,
  useCapabilityDetails,
  useCommands,
  useEffectiveShortcuts,
  useSchemaFeatures,
  useSelection,
  useSurfaceGeometry,
  useUiItems,
  type PlatformShortcutHint,
  type VirtualAnchorRect,
} from '@ravz/react';
import type { PartClassNames } from '../styles/parts';
import { useKitTheme } from '../theme/theme';
import type { CustomItemContext, SelectionToolbarConfig } from '../toolbar/config';
import type { BuiltInItemId } from '../toolbar/items';
import { DEFAULT_SELECTION_TOOLBAR_ITEMS } from '../toolbar/presets';
import { resolveToolbar, type ResolvedToolbar } from '../toolbar/resolve';
import { KitToolbar } from '../toolbar/toolbar-ui';

/** @public */
export interface KitSelectionToolbarProps {
  readonly config?: SelectionToolbarConfig | false | undefined;
  readonly platform?: PlatformShortcutHint | undefined;
  readonly shortcuts?: Readonly<Record<string, string | null>> | undefined;
  readonly onBuiltInAction: (id: BuiltInItemId) => void;
  readonly onChangeBlockType: (blockType: string, props?: Record<string, unknown>) => void;
  readonly onExtensionAction: (commandId: string) => void;
  readonly classNames?: PartClassNames | undefined;
  readonly portalContainer?: Element | DocumentFragment | null | undefined;
}

/** @public */
export function KitSelectionToolbar(props: KitSelectionToolbarProps): ReactElement | null {
  const {
    config,
    platform = 'unknown',
    shortcuts: shortcutOverrides,
    onBuiltInAction,
    onChangeBlockType,
    onExtensionAction,
    classNames,
    portalContainer,
  } = props;

  const themeCtx = useKitTheme();
  const capabilities = useCapabilityDetails();
  const schemaFeatures = useSchemaFeatures();
  const selection = useSelection();
  const geometry = useSurfaceGeometry();
  const { dispatch } = useCommands();
  const extensionItems = useUiItems('selection');
  const shortcuts = useEffectiveShortcuts(platform, shortcutOverrides);

  const [isDragging, setIsDragging] = useState(false);
  const [hasFocusInEditorOrToolbar, setHasFocusInEditorOrToolbar] = useState(true);
  const [dismissedKey, setDismissedKey] = useState<string | null>(null);
  const toolbarContainerRef = useRef<HTMLDivElement | null>(null);
  const prevResolvedRef = useRef<ResolvedToolbar | null>(null);

  const enabled = config !== false && (config?.enabled ?? true);
  const showOnTouch = config !== false && Boolean(config?.showOnTouch);

  const isCoarsePointer = useMemo(() => {
    const surf = geometry.getSurfaceElement();
    const view = surf?.ownerDocument?.defaultView;
    if (!view || typeof view.matchMedia !== 'function') return false;
    return view.matchMedia('(pointer: coarse)').matches;
  }, [geometry, selection]);

  // Track pointer drag on surface so selection toolbar waits until pointerup (§10.4)
  useEffect(() => {
    if (!enabled) return;
    const surf = geometry.getSurfaceElement();
    const doc = surf?.ownerDocument;
    if (!surf || !doc) return;

    const onPointerDown = (): void => setIsDragging(true);
    const onPointerUp = (): void => setIsDragging(false);
    const onFocusIn = (): void => setHasFocusInEditorOrToolbar(true);
    const onFocusOut = (ev: FocusEvent): void => {
      const next = ev.relatedTarget as Node | null;
      if (next && (surf.contains(next) || toolbarContainerRef.current?.contains(next))) {
        return;
      }
      setHasFocusInEditorOrToolbar(false);
    };
    const onKeyDown = (ev: KeyboardEvent): void => {
      // Alt+Shift+T jumps focus into the floating selection toolbar (§10.4, ADR-K07)
      if (ev.altKey && ev.shiftKey && !ev.ctrlKey && !ev.metaKey && ev.key.toLowerCase() === 't') {
        const firstBtn = toolbarContainerRef.current?.querySelector<HTMLElement>(
          'button:not([disabled]), [tabindex="0"]',
        );
        if (firstBtn) {
          ev.preventDefault();
          firstBtn.focus();
        }
      } else if (ev.key === 'Escape' && toolbarContainerRef.current?.contains(ev.target as Node)) {
        ev.preventDefault();
        setDismissedKey(selectionKey);
        surf.focus({ preventScroll: true });
      }
    };

    surf.addEventListener('pointerdown', onPointerDown);
    doc.addEventListener('pointerup', onPointerUp, true);
    surf.addEventListener('focusin', onFocusIn);
    surf.addEventListener('focusout', onFocusOut);
    doc.addEventListener('keydown', onKeyDown, true);
    return () => {
      surf.removeEventListener('pointerdown', onPointerDown);
      doc.removeEventListener('pointerup', onPointerUp, true);
      surf.removeEventListener('focusin', onFocusIn);
      surf.removeEventListener('focusout', onFocusOut);
      doc.removeEventListener('keydown', onKeyDown, true);
    };
  });

  const selectionKey =
    selection.kind === 'range'
      ? `${selection.anchor.blockId}:${selection.anchor.offset.value}-${selection.focus.blockId}:${selection.focus.offset.value}`
      : '';

  const shouldOpen =
    enabled &&
    selection.kind === 'range' &&
    !capabilities.readOnly &&
    !capabilities.isComposing &&
    !isDragging &&
    hasFocusInEditorOrToolbar &&
    (!isCoarsePointer || showOnTouch) &&
    dismissedKey !== selectionKey;

  const getAnchorRect = useCallback((): VirtualAnchorRect | null => {
    const rects = geometry.getSelectionRects(selection);
    const first = rects[0];
    if (!first) return null;
    const surf = geometry.getSurfaceElement();
    const view = surf?.ownerDocument?.defaultView;
    const vh = view?.innerHeight ?? 768;
    // Hide when scrolled out of viewport (§10.4)
    if (first.bottom < 0 || first.top > vh) return null;
    return first;
  }, [geometry, selection]);

  const customContext = useMemo<CustomItemContext>(() => {
    const ctx: CustomItemContext = {
      run: (req) => dispatch(req),
      canRun: (cmdName) => !(cmdName in capabilities.refusalReasons) && !capabilities.readOnly,
      capabilities,
      selection,
      mode: capabilities.readOnly ? 'readOnly' : 'editable',
    };
    return Object.freeze(ctx);
  }, [dispatch, capabilities, selection]);

  const items = config && config.items ? config.items : DEFAULT_SELECTION_TOOLBAR_ITEMS;
  const resolved = useMemo(() => {
    const next = resolveToolbar(
      { items, overflow: 'scroll' },
      {
        capabilities,
        schemaFeatures,
        mode: capabilities.readOnly ? 'readOnly' : 'editable',
        size: 'wide',
        extensionItems,
        messages: themeCtx.messages,
        platform,
        shortcuts,
        customContext,
      },
      prevResolvedRef.current,
    );
    prevResolvedRef.current = next;
    return next;
  }, [
    items,
    capabilities,
    schemaFeatures,
    extensionItems,
    themeCtx.messages,
    platform,
    shortcuts,
    customContext,
  ]);

  if (!shouldOpen) return null;

  return createElement(
    FloatingLayer,
    {
      open: true,
      getAnchorRect,
      placement: 'top',
      offsetPx: 10,
      portalContainer: portalContainer ?? themeCtx.portalContainer,
    },
    createElement(
      'div',
      {
        ref: toolbarContainerRef,
        className: classNames?.['selection-toolbar'],
        'data-ravz-part': 'selection-toolbar',
      },
      createElement(KitToolbar, {
        resolved,
        capabilities,
        schemaFeatures,
        customContext,
        onBuiltInAction,
        onChangeBlockType,
        onExtensionAction,
        primaryEditorToolbar: false,
        ariaLabel: themeCtx.messages['toolbar.selectionLabel'],
        classNames,
        portalContainer: portalContainer ?? themeCtx.portalContainer,
      }),
    ),
  );
}
KitSelectionToolbar.displayName = 'KitSelectionToolbar';
