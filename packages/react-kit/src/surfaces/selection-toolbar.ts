"use client";

/**
 * Redesigned Floating Selection Popup Toolbar with Block Switcher, Inline Marks,
 * Link Action, and Color/Highlight Swatch Popover (`@ravz/react-kit/src/surfaces/selection-toolbar.ts`).
 *
 * - Strictly excludes any AI / "Improve" controls.
 * - Zero external dependencies; engine-backed via `@ravz/react` hooks & `commands`.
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
  commands,
  FloatingLayer,
  useCapabilityDetails,
  useCommands,
  useSchemaFeatures,
  useSelection,
  useSurfaceGeometry,
  type PlatformShortcutHint,
  type VirtualAnchorRect,
} from '@ravz/react';
import { KitIcon } from '../icons/icons';
import type { PartClassNames } from '../styles/parts';
import { useKitTheme } from '../theme/theme';
import type { SelectionToolbarConfig } from '../toolbar/config';
import type { BuiltInItemId } from '../toolbar/items';
import { buildBlockTypeOptions } from '../toolbar/toolbar-ui';
import { ColorPickerPanel } from './color-picker';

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
    onBuiltInAction,
    onChangeBlockType,
    classNames,
    portalContainer,
  } = props;

  const themeCtx = useKitTheme();
  const capabilities = useCapabilityDetails();
  const schemaFeatures = useSchemaFeatures();
  const selection = useSelection();
  const geometry = useSurfaceGeometry();
  const { dispatch } = useCommands();

  const [isDragging, setIsDragging] = useState(false);
  const [hasFocusInEditorOrToolbar, setHasFocusInEditorOrToolbar] = useState(true);
  const [dismissedKey, setDismissedKey] = useState<string | null>(null);
  const [openPopover, setOpenPopover] = useState<'block' | 'color' | null>(null);
  const [lastTextColor, setLastTextColor] = useState<string>('default');
  const [lastBgColor, setLastBgColor] = useState<string>('default');
  const toolbarContainerRef = useRef<HTMLDivElement | null>(null);

  const enabled = config !== false && (config?.enabled ?? true);
  const showOnTouch = config !== false && Boolean(config?.showOnTouch);

  const isCoarsePointer = useMemo(() => {
    const surf = geometry.getSurfaceElement();
    const view = surf?.ownerDocument?.defaultView;
    if (!view || typeof view.matchMedia !== 'function') return false;
    return view.matchMedia('(pointer: coarse)').matches;
  }, [geometry, selection]);

  const selectionKey =
    selection.kind === 'range'
      ? `${selection.anchor.blockId}:${selection.anchor.offset.value}-${selection.focus.blockId}:${selection.focus.offset.value}`
      : '';

  useEffect(() => {
    setOpenPopover(null);
  }, [selectionKey]);

  useEffect(() => {
    if (!enabled) return;
    const surf = geometry.getSurfaceElement();
    const doc = surf?.ownerDocument;
    if (!surf || !doc) return;

    const onPointerDown = (ev: PointerEvent): void => {
      if (toolbarContainerRef.current?.contains(ev.target as Node)) return;
      setOpenPopover(null);
      if (surf.contains(ev.target as Node)) {
        setIsDragging(true);
      }
    };
    const onPointerUp = (): void => setIsDragging(false);
    const onFocusIn = (): void => setHasFocusInEditorOrToolbar(true);
    const onFocusOut = (ev: FocusEvent): void => {
      const next = ev.relatedTarget as Node | null;
      if (next && (surf.contains(next) || toolbarContainerRef.current?.contains(next))) {
        return;
      }
      setHasFocusInEditorOrToolbar(false);
      setOpenPopover(null);
    };
    const onKeyDown = (ev: KeyboardEvent): void => {
      if (ev.altKey && ev.shiftKey && !ev.ctrlKey && !ev.metaKey && ev.key.toLowerCase() === 't') {
        const firstBtn = toolbarContainerRef.current?.querySelector<HTMLElement>(
          'button:not([disabled]), [tabindex="0"]',
        );
        if (firstBtn) {
          ev.preventDefault();
          firstBtn.focus();
        }
      } else if (ev.key === 'Escape') {
        if (openPopover !== null) {
          ev.preventDefault();
          ev.stopPropagation();
          setOpenPopover(null);
          surf.focus({ preventScroll: true });
        } else if (selection.kind === 'range' && dismissedKey !== selectionKey) {
          ev.preventDefault();
          ev.stopPropagation();
          setDismissedKey(selectionKey);
          surf.focus({ preventScroll: true });
        }
      }
    };

    doc.addEventListener('pointerdown', onPointerDown, true);
    doc.addEventListener('pointerup', onPointerUp, true);
    surf.addEventListener('focusin', onFocusIn);
    surf.addEventListener('focusout', onFocusOut);
    doc.addEventListener('keydown', onKeyDown, true);
    return () => {
      doc.removeEventListener('pointerdown', onPointerDown, true);
      doc.removeEventListener('pointerup', onPointerUp, true);
      surf.removeEventListener('focusin', onFocusIn);
      surf.removeEventListener('focusout', onFocusOut);
      doc.removeEventListener('keydown', onKeyDown, true);
    };
  }, [enabled, geometry, openPopover, selection.kind, dismissedKey, selectionKey]);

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
    if (first.bottom < 0 || first.top > vh) return null;
    return first;
  }, [geometry, selection]);

  if (!shouldOpen) return null;

  const m = themeCtx.messages;
  const blockOptions = buildBlockTypeOptions(schemaFeatures, capabilities, m, (bt, propsObj) => {
    onChangeBlockType(bt, propsObj);
    setOpenPopover(null);
  });
  const activeBlockOpt = blockOptions.find((o) => o.active) ?? blockOptions[0];

  const markButtons: ReadonlyArray<{
    readonly id: 'bold' | 'italic' | 'underline' | 'strikethrough' | 'code';
    readonly icon: 'bold' | 'italic' | 'underline' | 'strikethrough' | 'code';
    readonly label: string;
  }> = [
    { id: 'bold', icon: 'bold', label: m['toolbar.bold'] },
    { id: 'italic', icon: 'italic', label: m['toolbar.italic'] },
    { id: 'underline', icon: 'underline', label: m['toolbar.underline'] },
    { id: 'strikethrough', icon: 'strikethrough', label: m['toolbar.strikethrough'] },
    { id: 'code', icon: 'code', label: m['toolbar.code'] },
  ];

  const applyInlineColor = (kind: 'text' | 'bg', colorId: string): void => {
    if (kind === 'text') setLastTextColor(colorId);
    else setLastBgColor(colorId);
    if (colorId === 'default') {
      dispatch(commands.removeMark(kind === 'text' ? 'textColor' : 'highlight'));
    } else {
      dispatch(kind === 'text' ? commands.applyTextColor(colorId) : commands.applyHighlight(colorId));
    }
  };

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
        role: 'toolbar',
        'aria-label': m['toolbar.selectionLabel'],
        className: classNames?.['selection-toolbar'],
        'data-ravz-part': 'selection-toolbar',
        onMouseDown: (ev: { preventDefault(): void }) => ev.preventDefault(),
      },
      // Block-type switcher button
      createElement(
        'div',
        { 'data-ravz-sel-group': 'true' },
        createElement(
          'button',
          {
            type: 'button',
            'data-ravz-sel-btn': 'block-type',
            'data-active': openPopover === 'block' ? 'true' : undefined,
            'aria-expanded': openPopover === 'block' ? 'true' : 'false',
            'aria-haspopup': 'menu',
            onClick: () => setOpenPopover((p) => (p === 'block' ? null : 'block')),
          },
          activeBlockOpt?.label ?? m['block.paragraph'],
          createElement(KitIcon, { name: 'chevron-down', size: 13 }),
        ),
        openPopover === 'block'
          ? createElement(
              'div',
              { role: 'menu', 'data-ravz-part': 'selection-dropdown' },
              ...blockOptions.map((opt) =>
                createElement(
                  'button',
                  {
                    key: opt.id,
                    type: 'button',
                    role: 'menuitem',
                    disabled: opt.disabled,
                    'data-ravz-part': 'menu-item',
                    'data-active': opt.active ? 'true' : undefined,
                    onClick: opt.onSelect,
                  },
                  createElement(
                    'span',
                    { 'data-ravz-menu-row': 'true' },
                    createElement(
                      'span',
                      { 'data-ravz-menu-label': 'true' },
                      opt.icon ? createElement(KitIcon, { name: opt.icon, size: 15 }) : null,
                      opt.label,
                    ),
                    opt.active ? createElement(KitIcon, { name: 'check', size: 14 }) : null,
                  ),
                ),
              ),
            )
          : null,
      ),
      createElement('span', { 'data-ravz-sel-sep': 'true', 'aria-hidden': 'true' }),
      // Inline mark toggles
      ...markButtons.map((mb) => {
        const cov = capabilities.activeMarks.includes(mb.id)
          ? 'full'
          : capabilities.partialMarks.includes(mb.id)
            ? 'partial'
            : 'none';
        return createElement(
          'button',
          {
            key: mb.id,
            type: 'button',
            'aria-label': mb.label,
            'aria-pressed': cov === 'full' ? 'true' : cov === 'partial' ? 'mixed' : 'false',
            'data-ravz-sel-btn': mb.id,
            'data-active': cov === 'full' ? 'true' : undefined,
            'data-mixed': cov === 'partial' ? 'true' : undefined,
            title: mb.label,
            onClick: () => onBuiltInAction(mb.id),
          },
          createElement(KitIcon, { name: mb.icon, size: 15 }),
        );
      }),
      createElement('span', { 'data-ravz-sel-sep': 'true', 'aria-hidden': 'true' }),
      // Link toggle
      createElement(
        'button',
        {
          type: 'button',
          'aria-label': m['toolbar.link'],
          'aria-pressed': capabilities.activeLink ? 'true' : 'false',
          'data-ravz-sel-btn': 'link',
          'data-active': capabilities.activeLink ? 'true' : undefined,
          title: m['toolbar.link'],
          onClick: () => {
            setOpenPopover(null);
            onBuiltInAction('link');
          },
        },
        createElement(KitIcon, { name: 'link', size: 15 }),
      ),
      // Text & Highlight Color Swatch Picker
      createElement(
        'div',
        { 'data-ravz-sel-group': 'true' },
        createElement(
          'button',
          {
            type: 'button',
            'aria-label': 'Text and highlight color',
            'aria-expanded': openPopover === 'color' ? 'true' : 'false',
            'aria-haspopup': 'dialog',
            'data-ravz-sel-btn': 'color',
            'data-active': openPopover === 'color' ? 'true' : undefined,
            title: 'Text and highlight color',
            onClick: () => setOpenPopover((p) => (p === 'color' ? null : 'color')),
          },
          createElement('span', { 'data-ravz-sel-color-a': 'true' }, 'A'),
          createElement(KitIcon, { name: 'chevron-down', size: 12 }),
        ),
        openPopover === 'color'
          ? createElement(
              'div',
              { 'data-ravz-popover-anchor': 'true' },
              createElement(ColorPickerPanel, {
                activeTextColor: lastTextColor,
                activeBgColor: lastBgColor,
                onSelectTextColor: (id: string) => applyInlineColor('text', id),
                onSelectBgColor: (id: string) => applyInlineColor('bg', id),
              }),
            )
          : null,
      ),
    ),
  );
}
KitSelectionToolbar.displayName = 'KitSelectionToolbar';
