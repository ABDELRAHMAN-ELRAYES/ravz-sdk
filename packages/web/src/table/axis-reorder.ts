/**
 * Table Column & Row Bar Click-Select + Drag-Reorder (`@ravz/web/src/table/axis-reorder.ts`).
 *
 * Unified pointer gesture on `[data-ravz-table-col-bar]` and `[data-ravz-table-row-bar]`:
 * - Click (`< 5px` travel): highlights the full column/row and opens `TableAxisMenu` with live grid.
 * - Drag (`>= 5px` travel): uses geometry cached ONCE on pointerdown (zero per-frame layout reads),
 *   moves `[data-ravz-table-drop-line]` via GPU `translate3d`, and commits `moveColumn` / `moveRow`
 *   in ONE undoable transaction on release.
 */

import { commands, type RavzCoreEditor } from '@ravz/core';
import { selectTableAxisAndOpenMenu } from './axis-selection';
import { startTableGesture } from './gesture-lock';
import { moveColumn, moveRow, readRows, type WireTableGridState } from './grid-model';
import { computeReorderTargetIndex, measureTableGeometry } from './table-geometry';
import { syncTableOverlayLayout } from './table-overlay';
import { readLiveRowsFromDom } from './table-view';

export interface AxisReorderContext {
  readonly doc: Document;
  readonly surfaceEl: HTMLElement;
  readonly editor: RavzCoreEditor;
  readonly getGrid: (blockId: string) => WireTableGridState | null;
  readonly refreshTable: (blockId: string) => void;
}

const DRAG_THRESHOLD_PX = 5;

/** Handles pointerdown on a column bar or row bar (click to select/menu, drag to reorder). */
export function beginAxisBarGesture(
  ctx: AxisReorderContext,
  ev: PointerEvent,
  barEl: HTMLElement,
  axis: 'col' | 'row',
): void {
  const tableBlockEl = barEl.closest('[data-ravz-block-kind="core.table"]') as HTMLElement | null;
  const scrollEl = tableBlockEl?.querySelector('[data-ravz-table-scroll="true"]') as HTMLElement | null;
  const dropLine = tableBlockEl?.querySelector('[data-ravz-table-drop-line="true"]') as HTMLElement | null;
  const blockId = tableBlockEl?.getAttribute('data-ravz-block-id');
  const fromIdx = Number(
    barEl.getAttribute(axis === 'col' ? 'data-ravz-table-col-bar' : 'data-ravz-table-row-bar') ?? '-1',
  );
  if (!tableBlockEl || !scrollEl || !blockId || fromIdx < 0) return;

  ev.preventDefault();
  ev.stopPropagation();

  // Snapshot geometry ONCE on pointerdown so pointermove does zero forced layout reads
  const cachedGeo = measureTableGeometry(tableBlockEl);
  const cachedScrollRect = scrollEl.getBoundingClientRect();
  const startX = ev.clientX;
  const startY = ev.clientY;
  let dragging = false;
  let targetIdx = fromIdx;

  const hideDropLine = (): void => {
    if (!dropLine) return;
    dropLine.removeAttribute('data-active');
    dropLine.removeAttribute('data-axis');
    dropLine.style.transform = '';
    dropLine.style.inlineSize = '';
    dropLine.style.blockSize = '';
  };

  startTableGesture({
    doc: ctx.doc,
    tableBlockEl,
    captureEl: barEl,
    pointerId: ev.pointerId,
    cursor: 'grabbing',
    onMove(moveEv) {
      const dx = moveEv.clientX - startX;
      const dy = moveEv.clientY - startY;
      if (!dragging && Math.hypot(dx, dy) < DRAG_THRESHOLD_PX) return;
      if (!dragging) {
        dragging = true;
        barEl.setAttribute('data-dragging', 'true');
        if (dropLine && cachedGeo) {
          dropLine.setAttribute('data-active', 'true');
          dropLine.setAttribute('data-axis', axis);
          if (axis === 'col') {
            dropLine.style.inlineSize = '2px';
            dropLine.style.blockSize = `${Math.round(cachedGeo.tableHeight)}px`;
          } else {
            dropLine.style.inlineSize = `${Math.round(cachedGeo.tableWidth)}px`;
            dropLine.style.blockSize = '2px';
          }
        }
      }
      if (!cachedGeo || !dropLine) return;

      if (axis === 'col') {
        const xInScroll = moveEv.clientX - cachedScrollRect.left + scrollEl.scrollLeft;
        const hit = computeReorderTargetIndex(cachedGeo.cols, xInScroll);
        targetIdx = hit.targetIndex;
        dropLine.style.transform = `translate3d(${Math.round(hit.linePos)}px, ${Math.round(cachedGeo.tableTop)}px, 0)`;
      } else {
        const yInScroll = moveEv.clientY - cachedScrollRect.top + scrollEl.scrollTop;
        const hit = computeReorderTargetIndex(cachedGeo.rows, yInScroll);
        targetIdx = hit.targetIndex;
        dropLine.style.transform = `translate3d(${Math.round(cachedGeo.tableLeft)}px, ${Math.round(hit.linePos)}px, 0)`;
      }
    },
    onCommit() {
      if (!dragging) {
        selectTableAxisAndOpenMenu({
          surfaceEl: ctx.surfaceEl,
          tableBlockEl,
          blockId,
          axis,
          index: fromIdx,
          anchorEl: barEl,
          grid: ctx.getGrid(blockId),
        });
        return;
      }
      if (targetIdx !== fromIdx) {
        const fresh = ctx.getGrid(blockId);
        if (fresh) {
          const liveRows = readLiveRowsFromDom(tableBlockEl, readRows(fresh));
          const liveGrid: WireTableGridState = {
            ...fresh,
            rows: liveRows.map((r) => ({ cells: r.map((text) => ({ text })) })),
          };
          const patch = axis === 'col' ? moveColumn(liveGrid, fromIdx, targetIdx) : moveRow(liveGrid, fromIdx, targetIdx);
          if (patch) {
            ctx.editor.dispatch(commands.updateBlockProperties(blockId, patch));
          }
        }
      }
      syncTableOverlayLayout(tableBlockEl);
    },
    onCancel() {
      syncTableOverlayLayout(tableBlockEl);
    },
    onCleanup() {
      barEl.removeAttribute('data-dragging');
      hideDropLine();
    },
  });
}
