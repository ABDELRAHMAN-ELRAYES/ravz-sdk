"use client";

/**
 * Single-Instance Smooth Block Handle, Pointer Drag-and-Drop Reorder, Marquee Multi-Select,
 * and Redesigned Cascading Block Context Menu (`@ravz/react-kit/src/surfaces/block-handle.ts`).
 *
 * - Smooth GPU `translate3d` vertical glide with zero-flash Y-band gutter resolution.
 * - Clicking `+` inserts an empty paragraph below, focuses it, and opens the block-type picker
 *   directly (without inserting a literal `'/'` character).
 * - Clicking `⋮⋮` selects the block (supports `Shift+Click` range & `Ctrl/Cmd+Click` toggle)
 *   and opens the redesigned cascading `BlockMenu` (`Color >`, `Turn into >`, `Duplicate`,
 *   `Copy to clipboard`, `Delete` — zero AI controls).
 * - Dragging `⋮⋮` (>= 5px threshold) reorders single or multi-selected blocks with a crisp
 *   horizontal drop-target indicator line and atomic `MoveBlock` / `MoveBlocks` commit.
 */

import {
  createElement,
  useCallback,
  useEffect,
  useRef,
  useState,
  type PointerEvent as ReactPointerEvent,
  type ReactElement,
} from 'react';
import { createPortal } from 'react-dom';
import {
  commands,
  useCapabilityDetails,
  useCommands,
  useOptionalEditor,
  useSchemaFeatures,
  useSelection,
  useSurfaceGeometry,
  useUiItems,
} from '@ravz/react';
import { ExtensionIcon, KitIcon } from '../icons/icons';
import type { PartClassNames } from '../styles/parts';
import { useKitTheme } from '../theme/theme';
import { buildBlockTypeOptions } from '../toolbar/toolbar-ui';
import { ColorPickerPanel } from './color-picker';

const BLOCK_TYPE_LABELS: Readonly<Record<string, string>> = {
  'core.paragraph': 'Text',
  'core.heading': 'Heading',
  'core.bullet_list_item': 'Bulleted list',
  'core.numbered_list_item': 'Numbered list',
  'core.todo_item': 'To-do list',
  'core.toggle': 'Toggle',
  'core.quote': 'Quote',
  'core.callout': 'Callout',
  'core.code': 'Code block',
  'core.divider': 'Divider',
  'core.table': 'Table',
  'core.image': 'Image',
};

/** @public */
export interface BlockMenuProps {
  readonly blockId: string;
  readonly selectedBlockIds?: readonly string[] | undefined;
  readonly open: boolean;
  readonly anchorRect?: DOMRect | null | undefined;
  readonly onOpenChange: (open: boolean) => void;
  readonly trigger?: ReactElement | undefined;
  readonly classNames?: PartClassNames | undefined;
  readonly portalContainer?: Element | DocumentFragment | null | undefined;
}

/** @public */
export function BlockMenu(props: BlockMenuProps): ReactElement | null {
  const { blockId, selectedBlockIds, open, anchorRect, onOpenChange, classNames, portalContainer } = props;
  const themeCtx = useKitTheme();
  const capabilities = useCapabilityDetails();
  const schema = useSchemaFeatures();
  const geometry = useSurfaceGeometry();
  const editor = useOptionalEditor();
  const { dispatch, executeExtensionCommand } = useCommands();
  const extItems = useUiItems('block_menu');
  const m = themeCtx.messages;

  const [openSub, setOpenSub] = useState<'color' | 'turnInto' | null>(null);
  const menuRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!open) setOpenSub(null);
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const surf = geometry.getSurfaceElement();
    const doc = surf?.ownerDocument;
    if (!doc) return;

    const onKeyDown = (ev: KeyboardEvent): void => {
      if (ev.key === 'Escape') {
        ev.preventDefault();
        ev.stopPropagation();
        if (openSub !== null) {
          setOpenSub(null);
        } else {
          onOpenChange(false);
          surf?.focus({ preventScroll: true });
        }
      }
    };
    const onPointerDown = (ev: Event): void => {
      const t = ev.target as Node | null;
      if (t && menuRef.current?.contains(t)) return;
      onOpenChange(false);
    };

    doc.addEventListener('keydown', onKeyDown, true);
    doc.addEventListener('pointerdown', onPointerDown, true);
    return () => {
      doc.removeEventListener('keydown', onKeyDown, true);
      doc.removeEventListener('pointerdown', onPointerDown, true);
    };
  }, [open, openSub, onOpenChange, geometry]);

  if (!open) return null;

  const activeIds =
    selectedBlockIds && selectedBlockIds.length > 0 && selectedBlockIds.includes(blockId)
      ? selectedBlockIds
      : [blockId];
  const isMulti = activeIds.length > 1;

  const surf = geometry.getSurfaceElement();
  const blockEl = surf?.querySelector(`[data-ravz-block-id="${blockId}"]`);
  const blockKind = blockEl?.getAttribute('data-ravz-block-kind') ?? 'core.paragraph';
  const headerLabel = isMulti
    ? `${activeIds.length} blocks`
    : BLOCK_TYPE_LABELS[blockKind] ?? 'Block';

  const closeMenu = (): void => {
    onOpenChange(false);
    surf?.focus({ preventScroll: true });
  };

  const turnIntoOpts = buildBlockTypeOptions(schema, capabilities, m, (blockType, propsObj) => {
    if (isMulti) {
      dispatch(commands.transformBlocks(activeIds, blockType, propsObj));
    } else {
      dispatch(commands.changeBlockType(blockId, blockType, propsObj));
    }
    closeMenu();
  });

  const applyBlockColor = (kind: 'text' | 'bg', colorId: string): void => {
    const patch =
      kind === 'text'
        ? { text_color: colorId === 'default' ? '' : colorId }
        : { background_color: colorId === 'default' ? '' : colorId };
    for (const id of activeIds) {
      dispatch(commands.updateBlockProperties(id, patch));
    }
  };

  const handleCopyToClipboard = (): void => {
    if (editor && !editor.isDisposed) {
      const exported = editor.exportSelection();
      const nav = surf?.ownerDocument.defaultView?.navigator;
      if (!exported.isEmpty && nav?.clipboard) {
        void nav.clipboard.writeText(exported.plainText);
      }
    }
    closeMenu();
  };

  const activeBlockTextColor = blockEl?.getAttribute('data-ravz-block-color') ?? 'default';
  const activeBlockBgColor = blockEl?.getAttribute('data-ravz-block-bg') ?? 'default';
  const view = surf?.ownerDocument.defaultView;
  const vw = view?.innerWidth ?? 1280;
  const vh = view?.innerHeight ?? 800;
  const rect = anchorRect ?? geometry.getBlockRect(blockId);
  const left = Math.max(8, Math.min(vw - 248, Math.round((rect?.left ?? 40) - 8)));
  const top = Math.max(8, Math.min(vh - 300, Math.round((rect?.bottom ?? 120) + 6)));

  const colorSubmenu =
    openSub === 'color'
      ? createElement(
          'div',
          { 'data-ravz-submenu': 'true', 'data-ravz-submenu-color': 'true' },
          createElement(ColorPickerPanel, {
            activeTextColor: activeBlockTextColor,
            activeBgColor: activeBlockBgColor,
            onSelectTextColor: (id: string) => applyBlockColor('text', id),
            onSelectBgColor: (id: string) => applyBlockColor('bg', id),
          }),
        )
      : null;

  const turnIntoSubmenu =
    openSub === 'turnInto'
      ? createElement(
          'div',
          { 'data-ravz-submenu': 'true', 'data-ravz-part': 'block-submenu' },
          createElement('div', { 'data-ravz-menu-section': 'true' }, m['blockMenu.turnInto']),
          ...turnIntoOpts.map((opt) =>
            createElement(
              'button',
              {
                key: `turn-${opt.id}`,
                type: 'button',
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
      : null;

  const node = createElement(
    'div',
    {
      ref: menuRef,
      role: 'menu',
      'aria-label': m['blockMenu.label'],
      className: classNames?.['block-menu'],
      'data-ravz-part': 'block-menu',
      style: { position: 'fixed', left: `${left}px`, top: `${top}px` },
      onMouseDown: (ev: { preventDefault(): void }) => ev.preventDefault(),
    },
    createElement('div', { 'data-ravz-menu-header': 'true' }, headerLabel),
    createElement(
      'button',
      {
        type: 'button',
        'data-ravz-part': 'menu-item',
        'data-active': openSub === 'color' ? 'true' : undefined,
        onMouseEnter: () => setOpenSub('color'),
        onClick: () => setOpenSub('color'),
      },
      createElement(
        'span',
        { 'data-ravz-menu-row': 'true' },
        createElement(
          'span',
          { 'data-ravz-menu-label': 'true' },
          createElement('span', { 'data-ravz-menu-glyph': 'true' }, '◐'),
          'Color',
        ),
        createElement(KitIcon, { name: 'chevron-right', size: 14 }),
      ),
    ),
    createElement(
      'button',
      {
        type: 'button',
        'data-ravz-part': 'menu-item',
        'data-active': openSub === 'turnInto' ? 'true' : undefined,
        onMouseEnter: () => setOpenSub('turnInto'),
        onClick: () => setOpenSub('turnInto'),
      },
      createElement(
        'span',
        { 'data-ravz-menu-row': 'true' },
        createElement(
          'span',
          { 'data-ravz-menu-label': 'true' },
          createElement('span', { 'data-ravz-menu-glyph': 'true' }, '⇄'),
          m['blockMenu.turnInto'],
        ),
        createElement(KitIcon, { name: 'chevron-right', size: 14 }),
      ),
    ),
    createElement('div', { role: 'separator' }),
    createElement(
      'button',
      {
        type: 'button',
        'data-ravz-part': 'menu-item',
        onMouseEnter: () => setOpenSub(null),
        onClick: () => {
          dispatch(commands.duplicateBlocks(activeIds));
          closeMenu();
        },
      },
      createElement(
        'span',
        { 'data-ravz-menu-row': 'true' },
        createElement(
          'span',
          { 'data-ravz-menu-label': 'true' },
          createElement(KitIcon, { name: 'duplicate', size: 15 }),
          m['blockMenu.duplicate'],
        ),
        createElement('kbd', { 'data-ravz-menu-hint': 'true' }, 'Ctrl+D'),
      ),
    ),
    createElement(
      'button',
      {
        type: 'button',
        'data-ravz-part': 'menu-item',
        onMouseEnter: () => setOpenSub(null),
        onClick: handleCopyToClipboard,
      },
      createElement(
        'span',
        { 'data-ravz-menu-row': 'true' },
        createElement(
          'span',
          { 'data-ravz-menu-label': 'true' },
          createElement('span', { 'data-ravz-menu-glyph': 'true' }, '❐'),
          'Copy to clipboard',
        ),
        createElement('kbd', { 'data-ravz-menu-hint': 'true' }, 'Ctrl+C'),
      ),
    ),
    extItems.length > 0 ? createElement('div', { role: 'separator' }) : null,
    ...extItems.map((ext) =>
      createElement(
        'button',
        {
          key: ext.id,
          type: 'button',
          disabled: !ext.enabled,
          'data-ravz-part': 'menu-item',
          onMouseEnter: () => setOpenSub(null),
          onClick: () => {
            if (ext.commandId) executeExtensionCommand(ext.commandId);
            closeMenu();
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
    createElement('div', { role: 'separator' }),
    createElement(
      'button',
      {
        type: 'button',
        'data-ravz-part': 'menu-item',
        'data-variant': 'danger',
        onMouseEnter: () => setOpenSub(null),
        onClick: () => {
          dispatch(commands.deleteBlocks(activeIds));
          closeMenu();
        },
      },
      createElement(
        'span',
        { 'data-ravz-menu-row': 'true' },
        createElement(
          'span',
          { 'data-ravz-menu-label': 'true' },
          createElement(KitIcon, { name: 'trash', size: 15 }),
          m['blockMenu.delete'],
        ),
        createElement('kbd', { 'data-ravz-menu-hint': 'true' }, 'Backspace'),
      ),
    ),
    colorSubmenu,
    turnIntoSubmenu,
  );

  const target = portalContainer ?? themeCtx.portalContainer ?? surf?.ownerDocument.body;
  return target ? createPortal(node, target) : node;
}
BlockMenu.displayName = 'BlockMenu';

/** @public */
export interface BlockHandleProps {
  readonly enabled?: boolean | undefined;
  readonly containerRef: { readonly current: HTMLElement | null };
  readonly classNames?: PartClassNames | undefined;
  readonly portalContainer?: Element | DocumentFragment | null | undefined;
}

interface DropTargetPreview {
  readonly targetBlockId: string;
  readonly position: 'before' | 'after';
  readonly lineTopPx: number;
  readonly lineLeftPx: number;
  readonly lineWidthPx: number;
}

interface MarqueeBox {
  readonly left: number;
  readonly top: number;
  readonly width: number;
  readonly height: number;
}

/**
 * Single-instance smooth gutter block handle with pointer drag-reorder & marquee multi-select.
 * @public
 */
export function BlockHandle(props: BlockHandleProps): ReactElement | null {
  const { enabled = true, containerRef, classNames, portalContainer } = props;
  const themeCtx = useKitTheme();
  const capabilities = useCapabilityDetails();
  const selection = useSelection();
  const geometry = useSurfaceGeometry();
  const editor = useOptionalEditor();
  const { dispatch } = useCommands();

  const [hoveredBlockId, setHoveredBlockId] = useState<string | null>(null);
  const [topPx, setTopPx] = useState<number>(0);
  const [leftPx, setLeftPx] = useState<number>(4);
  const [visible, setVisible] = useState(false);
  const [menuOpen, setMenuOpen] = useState(false);
  const [menuAnchorRect, setMenuAnchorRect] = useState<DOMRect | null>(null);
  const [dropPreview, setDropPreview] = useState<DropTargetPreview | null>(null);
  const [dragBadge, setDragBadge] = useState<{ x: number; y: number; count: number } | null>(null);
  const [marquee, setMarquee] = useState<MarqueeBox | null>(null);

  const rafRef = useRef<number>(0);
  const gripRef = useRef<HTMLButtonElement | null>(null);
  const isDraggingRef = useRef(false);
  const lastHoveredRef = useRef<string | null>(null);

  const targetBlockId = hoveredBlockId ?? capabilities.activeBlockId;
  const selectedBlockIds = selection.kind === 'blocks' ? selection.blockIds : [];

  const getOrderedBlockElements = useCallback((): HTMLElement[] => {
    const surf = geometry.getSurfaceElement();
    if (!surf) return [];
    return Array.from(surf.querySelectorAll<HTMLElement>('[data-ravz-block-id]')).filter(
      (el) => el.parentElement === surf,
    );
  }, [geometry]);

  const updateHandlePosition = useCallback(
    (blockId: string | null) => {
      if (!blockId) return;
      const container = containerRef.current;
      const rect = geometry.getBlockRect(blockId);
      if (!container || !rect || rect.height <= 0) return;
      const cRect = container.getBoundingClientRect();
      const surf = geometry.getSurfaceElement();
      const blockEl = surf?.querySelector(`[data-ravz-block-id="${blockId}"]`);
      const isDivider = blockEl?.getAttribute('data-ravz-block-kind') === 'core.divider';
      const rawTop = isDivider
        ? rect.top + rect.height / 2 - 14 - cRect.top + container.scrollTop
        : rect.top - cRect.top + container.scrollTop;
      setTopPx(Math.max(0, Math.round(rawTop)));
      setLeftPx(Math.max(4, Math.round(rect.left - cRect.left - 56)));
      setVisible(true);
    },
    [containerRef, geometry],
  );

  // Close BlockMenu automatically when SlashMenu opens
  useEffect(() => {
    const surf = geometry.getSurfaceElement();
    if (!surf) return;
    const onSlashOpen = (): void => setMenuOpen(false);
    surf.addEventListener('ravz:slash-open', onSlashOpen);
    return () => surf.removeEventListener('ravz:slash-open', onSlashOpen);
  }, [geometry]);

  // Smooth rAF-throttled gutter hover tracking (zero-flash across gaps & gutter)
  useEffect(() => {
    if (!enabled || capabilities.readOnly) return;
    const container = containerRef.current;
    if (!container) return;

    const onPointerMove = (ev: PointerEvent): void => {
      if (ev.pointerType === 'touch' || isDraggingRef.current) return;
      if (rafRef.current) cancelAnimationFrame(rafRef.current);
      const x = ev.clientX;
      const y = ev.clientY;
      rafRef.current = requestAnimationFrame(() => {
        const bid = geometry.getBlockIdAtPoint(x, y);
        if (bid) {
          lastHoveredRef.current = bid;
          setHoveredBlockId((prev) => (prev === bid ? prev : bid));
          updateHandlePosition(bid);
        }
      });
    };

    const onKeyDown = (ev: KeyboardEvent): void => {
      if (ev.altKey && ev.shiftKey && !ev.ctrlKey && !ev.metaKey && ev.key.toLowerCase() === 'b') {
        if (capabilities.activeBlockId) {
          ev.preventDefault();
          updateHandlePosition(capabilities.activeBlockId);
          setMenuAnchorRect(gripRef.current?.getBoundingClientRect() ?? null);
          setMenuOpen(true);
        }
      }
    };

    // Canvas margin marquee multi-block selection
    const onContainerPointerDown = (ev: PointerEvent): void => {
      if (ev.button !== 0 || ev.pointerType === 'touch' || !editor) return;
      const t = ev.target as HTMLElement | null;
      if (!t || t !== container) return;
      const startX = ev.clientX;
      const startY = ev.clientY;
      const doc = container.ownerDocument;
      let active = false;

      const onMove = (mev: PointerEvent): void => {
        const dx = mev.clientX - startX;
        const dy = mev.clientY - startY;
        if (!active && Math.hypot(dx, dy) < 8) return;
        active = true;
        const left = Math.min(startX, mev.clientX);
        const top = Math.min(startY, mev.clientY);
        const width = Math.abs(dx);
        const height = Math.abs(dy);
        setMarquee({ left, top, width, height });

        const hits: string[] = [];
        for (const el of getOrderedBlockElements()) {
          const r = el.getBoundingClientRect();
          if (r.bottom >= top && r.top <= top + height && r.right >= left && r.left <= left + width) {
            const bid = el.getAttribute('data-ravz-block-id');
            if (bid) hits.push(bid);
          }
        }
        if (hits.length > 0) {
          editor.callBatch([
            { kind: 'set_selection', payload: { selection: { kind: 'blocks', blockIds: hits }, normalizeGrapheme: true } },
          ]);
        }
      };

      const onUp = (): void => {
        doc.removeEventListener('pointermove', onMove);
        doc.removeEventListener('pointerup', onUp);
        setMarquee(null);
        if (active) {
          geometry.getSurfaceElement()?.focus({ preventScroll: true });
        }
      };

      doc.addEventListener('pointermove', onMove);
      doc.addEventListener('pointerup', onUp);
    };

    container.addEventListener('pointermove', onPointerMove);
    container.addEventListener('pointerdown', onContainerPointerDown);
    container.ownerDocument.addEventListener('keydown', onKeyDown, true);
    return () => {
      if (rafRef.current) cancelAnimationFrame(rafRef.current);
      container.removeEventListener('pointermove', onPointerMove);
      container.removeEventListener('pointerdown', onContainerPointerDown);
      container.ownerDocument.removeEventListener('keydown', onKeyDown, true);
    };
  }, [enabled, capabilities.readOnly, capabilities.activeBlockId, containerRef, geometry, editor, updateHandlePosition, getOrderedBlockElements]);

  useEffect(() => {
    if (targetBlockId) {
      updateHandlePosition(targetBlockId);
    }
  }, [targetBlockId, updateHandlePosition]);

  if (!enabled || capabilities.readOnly || !targetBlockId) return null;

  // `+` inserts empty paragraph below, focuses it, and opens the block-type picker directly (NO literal `/`)
  const handleInsertBelow = (): void => {
    setMenuOpen(false);
    const beforeIds = new Set(getOrderedBlockElements().map((e) => e.getAttribute('data-ravz-block-id') ?? ''));
    dispatch(commands.insertBlockAfterTarget(targetBlockId, 'core.paragraph'));
    const surf = geometry.getSurfaceElement();
    surf?.focus({ preventScroll: true });
    requestAnimationFrame(() => {
      const afterEls = getOrderedBlockElements();
      const created = afterEls.find((e) => {
        const id = e.getAttribute('data-ravz-block-id');
        return id && !beforeIds.has(id);
      });
      const newBlockId = created?.getAttribute('data-ravz-block-id') ?? capabilities.activeBlockId;
      if (newBlockId && surf) {
        created?.scrollIntoView({ block: 'nearest' });
        surf.dispatchEvent(
          new CustomEvent('ravz:open-block-picker', { bubbles: true, detail: { blockId: newBlockId } }),
        );
      }
    });
  };

  // Unified pointer gesture on `⋮⋮`: click (<5px) selects block + opens BlockMenu; drag (>=5px) reorders block(s)
  const handleGripPointerDown = (ev: ReactPointerEvent<HTMLButtonElement>): void => {
    if (ev.button !== 0 || !editor) return;
    ev.preventDefault();
    ev.stopPropagation();

    const startX = ev.clientX;
    const startY = ev.clientY;
    const shiftKey = ev.shiftKey;
    const modKey = ev.metaKey || ev.ctrlKey;
    const container = containerRef.current;
    const doc = container?.ownerDocument;
    if (!container || !doc) return;

    const dragIds =
      selectedBlockIds.length > 0 && selectedBlockIds.includes(targetBlockId)
        ? [...selectedBlockIds]
        : [targetBlockId];

    let dragging = false;
    let latestDrop: DropTargetPreview | null = null;

    const onMove = (mev: PointerEvent): void => {
      if (!dragging && Math.hypot(mev.clientX - startX, mev.clientY - startY) < 5) return;
      if (!dragging) {
        dragging = true;
        isDraggingRef.current = true;
        setMenuOpen(false);
      }
      setDragBadge({ x: mev.clientX + 12, y: mev.clientY + 12, count: dragIds.length });

      const cRect = container.getBoundingClientRect();
      const blocks = getOrderedBlockElements();
      let best: DropTargetPreview | null = null;
      let bestDist = Infinity;

      for (const el of blocks) {
        const bid = el.getAttribute('data-ravz-block-id');
        if (!bid || dragIds.includes(bid)) continue;
        const r = el.getBoundingClientRect();
        const midY = r.top + r.height / 2;
        const pos: 'before' | 'after' = mev.clientY < midY ? 'before' : 'after';
        const edgeY = pos === 'before' ? r.top : r.bottom;
        const dist = Math.abs(mev.clientY - edgeY);
        if (dist < bestDist) {
          bestDist = dist;
          best = {
            targetBlockId: bid,
            position: pos,
            lineTopPx: Math.round(edgeY - cRect.top + container.scrollTop),
            lineLeftPx: Math.round(r.left - cRect.left),
            lineWidthPx: Math.round(r.width),
          };
        }
      }
      latestDrop = best;
      setDropPreview(best);
    };

    const onUp = (): void => {
      doc.removeEventListener('pointermove', onMove);
      doc.removeEventListener('pointerup', onUp);
      isDraggingRef.current = false;
      setDropPreview(null);
      setDragBadge(null);

      if (dragging) {
        if (latestDrop) {
          const orderedIds = getOrderedBlockElements()
            .map((e) => e.getAttribute('data-ravz-block-id') ?? '')
            .filter(Boolean);
          const targetIdx = orderedIds.indexOf(latestDrop.targetBlockId);
          let afterSibling: string | null = null;
          if (latestDrop.position === 'after') {
            afterSibling = latestDrop.targetBlockId;
          } else if (targetIdx > 0) {
            afterSibling = orderedIds[targetIdx - 1] ?? null;
          }
          if (dragIds.length === 1) {
            dispatch(commands.moveBlock(dragIds[0]!, null, afterSibling));
          } else {
            dispatch(commands.moveBlocks(dragIds, null, afterSibling));
          }
          geometry.getSurfaceElement()?.focus({ preventScroll: true });
        }
        return;
      }

      // Click gesture: select single or multi-block in engine + open BlockMenu (unless Shift/Mod multi-selecting)
      const orderedIds = getOrderedBlockElements()
        .map((e) => e.getAttribute('data-ravz-block-id') ?? '')
        .filter(Boolean);

      let nextSelected: string[];
      if (shiftKey && selectedBlockIds.length > 0) {
        const anchorIdx = orderedIds.indexOf(selectedBlockIds[0]!);
        const targetIdx = orderedIds.indexOf(targetBlockId);
        if (anchorIdx !== -1 && targetIdx !== -1) {
          const lo = Math.min(anchorIdx, targetIdx);
          const hi = Math.max(anchorIdx, targetIdx);
          nextSelected = orderedIds.slice(lo, hi + 1);
        } else {
          nextSelected = [targetBlockId];
        }
      } else if (modKey) {
        const exists = selectedBlockIds.includes(targetBlockId);
        nextSelected = exists
          ? selectedBlockIds.filter((id) => id !== targetBlockId)
          : [...selectedBlockIds, targetBlockId];
        if (nextSelected.length === 0) nextSelected = [targetBlockId];
      } else {
        nextSelected = [targetBlockId];
      }

      editor.callBatch([
        {
          kind: 'set_selection',
          payload: { selection: { kind: 'blocks', blockIds: nextSelected }, normalizeGrapheme: true },
        },
      ]);
      geometry.getSurfaceElement()?.focus({ preventScroll: true });

      if (!shiftKey && !modKey) {
        setMenuAnchorRect(gripRef.current?.getBoundingClientRect() ?? null);
        setMenuOpen((prev) => !prev);
      } else {
        setMenuOpen(false);
      }
    };

    doc.addEventListener('pointermove', onMove);
    doc.addEventListener('pointerup', onUp);
  };

  const bodyPortal = portalContainer ?? themeCtx.portalContainer ?? geometry.getSurfaceElement()?.ownerDocument.body;

  return createElement(
    'div',
    { 'data-ravz-gutter-layer': 'true' },
    createElement(
      'div',
      {
        className: classNames?.['block-handle'],
        'data-ravz-part': 'block-handle',
        'data-ravz-target-block': targetBlockId,
        'data-visible': visible ? 'true' : 'false',
        style: {
          transform: `translate3d(0, ${topPx}px, 0)`,
          insetInlineStart: `${leftPx}px`,
        },
      },
      createElement(
        'button',
        {
          type: 'button',
          tabIndex: -1,
          'aria-label': themeCtx.messages['blockHandle.insertBelow'],
          title: 'Click to add a block below',
          onMouseDown: (ev: { preventDefault(): void }) => ev.preventDefault(),
          onClick: handleInsertBelow,
        },
        createElement(KitIcon, { name: 'plus', size: 17 }),
      ),
      createElement(
        'button',
        {
          ref: gripRef,
          type: 'button',
          tabIndex: -1,
          'aria-label': themeCtx.messages['blockHandle.actions'],
          title: 'Drag to move · Click for options',
          onPointerDown: handleGripPointerDown,
        },
        createElement(KitIcon, { name: 'grip-vertical', size: 17 }),
      ),
    ),
    createElement(BlockMenu, {
      blockId: targetBlockId,
      selectedBlockIds,
      open: menuOpen,
      anchorRect: menuAnchorRect,
      onOpenChange: setMenuOpen,
      classNames,
      portalContainer,
    }),
    dropPreview
      ? createElement('div', {
          'data-ravz-drop-indicator': 'true',
          style: {
            top: `${dropPreview.lineTopPx}px`,
            insetInlineStart: `${dropPreview.lineLeftPx}px`,
            inlineSize: `${dropPreview.lineWidthPx}px`,
          },
        })
      : null,
    dragBadge && bodyPortal
      ? createPortal(
          createElement(
            'div',
            {
              'data-ravz-drag-ghost': 'true',
              style: { left: `${dragBadge.x}px`, top: `${dragBadge.y}px` },
            },
            dragBadge.count === 1 ? 'Moving 1 block' : `Moving ${dragBadge.count} blocks`,
          ),
          bodyPortal,
        )
      : null,
    marquee && bodyPortal
      ? createPortal(
          createElement('div', {
            'data-ravz-marquee': 'true',
            style: {
              left: `${marquee.left}px`,
              top: `${marquee.top}px`,
              width: `${marquee.width}px`,
              height: `${marquee.height}px`,
            },
          }),
          bodyPortal,
        )
      : null,
  );
}
BlockHandle.displayName = 'BlockHandle';
