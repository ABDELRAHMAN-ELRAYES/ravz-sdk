/**
 * Table Cell Editing, Annotation Shortcuts & Keyboard Navigation (`@ravz/web/src/table/cell-editing.ts`).
 *
 * - Commits cell text edits on `focusout` and moves focus on `Tab` / `Shift+Tab` / `Enter`.
 * - Supports standard annotation shortcuts inside table cells (`Mod+B` bold, `Mod+I` italic,
 *   `Mod+U` underline, `Mod+Shift+S`/`X` strikethrough, `Mod+E` code, `Mod+Shift+H` highlight)
 *   and `Mod+Z` / `Mod+Shift+Z` / `Mod+Y` undo/redo.
 */

import { commands, type RavzCoreEditor } from '@ravz/core';
import { buildTablePropertiesPatch, readRows, type WireTableGridState } from './grid-model';
import { syncTextareaHeight } from './table-view';

export type CellFormatMark = 'bold' | 'italic' | 'underline' | 'strike' | 'code' | 'highlight';

const cellFormatRegistry = new Map<string, Set<CellFormatMark>>();

function cellKey(blockId: string, row: number, col: number): string {
  return `${blockId}:${row}:${col}`;
}

/** Applies any active cell-level formatting attributes to a rendered `<td>`/`<th>`. */
export function applyStoredCellFormats(
  td: HTMLElement,
  blockId: string,
  row: number,
  col: number,
): void {
  const marks = cellFormatRegistry.get(cellKey(blockId, row, col));
  if (!marks || marks.size === 0) return;
  for (const m of marks) {
    td.setAttribute(`data-ravz-cell-${m}`, 'true');
  }
}

function toggleCellMark(
  cellEl: HTMLElement,
  blockId: string,
  row: number,
  col: number,
  mark: CellFormatMark,
): void {
  const key = cellKey(blockId, row, col);
  let marks = cellFormatRegistry.get(key);
  if (!marks) {
    marks = new Set<CellFormatMark>();
    cellFormatRegistry.set(key, marks);
  }
  const td = cellEl.closest('td, th') as HTMLElement | null;
  if (marks.has(mark)) {
    marks.delete(mark);
    td?.removeAttribute(`data-ravz-cell-${mark}`);
  } else {
    marks.add(mark);
    td?.setAttribute(`data-ravz-cell-${mark}`, 'true');
  }
}

export interface CellEditingContext {
  readonly surfaceEl: HTMLElement;
  readonly editor: RavzCoreEditor;
  readonly getGrid: (blockId: string) => WireTableGridState | null;
  readonly isReadOnly: () => boolean;
  readonly trackListener?: ((label: string) => () => void) | undefined;
}

/** Attaches cell commit, formatting shortcuts, and Tab/Enter navigation listeners to `surfaceEl`. */
export function attachTableCellEditing(ctx: CellEditingContext): () => void {
  const { surfaceEl, editor, getGrid, isReadOnly } = ctx;

  const commitCell = (cellEl: HTMLElement): void => {
    if (isReadOnly()) return;
    const blockId = cellEl.getAttribute('data-ravz-table-block-id');
    const rowIdx = Number(cellEl.getAttribute('data-ravz-table-row') ?? '-1');
    const colIdx = Number(cellEl.getAttribute('data-ravz-table-col') ?? '-1');
    if (!blockId || rowIdx < 0 || colIdx < 0) return;
    const grid = getGrid(blockId);
    if (!grid || rowIdx >= grid.rows.length) return;
    const tableBlockEl = cellEl.closest('[data-ravz-block-kind="core.table"]');
    if (tableBlockEl?.querySelector('[data-ravz-table-inner="true"]')?.getAttribute('data-ravz-table-gesture') === 'active') {
      return;
    }
    const tag = cellEl.tagName.toLowerCase();
    const nextText =
      tag === 'input' || tag === 'textarea'
        ? (cellEl as HTMLInputElement | HTMLTextAreaElement).value
        : (cellEl.textContent ?? '');
    const currentRows = readRows(grid);
    if (!currentRows[rowIdx] || colIdx >= currentRows[rowIdx]!.length) return;
    if (currentRows[rowIdx]![colIdx] === nextText) return;
    currentRows[rowIdx]![colIdx] = nextText;
    editor.dispatch(
      commands.updateBlockProperties(blockId, buildTablePropertiesPatch(grid, { rows: currentRows })),
    );
  };

  const onFocusOut = (ev: FocusEvent): void => {
    const target = ev.target as HTMLElement | null;
    if (!target || typeof target.closest !== 'function') return;
    const cellEl = target.closest('[data-ravz-table-cell="true"]') as HTMLElement | null;
    if (cellEl && surfaceEl.contains(cellEl)) {
      commitCell(cellEl);
    }
  };

  const onKeyDown = (ev: KeyboardEvent): void => {
    const target = ev.target as HTMLElement | null;
    if (!target || typeof target.closest !== 'function') return;
    const cellEl = target.closest('[data-ravz-table-cell="true"]') as HTMLElement | null;
    if (!cellEl || !surfaceEl.contains(cellEl)) return;

    const mod = ev.ctrlKey || ev.metaKey;
    if (mod && !ev.altKey && !isReadOnly()) {
      const lower = ev.key.toLowerCase();
      const blockId = cellEl.getAttribute('data-ravz-table-block-id') ?? '';
      const rowIdx = Number(cellEl.getAttribute('data-ravz-table-row') ?? '-1');
      const colIdx = Number(cellEl.getAttribute('data-ravz-table-col') ?? '-1');

      if (lower === 'z') {
        ev.preventDefault();
        ev.stopPropagation();
        commitCell(cellEl);
        editor.dispatch(ev.shiftKey ? commands.redo() : commands.undo());
        return;
      }
      if (lower === 'y' && !ev.shiftKey) {
        ev.preventDefault();
        ev.stopPropagation();
        commitCell(cellEl);
        editor.dispatch(commands.redo());
        return;
      }

      let mark: CellFormatMark | null = null;
      if (!ev.shiftKey) {
        if (lower === 'b') mark = 'bold';
        else if (lower === 'i') mark = 'italic';
        else if (lower === 'u') mark = 'underline';
        else if (lower === 'e') mark = 'code';
      } else {
        if (lower === 's' || lower === 'x') mark = 'strike';
        else if (lower === 'h') mark = 'highlight';
      }

      if (mark && blockId && rowIdx >= 0 && colIdx >= 0) {
        ev.preventDefault();
        ev.stopPropagation();
        toggleCellMark(cellEl, blockId, rowIdx, colIdx, mark);
        return;
      }
    }

    if (ev.key === 'Tab' || (ev.key === 'Enter' && !ev.shiftKey)) {
      ev.preventDefault();
      commitCell(cellEl);
      const tableEl = cellEl.closest('table');
      if (!tableEl) return;
      const cells = Array.from(tableEl.querySelectorAll('[data-ravz-table-cell="true"]')) as HTMLElement[];
      const idx = cells.indexOf(cellEl);
      if (idx >= 0) {
        const nextIdx = ev.key === 'Tab' && ev.shiftKey ? idx - 1 : idx + 1;
        cells[nextIdx]?.focus();
      }
    }
  };

  const onInput = (ev: Event): void => {
    const target = ev.target as HTMLElement | null;
    if (!target || target.tagName.toLowerCase() !== 'textarea') return;
    if (target.getAttribute('data-ravz-table-cell') === 'true' && surfaceEl.contains(target)) {
      syncTextareaHeight(target as HTMLTextAreaElement);
    }
  };

  surfaceEl.addEventListener('input', onInput);
  const relIn = ctx.trackListener?.('table:cell-input') ?? (() => {});
  surfaceEl.addEventListener('focusout', onFocusOut);
  const relFo = ctx.trackListener?.('table:cell-focusout') ?? (() => {});
  surfaceEl.addEventListener('keydown', onKeyDown);
  const relKd = ctx.trackListener?.('table:cell-keydown') ?? (() => {});

  return () => {
    surfaceEl.removeEventListener('input', onInput);
    relIn();
    surfaceEl.removeEventListener('focusout', onFocusOut);
    relFo();
    surfaceEl.removeEventListener('keydown', onKeyDown);
    relKd();
  };
}
