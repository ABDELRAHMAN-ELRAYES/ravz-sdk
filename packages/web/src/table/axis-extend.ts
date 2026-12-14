/**
 * Interactive Table Pull-to-Add & Push-Back-to-Remove (`@ravz/web/src/table/axis-extend.ts`).
 *
 * Dragging the bottom add-row rail or right add-col rail:
 * - Uses the real measured height of the last row (or width of the last column) as the step size.
 * - Pulling outward slides in animated ghost rows / ghost columns live during the drag.
 * - Pushing back inward marks trailing empty rows / columns with `data-ravz-table-pending-remove="true"`
 *   so they fade and strike out before commit.
 * - Stops at the first row or column containing text and displays `"Row has content"` /
 *   `"Column has content"` in the drag badge so no data is accidentally lost.
 * - Commits the final delta in ONE engine transaction on `pointerup` (plain click = +1).
 * - Rolls back cleanly on `Escape` or `pointercancel`.
 */

import { commands, type RavzCoreEditor } from '@ravz/core';
import { startTableGesture } from './gesture-lock';
import {
  applyColDelta,
  applyRowDelta,
  clampColDelta,
  clampRowDelta,
  readColCount,
  readRows,
  TABLE_DEFAULT_COL_WIDTH_PX,
  travelToSteps,
  type WireTableGridState,
} from './grid-model';
import { measureTableGeometry } from './table-geometry';
import { syncTableOverlayLayout } from './table-overlay';
import { readLiveRowsFromDom } from './table-view';

export interface AxisExtendContext {
  readonly doc: Document;
  readonly surfaceEl: HTMLElement;
  readonly editor: RavzCoreEditor;
  readonly getGrid: (blockId: string) => WireTableGridState | null;
  readonly refreshTable: (blockId: string) => void;
}

const DEFAULT_ROW_STEP_PX = 36;
const MIN_STEP_PX = 24;

function clearGhostRows(tableEl: HTMLElement): void {
  for (const el of Array.from(tableEl.querySelectorAll('tr[data-ravz-table-ghost="true"]'))) {
    el.remove();
  }
}

function clearGhostCols(tableEl: HTMLElement): void {
  for (const el of Array.from(tableEl.querySelectorAll('[data-ravz-table-ghost-col="true"]'))) {
    el.remove();
  }
}

function clearPendingRemove(tableEl: HTMLElement): void {
  for (const el of tableEl.querySelectorAll<HTMLElement>('[data-ravz-table-pending-remove="true"]')) {
    el.removeAttribute('data-ravz-table-pending-remove');
  }
}

function syncGhostRows(doc: Document, tableEl: HTMLElement, colCount: number, count: number): void {
  const tbody = tableEl.querySelector('tbody');
  if (!tbody) return;
  const existing = Array.from(tbody.querySelectorAll('tr[data-ravz-table-ghost="true"]'));
  while (existing.length > count) {
    existing.pop()?.remove();
  }
  while (existing.length < count) {
    const tr = doc.createElement('tr');
    tr.setAttribute('data-ravz-table-ghost', 'true');
    for (let c = 0; c < colCount; c++) {
      const td = doc.createElement('td');
      const spacer = doc.createElement('div');
      spacer.setAttribute('data-ravz-table-ghost-cell', 'true');
      td.appendChild(spacer);
      tr.appendChild(td);
    }
    tbody.appendChild(tr);
    existing.push(tr);
  }
}

function syncGhostCols(doc: Document, tableEl: HTMLElement, colWidthPx: number, count: number): void {
  const colgroup = tableEl.querySelector('colgroup');
  if (colgroup) {
    const existingCols = Array.from(colgroup.querySelectorAll('col[data-ravz-table-ghost-col="true"]'));
    while (existingCols.length > count) existingCols.pop()?.remove();
    while (existingCols.length < count) {
      const col = doc.createElement('col');
      col.setAttribute('data-ravz-table-ghost-col', 'true');
      col.style.width = `${colWidthPx}px`;
      colgroup.appendChild(col);
      existingCols.push(col);
    }
  }
  const rows = Array.from(tableEl.querySelectorAll('tr[data-ravz-table-row-index]'));
  for (const tr of rows) {
    const isHead = tr.parentElement?.tagName.toLowerCase() === 'thead';
    const existingCells = Array.from(tr.querySelectorAll('[data-ravz-table-ghost-col="true"]'));
    while (existingCells.length > count) existingCells.pop()?.remove();
    while (existingCells.length < count) {
      const cell = doc.createElement(isHead ? 'th' : 'td');
      cell.setAttribute('data-ravz-table-ghost-col', 'true');
      cell.setAttribute('data-ravz-table-ghost', 'true');
      const spacer = doc.createElement('div');
      spacer.setAttribute('data-ravz-table-ghost-cell', 'true');
      cell.appendChild(spacer);
      tr.appendChild(cell);
      existingCells.push(cell);
    }
  }
}

function markPendingRemoveRows(tableEl: HTMLElement, removeCount: number): void {
  clearPendingRemove(tableEl);
  if (removeCount <= 0) return;
  const rows = Array.from(tableEl.querySelectorAll<HTMLElement>('tr[data-ravz-table-row-index]'));
  for (let i = Math.max(0, rows.length - removeCount); i < rows.length; i++) {
    rows[i]!.setAttribute('data-ravz-table-pending-remove', 'true');
  }
}

function markPendingRemoveCols(tableEl: HTMLElement, colCount: number, removeCount: number): void {
  clearPendingRemove(tableEl);
  if (removeCount <= 0) return;
  const firstRemoved = Math.max(0, colCount - removeCount);
  for (let c = firstRemoved; c < colCount; c++) {
    for (const cell of tableEl.querySelectorAll<HTMLElement>(`[data-ravz-table-col-index="${c}"]`)) {
      cell.setAttribute('data-ravz-table-pending-remove', 'true');
    }
  }
}

/** Starts a pull-to-add / push-back-to-remove gesture on an edge `+` rail. */
export function beginAxisExtend(
  ctx: AxisExtendContext,
  ev: PointerEvent,
  edgeBtn: HTMLElement,
): void {
  const kind = edgeBtn.getAttribute('data-ravz-block-control');
  const tableBlockEl = edgeBtn.closest('[data-ravz-block-kind="core.table"]') as HTMLElement | null;
  const tableEl = tableBlockEl?.querySelector('[data-ravz-table-inner="true"]') as HTMLElement | null;
  const blockId = tableBlockEl?.getAttribute('data-ravz-block-id');
  if (!tableBlockEl || !tableEl || !blockId) return;
  const grid = ctx.getGrid(blockId);
  if (!grid) return;

  ev.preventDefault();
  ev.stopPropagation();

  const liveRows = readLiveRowsFromDom(tableBlockEl, readRows(grid));
  const liveGrid: WireTableGridState = {
    ...grid,
    rows: liveRows.map((r) => ({ cells: r.map((text) => ({ text })) })),
  };
  const isCol = kind === 'table-add-col';
  const rowCount = grid.rows.length;
  const colCount = readColCount(grid);
  const geo = measureTableGeometry(tableBlockEl);
  const lastRowH = geo?.rows[geo.rows.length - 1]?.size ?? DEFAULT_ROW_STEP_PX;
  const lastColW = geo?.cols[geo.cols.length - 1]?.size ?? TABLE_DEFAULT_COL_WIDTH_PX;
  const stepPx = Math.max(MIN_STEP_PX, Math.round(isCol ? lastColW : lastRowH));
  const wasSized = tableEl.hasAttribute('data-ravz-table-sized');
  const prevInlineSize = tableEl.style.inlineSize;
  const baseTableWidth = Math.round(geo?.tableWidth ?? colCount * TABLE_DEFAULT_COL_WIDTH_PX);

  const startX = ev.clientX;
  const startY = ev.clientY;
  let dragged = false;
  let currentDelta = 0;

  const badge = ctx.doc.createElement('span');
  badge.setAttribute('data-ravz-table-drag-badge', 'true');
  edgeBtn.setAttribute('data-dragging', 'true');

  const updateBadge = (clamped: number, blockedByContent: boolean): void => {
    if (!badge.parentNode) edgeBtn.appendChild(badge);
    const nextR = isCol ? rowCount : rowCount + clamped;
    const nextC = isCol ? colCount + clamped : colCount;
    if (blockedByContent) {
      badge.textContent = isCol ? `Column has content (${nextR}×${nextC})` : `Row has content (${nextR}×${nextC})`;
      badge.setAttribute('data-direction', 'blocked');
      return;
    }
    const abs = Math.abs(clamped);
    const unit = isCol ? (abs === 1 ? 'col' : 'cols') : abs === 1 ? 'row' : 'rows';
    const deltaLabel = clamped > 0 ? `+${clamped} ${unit}` : clamped < 0 ? `−${abs} ${unit}` : '0';
    badge.textContent = `${deltaLabel} (${nextR}×${nextC})`;
    badge.setAttribute('data-direction', clamped < 0 ? 'remove' : 'add');
  };

  const cleanupPreview = (): void => {
    clearGhostRows(tableEl);
    clearGhostCols(tableEl);
    clearPendingRemove(tableEl);
    if (wasSized) tableEl.style.inlineSize = prevInlineSize;
    edgeBtn.style.transform = '';
    edgeBtn.removeAttribute('data-dragging');
    badge.remove();
  };

  startTableGesture({
    doc: ctx.doc,
    tableBlockEl,
    captureEl: edgeBtn,
    pointerId: ev.pointerId,
    cursor: isCol ? 'ew-resize' : 'ns-resize',
    onMove(moveEv) {
      const travel = isCol ? moveEv.clientX - startX : moveEv.clientY - startY;
      if (Math.abs(travel) >= 6) dragged = true;
      if (!dragged) return;

      const requested = travelToSteps(travel, stepPx);
      const clamped = isCol ? clampColDelta(liveGrid, requested) : clampRowDelta(liveGrid, requested);
      const blockedByContent = requested < 0 && clamped > requested;

      // Smooth rail follow clamped to the actual allowed preview travel so it visibly resists content.
      const clampedTravel =
        blockedByContent
          ? clamped * stepPx
          : clamped > 0
            ? Math.min(travel, (clamped + 0.5) * stepPx)
            : Math.max(travel, (clamped - 0.5) * stepPx);
      edgeBtn.style.transform = isCol
        ? `translate3d(${Math.round(clampedTravel)}px, 0, 0)`
        : `translate3d(0, ${Math.round(clampedTravel)}px, 0)`;

      if (clamped !== currentDelta || blockedByContent) {
        currentDelta = clamped;
        if (isCol) {
          const ghostCount = Math.max(0, clamped);
          syncGhostCols(ctx.doc, tableEl, stepPx, ghostCount);
          if (wasSized) {
            tableEl.style.inlineSize = `${baseTableWidth + ghostCount * stepPx}px`;
          }
          markPendingRemoveCols(tableEl, colCount, Math.max(0, -clamped));
        } else {
          syncGhostRows(ctx.doc, tableEl, colCount, Math.max(0, clamped));
          markPendingRemoveRows(tableEl, Math.max(0, -clamped));
        }
        updateBadge(clamped, blockedByContent);
      }
    },
    onCommit() {
      const finalDelta = dragged ? currentDelta : 1;
      if (finalDelta !== 0) {
        const patch = isCol ? applyColDelta(liveGrid, finalDelta) : applyRowDelta(liveGrid, finalDelta);
        if (patch) {
          ctx.editor.dispatch(commands.updateBlockProperties(blockId, patch));
        }
      }
      syncTableOverlayLayout(tableBlockEl);
    },
    onCancel() {
      syncTableOverlayLayout(tableBlockEl);
    },
    onCleanup: cleanupPreview,
  });
}
