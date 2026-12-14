/**
 * Full-Height Table Column Boundary Resize (`@ravz/web/src/table/column-resize.ts`).
 *
 * Handles:
 * - Smooth rAF-coalesced drag on `[data-ravz-table-boundary]` with pointer capture & cursor lock.
 * - First resize switches table to `data-ravz-table-sized="true"` with measured widths so sibling
 *   columns never jump.
 * - `Shift` + drag compensates the right neighbor column to preserve total table width.
 * - Live width badge (`240px`), `Escape` / `pointercancel` restore, and single undoable commit.
 * - Double-click auto-fit to widest cell content (measured off-screen via canvas/text span, clamped).
 * - Keyboard `ArrowLeft` / `ArrowRight` (`8px`, `Shift` = `32px`) on focusable separator.
 */

import { commands, type RavzCoreEditor } from '@ravz/core';
import { startTableGesture } from './gesture-lock';
import {
  buildTablePropertiesPatch,
  clampColumnWidth,
  readColCount,
  readRows,
  TABLE_DEFAULT_COL_WIDTH_PX,
  TABLE_MIN_COL_WIDTH_PX,
  withColumnWidth,
  withCompensatedWidths,
  type WireTableGridState,
} from './grid-model';
import { syncTableOverlayLayout } from './table-overlay';
import { readLiveRowsFromDom, syncTableCellHeights } from './table-view';

export interface ColumnResizeContext {
  readonly doc: Document;
  readonly surfaceEl: HTMLElement;
  readonly editor: RavzCoreEditor;
  readonly getGrid: (blockId: string) => WireTableGridState | null;
  readonly refreshTable: (blockId: string) => void;
  readonly isReadOnly: () => boolean;
}

function measureCurrentColumnWidths(tableBlockEl: HTMLElement, grid: WireTableGridState): number[] {
  const colCount = readColCount(grid);
  const firstRowCells = Array.from(
    tableBlockEl.querySelectorAll('tr[data-ravz-table-row-index="0"] > th, tr[data-ravz-table-row-index="0"] > td'),
  ) as HTMLElement[];
  return Array.from({ length: colCount }, (_, i) => {
    const fromGrid = grid.columnWidths?.[i];
    if (typeof fromGrid === 'number' && fromGrid >= TABLE_MIN_COL_WIDTH_PX) return fromGrid;
    const measured = firstRowCells[i]?.getBoundingClientRect().width;
    return clampColumnWidth(measured && measured > 0 ? measured : TABLE_DEFAULT_COL_WIDTH_PX);
  });
}

function applyWidthsToDom(tableEl: HTMLElement, widths: readonly number[]): void {
  tableEl.setAttribute('data-ravz-table-sized', 'true');
  tableEl.style.minInlineSize = '0px';
  const total = widths.reduce((sum, w) => sum + w, 0);
  tableEl.style.inlineSize = `${Math.round(total)}px`;
  const cols = Array.from(tableEl.querySelectorAll('colgroup > col')) as HTMLElement[];
  for (let i = 0; i < widths.length; i++) {
    if (cols[i]) cols[i]!.style.width = `${widths[i]}px`;
  }
}

function restoreDomWidths(
  tableEl: HTMLElement,
  hadSizedAttr: boolean,
  prevInlineSize: string,
  prevMinInlineSize: string,
  prevColStyles: readonly string[],
): void {
  if (!hadSizedAttr) tableEl.removeAttribute('data-ravz-table-sized');
  tableEl.style.inlineSize = prevInlineSize;
  tableEl.style.minInlineSize = prevMinInlineSize;
  const cols = Array.from(tableEl.querySelectorAll('colgroup > col')) as HTMLElement[];
  for (let i = 0; i < cols.length; i++) {
    cols[i]!.style.width = prevColStyles[i] ?? '';
  }
}

function measureAutoFitWidth(doc: Document, tableBlockEl: HTMLElement, colIdx: number): number {
  const inputs = Array.from(
    tableBlockEl.querySelectorAll<HTMLInputElement | HTMLTextAreaElement>(
      `[data-ravz-table-cell="true"][data-ravz-table-col="${colIdx}"]`,
    ),
  );
  if (inputs.length === 0) return TABLE_DEFAULT_COL_WIDTH_PX;
  const sample = inputs[0]!;
  const view = doc.defaultView;
  const cs = view?.getComputedStyle(sample);
  const probe = doc.createElement('span');
  probe.style.position = 'fixed';
  probe.style.visibility = 'hidden';
  probe.style.whiteSpace = 'pre';
  probe.style.pointerEvents = 'none';
  if (cs) {
    probe.style.fontFamily = cs.fontFamily;
    probe.style.fontSize = cs.fontSize;
    probe.style.fontWeight = cs.fontWeight;
    probe.style.letterSpacing = cs.letterSpacing;
  }
  doc.body?.appendChild(probe);
  let maxW = TABLE_MIN_COL_WIDTH_PX;
  try {
    for (const inp of inputs) {
      probe.textContent = inp.value || '';
      const w = Math.ceil(probe.getBoundingClientRect().width) + 28;
      if (w > maxW) maxW = w;
    }
  } finally {
    probe.remove();
  }
  return clampColumnWidth(maxW);
}

/** Starts a smooth column boundary drag-resize gesture. */
export function beginColumnResize(
  ctx: ColumnResizeContext,
  ev: PointerEvent,
  boundaryEl: HTMLElement,
): void {
  const tableBlockEl = boundaryEl.closest('[data-ravz-block-kind="core.table"]') as HTMLElement | null;
  const tableEl = tableBlockEl?.querySelector('[data-ravz-table-inner="true"]') as HTMLElement | null;
  const blockId = tableBlockEl?.getAttribute('data-ravz-block-id');
  const colIdx = Number(boundaryEl.getAttribute('data-ravz-table-boundary') ?? '-1');
  if (!tableBlockEl || !tableEl || !blockId || colIdx < 0) return;
  const grid = ctx.getGrid(blockId);
  if (!grid) return;

  ev.preventDefault();
  ev.stopPropagation();

  const hadSizedAttr = tableEl.hasAttribute('data-ravz-table-sized');
  const prevInlineSize = tableEl.style.inlineSize;
  const prevMinInlineSize = tableEl.style.minInlineSize;
  const prevColStyles = Array.from(tableEl.querySelectorAll<HTMLElement>('colgroup > col')).map((c) => c.style.width);
  const startWidths = measureCurrentColumnWidths(tableBlockEl, grid);
  const liveRowsSnapshot = readLiveRowsFromDom(tableBlockEl, readRows(grid));
  const startX = ev.clientX;
  let currentWidths = [...startWidths];
  let moved = false;

  // Lock all current column widths before drag begins so sibling columns never shift.
  applyWidthsToDom(tableEl, startWidths);
  boundaryEl.setAttribute('data-resizing', 'true');
  tableEl.setAttribute('data-ravz-table-resizing', 'true');

  const badge = ctx.doc.createElement('span');
  badge.setAttribute('data-ravz-table-drag-badge', 'true');
  badge.textContent = `${startWidths[colIdx]}px`;
  boundaryEl.appendChild(badge);

  startTableGesture({
    doc: ctx.doc,
    tableBlockEl,
    captureEl: boundaryEl,
    pointerId: ev.pointerId,
    cursor: 'col-resize',
    onMove(moveEv) {
      const dx = moveEv.clientX - startX;
      if (Math.abs(dx) >= 1) moved = true;
      currentWidths = moveEv.shiftKey
        ? withCompensatedWidths(startWidths, colIdx, dx)
        : withColumnWidth(startWidths, colIdx, startWidths[colIdx]! + dx);
      applyWidthsToDom(tableEl, currentWidths);
      syncTableCellHeights(tableBlockEl);
      badge.textContent = `${currentWidths[colIdx]}px`;
      syncTableOverlayLayout(tableBlockEl);
    },
    onCommit() {
      if (!moved) {
        restoreDomWidths(tableEl, hadSizedAttr, prevInlineSize, prevMinInlineSize, prevColStyles);
        syncTableCellHeights(tableBlockEl);
        syncTableOverlayLayout(tableBlockEl);
        return;
      }
      const fresh = ctx.getGrid(blockId);
      if (fresh) {
        ctx.editor.dispatch(
          commands.updateBlockProperties(
            blockId,
            buildTablePropertiesPatch(fresh, { rows: liveRowsSnapshot, column_widths: currentWidths }),
          ),
        );
      }
      syncTableOverlayLayout(tableBlockEl);
    },
    onCancel() {
      restoreDomWidths(tableEl, hadSizedAttr, prevInlineSize, prevMinInlineSize, prevColStyles);
      syncTableCellHeights(tableBlockEl);
      syncTableOverlayLayout(tableBlockEl);
    },
    onCleanup() {
      boundaryEl.removeAttribute('data-resizing');
      tableEl.removeAttribute('data-ravz-table-resizing');
      badge.remove();
    },
  });
}

/** Auto-fits a column to its widest cell text on double-click. */
export function handleBoundaryDoubleClick(ctx: ColumnResizeContext, boundaryEl: HTMLElement): void {
  if (ctx.isReadOnly()) return;
  const tableBlockEl = boundaryEl.closest('[data-ravz-block-kind="core.table"]') as HTMLElement | null;
  const blockId = tableBlockEl?.getAttribute('data-ravz-block-id');
  const colIdx = Number(boundaryEl.getAttribute('data-ravz-table-boundary') ?? '-1');
  if (!tableBlockEl || !blockId || colIdx < 0) return;
  const grid = ctx.getGrid(blockId);
  if (!grid) return;

  const widths = measureCurrentColumnWidths(tableBlockEl, grid);
  const fit = measureAutoFitWidth(ctx.doc, tableBlockEl, colIdx);
  const nextWidths = withColumnWidth(widths, colIdx, fit);
  ctx.editor.dispatch(
    commands.updateBlockProperties(blockId, buildTablePropertiesPatch(grid, { column_widths: nextWidths })),
  );
}

/** Handles keyboard ArrowLeft / ArrowRight resizing on a focused column boundary separator. */
export function handleBoundaryKeyDown(
  ctx: ColumnResizeContext,
  ev: KeyboardEvent,
  boundaryEl: HTMLElement,
): boolean {
  if (ctx.isReadOnly()) return false;
  if (ev.key !== 'ArrowLeft' && ev.key !== 'ArrowRight') return false;
  const tableBlockEl = boundaryEl.closest('[data-ravz-block-kind="core.table"]') as HTMLElement | null;
  const blockId = tableBlockEl?.getAttribute('data-ravz-block-id');
  const colIdx = Number(boundaryEl.getAttribute('data-ravz-table-boundary') ?? '-1');
  if (!tableBlockEl || !blockId || colIdx < 0) return false;
  const grid = ctx.getGrid(blockId);
  if (!grid) return false;

  ev.preventDefault();
  ev.stopPropagation();
  const step = ev.shiftKey ? 32 : 8;
  const delta = ev.key === 'ArrowRight' ? step : -step;
  const widths = measureCurrentColumnWidths(tableBlockEl, grid);
  const nextWidths = withColumnWidth(widths, colIdx, widths[colIdx]! + delta);
  ctx.editor.dispatch(
    commands.updateBlockProperties(blockId, buildTablePropertiesPatch(grid, { column_widths: nextWidths })),
  );
  return true;
}
