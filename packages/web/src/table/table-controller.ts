/**
 * Interactive Table Controller Composition Root (`@ravz/web/src/table/table-controller.ts`).
 *
 * Composes the focused table interaction modules:
 * - `table-overlay.ts`: full-width column bars, full-height row bars, full-height boundary zones, and rails.
 * - `column-resize.ts`: rAF-coalesced boundary drag-resize, Shift compensation, double-click auto-fit, keyboard resize.
 * - `axis-extend.ts`: live pull-to-add & push-back-to-remove with ghost previews and content protection.
 * - `axis-reorder.ts` + `axis-selection.ts`: bar click-to-select/menu (with live grid) and drag-to-reorder.
 * - `cell-editing.ts`: cell commit on `focusout` and `Tab`/`Enter` navigation.
 */

import type { RavzCoreEditor } from '@ravz/core';
import type { DomRenderer } from '../renderer/dom-renderer';
import { beginAxisExtend } from './axis-extend';
import { beginAxisBarGesture } from './axis-reorder';
import { clearTableAxisSelection } from './axis-selection';
import { attachTableCellEditing } from './cell-editing';
import {
  beginColumnResize,
  handleBoundaryDoubleClick,
  handleBoundaryKeyDown,
} from './column-resize';
import { buildTablePropertiesPatch, type WireTableGridState } from './grid-model';
import { attachTableOverlayManager } from './table-overlay';

export { buildTablePropertiesPatch, type WireTableGridState };

export interface TableControllerOptions {
  readonly doc: Document;
  readonly surfaceEl: HTMLElement;
  readonly editor: RavzCoreEditor;
  readonly renderer: DomRenderer;
  readonly isReadOnly: () => boolean;
  readonly trackListener?: ((label: string) => () => void) | undefined;
}

/** Attaches all interactive table controllers to `surfaceEl`. Returns a single cleanup function. */
export function attachTableController(opts: TableControllerOptions): () => void {
  const { doc, surfaceEl, editor, renderer, isReadOnly, trackListener } = opts;
  const releases: Array<() => void> = [];

  const getGrid = (blockId: string): WireTableGridState | null => {
    const rec = renderer.index.get(blockId);
    const g = rec?.mirror.tableGrid as WireTableGridState | null | undefined;
    if (!g || !Array.isArray(g.rows) || g.rows.length === 0) return null;
    return g;
  };

  const refreshTable = (blockId: string): void => {
    renderer.refreshTableBlock(blockId);
  };

  const resizeCtx = { doc, surfaceEl, editor, getGrid, refreshTable, isReadOnly };
  const extendCtx = { doc, surfaceEl, editor, getGrid, refreshTable };
  const reorderCtx = { doc, surfaceEl, editor, getGrid, refreshTable };

  releases.push(attachTableOverlayManager(surfaceEl, trackListener));
  releases.push(attachTableCellEditing({ surfaceEl, editor, getGrid, isReadOnly, trackListener }));

  const onPointerDown = (ev: PointerEvent): void => {
    if (ev.button !== 0 || isReadOnly()) return;
    const rawTarget =
      (ev.target as Node | null)?.nodeType === 1
        ? (ev.target as HTMLElement)
        : (ev.target as Node | null)?.parentElement ?? null;
    if (!rawTarget) return;

    const boundary = rawTarget.closest('[data-ravz-table-boundary]') as HTMLElement | null;
    if (boundary && surfaceEl.contains(boundary)) {
      beginColumnResize(resizeCtx, ev, boundary);
      return;
    }

    const edgeBtn = rawTarget.closest(
      '[data-ravz-block-control="table-add-col"], [data-ravz-block-control="table-add-row"]',
    ) as HTMLElement | null;
    if (edgeBtn && surfaceEl.contains(edgeBtn)) {
      beginAxisExtend(extendCtx, ev, edgeBtn);
      return;
    }

    const colBar = rawTarget.closest('[data-ravz-table-col-bar]') as HTMLElement | null;
    if (colBar && surfaceEl.contains(colBar)) {
      beginAxisBarGesture(reorderCtx, ev, colBar, 'col');
      return;
    }

    const rowBar = rawTarget.closest('[data-ravz-table-row-bar]') as HTMLElement | null;
    if (rowBar && surfaceEl.contains(rowBar)) {
      beginAxisBarGesture(reorderCtx, ev, rowBar, 'row');
      return;
    }

    clearTableAxisSelection(surfaceEl);
  };

  const onDblClick = (ev: MouseEvent): void => {
    const rawTarget =
      (ev.target as Node | null)?.nodeType === 1
        ? (ev.target as HTMLElement)
        : (ev.target as Node | null)?.parentElement ?? null;
    const boundary = rawTarget?.closest('[data-ravz-table-boundary]') as HTMLElement | null;
    if (boundary && surfaceEl.contains(boundary)) {
      handleBoundaryDoubleClick(resizeCtx, boundary);
    }
  };

  const onKeyDown = (ev: KeyboardEvent): void => {
    const rawTarget = ev.target as HTMLElement | null;
    if (!rawTarget || typeof rawTarget.closest !== 'function') return;
    const boundary = rawTarget.closest('[data-ravz-table-boundary]') as HTMLElement | null;
    if (boundary && surfaceEl.contains(boundary)) {
      handleBoundaryKeyDown(resizeCtx, ev, boundary);
    }
  };

  const onAxisClear = (): void => {
    clearTableAxisSelection(surfaceEl);
  };

  surfaceEl.addEventListener('pointerdown', onPointerDown);
  const relPd = trackListener?.('table:pointerdown') ?? (() => {});
  surfaceEl.addEventListener('dblclick', onDblClick);
  const relDbl = trackListener?.('table:dblclick') ?? (() => {});
  surfaceEl.addEventListener('keydown', onKeyDown);
  const relKd = trackListener?.('table:boundary-keydown') ?? (() => {});
  doc.addEventListener('ravz:table-axis-clear', onAxisClear);
  const relClear = trackListener?.('table:axis-clear') ?? (() => {});

  releases.push(
    () => { surfaceEl.removeEventListener('pointerdown', onPointerDown); relPd(); },
    () => { surfaceEl.removeEventListener('dblclick', onDblClick); relDbl(); },
    () => { surfaceEl.removeEventListener('keydown', onKeyDown); relKd(); },
    () => { doc.removeEventListener('ravz:table-axis-clear', onAxisClear); relClear(); },
  );

  return () => {
    for (const r of releases) r();
    releases.length = 0;
  };
}
