"use client";

/**
 * Single-Instance Block Handle & Block Actions Menu (`@ravz/react-kit/src/surfaces/block-handle.ts`, §10.9, ADR-K07).
 *
 * - Mounted ONCE per editor regardless of block count (`O(1)` at 10,000+ blocks).
 * - Tracks hovered block (pointer) or focused block (caret) via `useSurfaceGeometry()` in `rAF`.
 * - Delegates drag-to-reorder to `@ravz/web` via `RAVZ_BLOCK_DRAG_MIME`.
 * - Full keyboard path: `Alt+Shift+B` opens `BlockMenu` for the active block; Turn into, Duplicate,
 *   Move Up, Move Down, Delete, and extension `block_menu` items all execute real engine commands.
 */

import {
  createElement,
  useCallback,
  useEffect,
  useRef,
  useState,
  type DragEvent,
  type ReactElement,
} from 'react';
import {
  commands,
  Menu,
  MenuContent,
  MenuItem,
  MenuSeparator,
  MenuTrigger,
  RAVZ_BLOCK_DRAG_MIME,
  useCapabilityDetails,
  useCommands,
  useDocumentStats,
  useSchemaFeatures,
  useSurfaceGeometry,
  useUiItems,
} from '@ravz/react';
import { ExtensionIcon, KitIcon } from '../icons/icons';
import type { PartClassNames } from '../styles/parts';
import { useKitTheme } from '../theme/theme';
import { buildBlockTypeOptions } from '../toolbar/toolbar-ui';

/** @public */
export interface BlockMenuProps {
  readonly blockId: string;
  readonly open: boolean;
  readonly onOpenChange: (open: boolean) => void;
  readonly trigger: ReactElement;
  readonly classNames?: PartClassNames | undefined;
  readonly portalContainer?: Element | DocumentFragment | null | undefined;
}

/** @public */
export function BlockMenu(props: BlockMenuProps): ReactElement {
  const { blockId, open, onOpenChange, trigger, classNames, portalContainer } = props;
  const themeCtx = useKitTheme();
  const capabilities = useCapabilityDetails();
  const schema = useSchemaFeatures();
  const stats = useDocumentStats();
  const { dispatch, executeExtensionCommand } = useCommands();
  const extItems = useUiItems('block_menu');
  const m = themeCtx.messages;
  const [filter, setFilter] = useState('');

  useEffect(() => {
    if (!open) setFilter('');
  }, [open]);

  const q = filter.trim().toLowerCase();

  const turnIntoOpts = buildBlockTypeOptions(schema, capabilities, m, (blockType, propsObj) => {
    dispatch(commands.changeBlockType(blockId, blockType, propsObj));
  }).filter((opt) => !q || opt.label.toLowerCase().includes(q) || 'turn into'.includes(q));

  const coreActions = [
    {
      id: 'duplicate',
      label: m['blockMenu.duplicate'],
      icon: 'duplicate' as const,
      shortcut: 'Ctrl+D',
      danger: false,
      onSelect: () => dispatch(commands.duplicateBlocks([blockId])),
    },
    {
      id: 'move-up',
      label: m['blockMenu.moveUp'],
      icon: 'move-up' as const,
      shortcut: 'Alt+↑',
      danger: false,
      onSelect: () => dispatch(commands.moveBlockUp(blockId)),
    },
    {
      id: 'move-down',
      label: m['blockMenu.moveDown'],
      icon: 'move-down' as const,
      shortcut: 'Alt+↓',
      danger: false,
      onSelect: () => dispatch(commands.moveBlockDown(blockId)),
    },
    {
      id: 'delete',
      label: m['blockMenu.delete'],
      icon: 'trash' as const,
      shortcut: 'Del',
      danger: true,
      onSelect: () => dispatch(commands.deleteBlocks([blockId])),
    },
  ].filter((a) => !q || a.label.toLowerCase().includes(q));

  return createElement(
    Menu,
    { open, onOpenChange },
    createElement(MenuTrigger, { asChild: true }, trigger),
    createElement(
      MenuContent,
      {
        portalContainer: portalContainer ?? themeCtx.portalContainer,
        className: classNames?.['block-menu'],
        'aria-label': m['blockMenu.label'],
        'data-ravz-part': 'block-menu',
      },
      createElement(
        'div',
        { 'data-ravz-menu-search': 'true' },
        createElement('input', {
          type: 'search',
          value: filter,
          placeholder: 'Search actions...',
          'aria-label': 'Search block actions',
          onChange: (ev: { target: { value: string } }) => setFilter(ev.target.value),
          onKeyDown: (ev: { key: string; stopPropagation(): void }) => {
            if (ev.key !== 'Escape') ev.stopPropagation();
          },
        }),
      ),
      ...coreActions.map((act) =>
        createElement(
          MenuItem,
          {
            key: act.id,
            'data-ravz-part': 'menu-item',
            'data-variant': act.danger ? 'danger' : undefined,
            onSelect: act.onSelect,
          },
          createElement(
            'span',
            { 'data-ravz-menu-row': 'true' },
            createElement(
              'span',
              { 'data-ravz-menu-label': 'true' },
              createElement(KitIcon, { name: act.icon, size: 15 }),
              act.label,
            ),
            createElement('kbd', { 'data-ravz-menu-hint': 'true' }, act.shortcut),
          ),
        ),
      ),
      turnIntoOpts.length > 0 ? createElement(MenuSeparator, null) : null,
      turnIntoOpts.length > 0
        ? createElement('div', { 'data-ravz-menu-section': 'true' }, m['blockMenu.turnInto'])
        : null,
      ...turnIntoOpts.map((opt) =>
        createElement(
          MenuItem,
          {
            key: `turn-${opt.id}`,
            disabled: opt.disabled,
            'data-ravz-part': 'menu-item',
            'data-active': opt.active ? 'true' : undefined,
            onSelect: opt.onSelect,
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
      extItems.length > 0 ? createElement(MenuSeparator, null) : null,
      ...extItems.map((ext) =>
        createElement(
          MenuItem,
          {
            key: ext.id,
            disabled: !ext.enabled,
            'data-ravz-part': 'menu-item',
            onSelect: () => {
              if (ext.commandId) executeExtensionCommand(ext.commandId);
            },
          },
          createElement(
            'span',
            { 'data-ravz-menu-label': 'true' },
            createElement(ExtensionIcon, { iconData: ext.icon, size: 15 }),
            ext.label || ext.accessibleName,
          ),
        ),
      ),
      createElement(
        'div',
        { 'data-ravz-menu-footer': 'true' },
        `${stats.words} words, ${stats.characters} characters`,
      ),
    ),
  );
}
BlockMenu.displayName = 'BlockMenu';

/** @public */
export interface BlockHandleProps {
  readonly enabled?: boolean | undefined;
  readonly containerRef: { readonly current: HTMLElement | null };
  readonly classNames?: PartClassNames | undefined;
  readonly portalContainer?: Element | DocumentFragment | null | undefined;
}

/**
 * Single-instance gutter block handle (`§10.9`). Never mounted per block.
 * @public
 */
export function BlockHandle(props: BlockHandleProps): ReactElement | null {
  const { enabled = true, containerRef, classNames, portalContainer } = props;
  const themeCtx = useKitTheme();
  const capabilities = useCapabilityDetails();
  const geometry = useSurfaceGeometry();
  const { dispatch } = useCommands();

  const [hoveredBlockId, setHoveredBlockId] = useState<string | null>(null);
  const [topPx, setTopPx] = useState<number>(0);
  const [leftPx, setLeftPx] = useState<number>(4);
  const [menuOpen, setMenuOpen] = useState(false);
  const rafRef = useRef<number>(0);

  const targetBlockId = hoveredBlockId ?? capabilities.activeBlockId;

  const updateHandlePosition = useCallback(
    (blockId: string | null) => {
      if (!blockId) return;
      const container = containerRef.current;
      const rect = geometry.getBlockRect(blockId);
      if (!container || !rect) return;
      const cRect = container.getBoundingClientRect();
      setTopPx(Math.max(0, Math.round(rect.top - cRect.top + container.scrollTop)));
      setLeftPx(Math.max(4, Math.round(rect.left - cRect.left - 58)));
    },
    [containerRef, geometry],
  );

  // Highlight the target block softly while BlockMenu is open
  useEffect(() => {
    const surf = geometry.getSurfaceElement();
    if (!surf || !targetBlockId || !menuOpen) return;
    const blockEl = surf.querySelector(`[data-ravz-block-id="${targetBlockId}"]`);
    if (!blockEl) return;
    blockEl.setAttribute('data-ravz-menu-target', 'true');
    return () => {
      blockEl.removeAttribute('data-ravz-menu-target');
    };
  }, [geometry, menuOpen, targetBlockId]);

  // Close BlockMenu automatically when SlashMenu opens so menus never overlap
  useEffect(() => {
    const surf = geometry.getSurfaceElement();
    if (!surf) return;
    const onSlashOpen = (): void => setMenuOpen(false);
    surf.addEventListener('ravz:slash-open', onSlashOpen);
    return () => surf.removeEventListener('ravz:slash-open', onSlashOpen);
  }, [geometry]);

  // Follow pointer hover over the content container in a single rAF-throttled listener (O(1) listeners!)
  useEffect(() => {
    if (!enabled || capabilities.readOnly) return;
    const container = containerRef.current;
    if (!container) return;

    const onPointerMove = (ev: PointerEvent): void => {
      if (ev.pointerType === 'touch') return; // Touch prefers caret-focused block (§10.9)
      if (rafRef.current) cancelAnimationFrame(rafRef.current);
      const x = ev.clientX;
      const y = ev.clientY;
      rafRef.current = requestAnimationFrame(() => {
        const bid = geometry.getBlockIdAtPoint(x, y);
        if (bid) {
          setHoveredBlockId(bid);
          updateHandlePosition(bid);
        }
      });
    };

    const onKeyDown = (ev: KeyboardEvent): void => {
      // Alt+Shift+B opens the block menu for the active block (§10.9)
      if (ev.altKey && ev.shiftKey && !ev.ctrlKey && !ev.metaKey && ev.key.toLowerCase() === 'b') {
        if (capabilities.activeBlockId) {
          ev.preventDefault();
          updateHandlePosition(capabilities.activeBlockId);
          setMenuOpen(true);
        }
      }
    };

    container.addEventListener('pointermove', onPointerMove);
    container.ownerDocument.addEventListener('keydown', onKeyDown, true);
    return () => {
      if (rafRef.current) cancelAnimationFrame(rafRef.current);
      container.removeEventListener('pointermove', onPointerMove);
      container.ownerDocument.removeEventListener('keydown', onKeyDown, true);
    };
  }, [enabled, capabilities.readOnly, capabilities.activeBlockId, containerRef, geometry, updateHandlePosition]);

  useEffect(() => {
    if (targetBlockId) {
      updateHandlePosition(targetBlockId);
    }
  }, [targetBlockId, updateHandlePosition]);

  if (!enabled || capabilities.readOnly || !targetBlockId) return null;

  const handleInsertBelow = (): void => {
    setMenuOpen(false);
    dispatch(commands.insertBlockAfterTarget(targetBlockId, 'core.paragraph'));
    geometry.getSurfaceElement()?.focus({ preventScroll: true });
    queueMicrotask(() => {
      dispatch(commands.insertText('/'));
    });
  };

  const handleDragStart = (ev: DragEvent<HTMLButtonElement>): void => {
    ev.dataTransfer.setData(RAVZ_BLOCK_DRAG_MIME, targetBlockId);
    ev.dataTransfer.effectAllowed = 'move';
  };

  const gripButton = createElement(
    'button',
    {
      type: 'button',
      draggable: true,
      tabIndex: -1,
      'aria-label': themeCtx.messages['blockHandle.actions'],
      onMouseDown: (ev: { preventDefault(): void }) => ev.preventDefault(),
      onDragStart: handleDragStart,
    },
    createElement(KitIcon, { name: 'grip-vertical', size: 18 }),
  );

  return createElement(
    'div',
    {
      className: classNames?.['block-handle'],
      'data-ravz-part': 'block-handle',
      'data-ravz-target-block': targetBlockId,
      style: { top: `${topPx}px`, insetInlineStart: `${leftPx}px` },
    },
    createElement(
      'button',
      {
        type: 'button',
        tabIndex: -1,
        'aria-label': themeCtx.messages['blockHandle.insertBelow'],
        onMouseDown: (ev: { preventDefault(): void }) => ev.preventDefault(),
        onClick: handleInsertBelow,
      },
      createElement(KitIcon, { name: 'plus', size: 18 }),
    ),
    createElement(BlockMenu, {
      blockId: targetBlockId,
      open: menuOpen,
      onOpenChange: setMenuOpen,
      trigger: gripButton,
      classNames,
      portalContainer,
    }),
  );
}
BlockHandle.displayName = 'BlockHandle';
