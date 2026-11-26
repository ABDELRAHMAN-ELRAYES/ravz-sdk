import { DRAG_THRESHOLD_PX } from '../constants/editor';
import type { RavzEditor } from '../public/createEditor';
import type { EditorStore } from '../store/EditorStore';
import type { DragDropPreviewState, InteractionStore } from '../store/InteractionStore';
import type { BlockIdString, CommandInput, ParentKey } from '../types/wire';

export interface StartHandleInteractionParams {
  readonly startEvent: {
    readonly clientX: number;
    readonly clientY: number;
    readonly shiftKey: boolean;
    readonly metaKey: boolean;
    readonly ctrlKey: boolean;
    readonly currentTarget: HTMLElement;
  };
  readonly blockId: BlockIdString;
  readonly surfaceEl: HTMLElement;
  readonly scrollContainerEl: HTMLElement | null;
  readonly editor: RavzEditor;
  readonly store: EditorStore;
  readonly interactions: InteractionStore;
}

function buildMoveCommandForDrop(
  draggedBlockIds: readonly BlockIdString[],
  store: EditorStore,
  targetBlockId: BlockIdString,
  placement: 'before' | 'after' | 'inside',
): CommandInput | null {
  const targetBlock = store.getBlock(targetBlockId);
  if (!targetBlock) return null;

  if (placement === 'inside') {
    const existingChildren = store.getChildIds(targetBlockId);
    const lastChild = existingChildren[existingChildren.length - 1] ?? null;
    return {
      type: 'MoveBlocks',
      blockIds: [...draggedBlockIds],
      newParent: targetBlockId,
      afterSibling: lastChild,
    };
  }

  const parentKey: ParentKey = targetBlock.parentId;
  const siblings = store.getChildIds(parentKey);
  const targetIdx = siblings.indexOf(targetBlockId);
  if (targetIdx < 0) return null;

  const newParent = parentKey === 'root' ? null : parentKey;
  if (placement === 'after') {
    return {
      type: 'MoveBlocks',
      blockIds: [...draggedBlockIds],
      newParent,
      afterSibling: targetBlockId,
    };
  }

  // placement === 'before' -> afterSibling is the nearest non-dragged sibling preceding targetIdx
  let afterSibling: BlockIdString | null = null;
  for (let i = targetIdx - 1; i >= 0; i--) {
    const candidate = siblings[i];
    if (candidate && !draggedBlockIds.includes(candidate)) {
      afterSibling = candidate;
      break;
    }
  }
  return {
    type: 'MoveBlocks',
    blockIds: [...draggedBlockIds],
    newParent,
    afterSibling,
  };
}

/**
 * Coordinates `⋮⋮` block handle click/multi-select vs pointer drag-and-drop reorder (`§6.3`, `Diagram 3`):
 * - `< 5px` movement: selects block (with `Shift+Click` contiguous range & `Mod+Click` toggle) and opens `BlockActionsMenu`.
 * - `>= 5px` movement: live hit-testing across rendered block rows with container auto-scroll and single-transaction `MoveBlocks` commit.
 */
export function startBlockHandlePointerSession(params: StartHandleInteractionParams): void {
  const {
    startEvent,
    blockId,
    surfaceEl,
    scrollContainerEl,
    editor,
    store,
    interactions,
  } = params;

  const startX = startEvent.clientX;
  const startY = startEvent.clientY;
  const handleRect = startEvent.currentTarget.getBoundingClientRect();

  const currentSel = store.getSelection();
  const initialSelectedIds =
    currentSel.kind === 'block' && currentSel.blockIds.includes(blockId)
      ? [...currentSel.blockIds]
      : [blockId];

  let dragging = false;
  let lastPreview: DragDropPreviewState | null = null;
  let autoScrollTimer: ReturnType<typeof setInterval> | null = null;
  let lastPointerY = startY;
  let lastPointerX = startX;

  const updateDropTargetAt = (clientX: number, clientY: number) => {
    const rowElements = surfaceEl.querySelectorAll<HTMLElement>('[data-ravz-block-row]');
    let bestRow: HTMLElement | null = null;
    let bestDist = Number.POSITIVE_INFINITY;

    for (let i = 0; i < rowElements.length; i++) {
      const row = rowElements[i];
      if (!row) continue;
      const rowId = row.getAttribute('data-ravz-block-row');
      if (!rowId || initialSelectedIds.includes(rowId)) continue;
      const r = row.getBoundingClientRect();
      if (clientY >= r.top && clientY <= r.bottom) {
        bestRow = row;
        bestDist = 0;
        break;
      }
      const d = clientY < r.top ? r.top - clientY : clientY - r.bottom;
      if (d < bestDist) {
        bestDist = d;
        bestRow = row;
      }
    }

    if (!bestRow) {
      lastPreview = null;
      interactions.setDragPreview(null);
      return;
    }

    const targetId = bestRow.getAttribute('data-ravz-block-row');
    if (!targetId) return;
    const rect = bestRow.getBoundingClientRect();
    const midY = rect.top + rect.height / 2;

    // Check if user dragged horizontally inward (`>= 32px` from row start) to nest inside container
    let placement: 'before' | 'after' | 'inside' = clientY < midY ? 'before' : 'after';
    if (clientX - rect.left >= 44 && clientY > rect.top + 4 && clientY < rect.bottom - 4) {
      const insideCmd = buildMoveCommandForDrop(initialSelectedIds, store, targetId, 'inside');
      if (insideCmd && editor.canExecute(insideCmd)) {
        placement = 'inside';
      }
    }

    const candidateCmd = buildMoveCommandForDrop(initialSelectedIds, store, targetId, placement);
    const valid = candidateCmd !== null && editor.canExecute(candidateCmd);
    const indicatorY = placement === 'before' ? rect.top : rect.bottom;
    const indentOffset = placement === 'inside' ? 24 : 0;

    const preview: DragDropPreviewState = {
      draggedBlockIds: initialSelectedIds,
      targetBlockId: targetId,
      placement,
      indicatorY,
      indicatorLeft: rect.left + indentOffset,
      indicatorWidth: Math.max(80, rect.width - indentOffset),
      valid,
    };
    lastPreview = preview;
    interactions.setDragPreview(preview);
  };

  const maybeAutoScroll = () => {
    const scroller =
      scrollContainerEl ??
      (typeof document !== 'undefined' ? (document.scrollingElement as HTMLElement | null) : null);
    if (!scroller) return;
    const isDocScroller =
      typeof document !== 'undefined' && scroller === document.scrollingElement;
    const topEdge = isDocScroller ? 0 : scroller.getBoundingClientRect().top;
    const bottomEdge = isDocScroller
      ? window.innerHeight
      : scroller.getBoundingClientRect().bottom;
    const edgeZone = 56;

    if (lastPointerY < topEdge + edgeZone) {
      scroller.scrollTop = Math.max(0, scroller.scrollTop - 18);
      updateDropTargetAt(lastPointerX, lastPointerY);
    } else if (lastPointerY > bottomEdge - edgeZone) {
      scroller.scrollTop += 18;
      updateDropTargetAt(lastPointerX, lastPointerY);
    }
  };

  const onPointerMove = (ev: PointerEvent) => {
    lastPointerX = ev.clientX;
    lastPointerY = ev.clientY;
    const dx = ev.clientX - startX;
    const dy = ev.clientY - startY;
    if (!dragging && Math.hypot(dx, dy) >= DRAG_THRESHOLD_PX) {
      dragging = true;
      interactions.closeAllMenus();
      editor.setSelection({ kind: 'block', blockIds: initialSelectedIds });
      autoScrollTimer = setInterval(maybeAutoScroll, 24);
    }
    if (dragging) {
      ev.preventDefault();
      updateDropTargetAt(ev.clientX, ev.clientY);
    }
  };

  const cleanup = () => {
    window.removeEventListener('pointermove', onPointerMove);
    window.removeEventListener('pointerup', onPointerUp);
    window.removeEventListener('pointercancel', onPointerCancel);
    if (autoScrollTimer) {
      clearInterval(autoScrollTimer);
      autoScrollTimer = null;
    }
    interactions.setDragPreview(null);
  };

  const onPointerUp = (ev: PointerEvent) => {
    const wasDragging = dragging;
    const finalPreview = lastPreview;
    cleanup();

    if (wasDragging) {
      if (finalPreview && finalPreview.valid) {
        const moveCmd = buildMoveCommandForDrop(
          finalPreview.draggedBlockIds,
          store,
          finalPreview.targetBlockId,
          finalPreview.placement,
        );
        if (moveCmd && editor.canExecute(moveCmd)) {
          editor.dispatchCommand(moveCmd);
        }
      }
      return;
    }

    // Click (< 5px movement): update block selection & open contextual menu!
    if (ev.shiftKey || startEvent.shiftKey) {
      interactions.closeAllMenus();
      const rootIds = store.getRootIds();
      const prevAnchor =
        currentSel.kind === 'block' && currentSel.blockIds.length > 0
          ? currentSel.blockIds[0]
          : currentSel.kind === 'collapsed'
            ? currentSel.blockId
            : null;
      const aIdx = prevAnchor ? rootIds.indexOf(prevAnchor) : -1;
      const bIdx = rootIds.indexOf(blockId);
      if (aIdx >= 0 && bIdx >= 0) {
        const lo = Math.min(aIdx, bIdx);
        const hi = Math.max(aIdx, bIdx);
        editor.setSelection({ kind: 'block', blockIds: rootIds.slice(lo, hi + 1) });
        return;
      }
    }

    if (ev.metaKey || ev.ctrlKey || startEvent.metaKey || startEvent.ctrlKey) {
      interactions.closeAllMenus();
      const existing = currentSel.kind === 'block' ? [...currentSel.blockIds] : [];
      const next = existing.includes(blockId)
        ? existing.filter((id) => id !== blockId)
        : [...existing, blockId];
      if (next.length > 0) {
        editor.setSelection({ kind: 'block', blockIds: next });
      }
      return;
    }

    if (currentSel.kind !== 'block' || !currentSel.blockIds.includes(blockId)) {
      editor.setSelection({ kind: 'block', blockIds: [blockId] });
    }
    interactions.setBlockMenu({
      blockId,
      anchorRect: {
        top: handleRect.top,
        left: handleRect.left,
        bottom: handleRect.bottom,
      },
    });
  };

  const onPointerCancel = () => {
    cleanup();
  };

  window.addEventListener('pointermove', onPointerMove);
  window.addEventListener('pointerup', onPointerUp);
  window.addEventListener('pointercancel', onPointerCancel);
}
