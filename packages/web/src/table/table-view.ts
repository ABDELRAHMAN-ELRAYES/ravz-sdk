/**
 * Table Block DOM View (`@ravz/web/src/table/table-view.ts`).
 *
 * Projects a `core.table` render mirror into DOM:
 *
 * ```text
 * div[data-ravz-block-kind=core.table]
 *  ├ div[data-ravz-table-scroll]              owns horizontal scroll
 *  │  ├ table[data-ravz-table-inner]          cells hold inputs only
 *  │  └ div[data-ravz-table-overlay]          column bars, row bars, boundary resize zones, drop line
 *  └ div[data-ravz-table-edge-controls]       add-row / add-col rails (outside the scroller so they never add overflow)
 * ```
 *
 * Overlay pieces are created here and positioned by `table-overlay.ts` from live geometry.
 * The DOM is a projection: every committed change round-trips through the engine.
 */

import type { RenderBlockMirror } from '@ravz/core';
import { DOM_CONTRACT_ATTRIBUTES } from '../contract/attributes';
import { applyStoredCellFormats } from './cell-editing';

interface WireTableGridCell {
  readonly slotIndex: number;
  readonly text: string;
  readonly pos?: { readonly rowIndex?: number; readonly colIndex?: number; readonly isHeaderRow?: boolean };
}

interface WireTableGridRow {
  readonly rowIndex: number;
  readonly isHeaderRow: boolean;
  readonly cells: readonly WireTableGridCell[];
}

interface WireTableGrid {
  readonly rowCount: number;
  readonly colCount: number;
  readonly hasHeaderRow: boolean;
  readonly rows: readonly WireTableGridRow[];
  readonly columnWidths?: readonly number[];
  readonly columnAlignments?: readonly string[];
  readonly columnValignments?: readonly string[];
  readonly columnColors?: readonly string[];
  readonly rowColors?: readonly string[];
}

/** Unsized tables with more columns than this get a minimum width so columns stay readable. */
export const TABLE_AUTO_FIT_MAX_COLS = 4;
/** Minimum per-column width used for unsized tables above `TABLE_AUTO_FIT_MAX_COLS`. */
export const TABLE_UNSIZED_MIN_COL_PX = 160;
/** Minimum explicit width (px) honored from `column_widths`. */
const MIN_HONORED_WIDTH_PX = 60;

/** Minimum inline size for an unsized table with `colCount` columns, or `null` when it should fit. */
export function unsizedTableMinWidth(colCount: number): number | null {
  return colCount > TABLE_AUTO_FIT_MAX_COLS ? colCount * TABLE_UNSIZED_MIN_COL_PX : null;
}

function parseAxisColor(raw: string | undefined): { text?: string; bg?: string } {
  if (!raw) return {};
  let text: string | undefined;
  let bg: string | undefined;
  for (const part of raw.split('|')) {
    if (part.startsWith('text:')) text = part.slice(5);
    else if (part.startsWith('bg:')) bg = part.slice(3);
  }
  return { ...(text ? { text } : {}), ...(bg ? { bg } : {}) };
}

/** Adjusts a table cell `<textarea>` height to fit wrapped text without unnecessary writes. */
export function syncTextareaHeight(ta: HTMLTextAreaElement): void {
  ta.style.height = 'auto';
  const next = ta.scrollHeight;
  if (next > 0) {
    ta.style.height = `${next}px`;
  }
}

/** Auto-sizes all `<textarea data-ravz-table-cell="true">` elements inside a table block. */
export function syncTableCellHeights(tableBlockEl: HTMLElement): void {
  const areas = tableBlockEl.querySelectorAll<HTMLTextAreaElement>('textarea[data-ravz-table-cell="true"]');
  for (const ta of areas) {
    ta.style.height = 'auto';
  }
  const heights: number[] = [];
  for (const ta of areas) {
    heights.push(ta.scrollHeight);
  }
  for (let i = 0; i < areas.length; i++) {
    if (heights[i]! > 0) areas[i]!.style.height = `${heights[i]}px`;
  }
}

/**
 * Reads live cell text values directly from the DOM so unsaved edits in a focused cell are never
 * lost when a pointer gesture (resize, extend, reorder) commits before `blur`/`focusout` fires.
 */
export function readLiveRowsFromDom(
  tableBlockEl: HTMLElement,
  fallbackRows: readonly (readonly string[])[],
): string[][] {
  const rows = fallbackRows.map((r) => [...r]);
  const cells = tableBlockEl.querySelectorAll<HTMLInputElement | HTMLTextAreaElement>('[data-ravz-table-cell="true"]');
  for (const cell of cells) {
    const r = Number(cell.getAttribute('data-ravz-table-row') ?? '-1');
    const c = Number(cell.getAttribute('data-ravz-table-col') ?? '-1');
    if (r >= 0 && r < rows.length && c >= 0 && c < rows[r]!.length) {
      rows[r]![c] = cell.value;
    }
  }
  return rows;
}

/** Builds one editable (or read-only) auto-wrapping cell. */
export function createTableCell(
  doc: Document,
  tag: 'td' | 'th',
  blockId: string,
  rowIndex: number,
  colIndex: number,
  text: string,
  editable: boolean,
): HTMLTableCellElement {
  const td = doc.createElement(tag);
  const ta = doc.createElement('textarea');
  ta.rows = 1;
  ta.setAttribute('data-ravz-table-cell', 'true');
  ta.setAttribute('data-ravz-table-block-id', blockId);
  ta.setAttribute('data-ravz-table-row', String(rowIndex));
  ta.setAttribute('data-ravz-table-col', String(colIndex));
  ta.readOnly = !editable;
  ta.setAttribute('aria-label', `Row ${rowIndex + 1}, Column ${colIndex + 1}`);
  ta.value = text;
  td.appendChild(ta);
  return td;
}

function createOverlay(doc: Document, colCount: number, rowCount: number): HTMLElement {
  const overlay = doc.createElement('div');
  overlay.setAttribute('data-ravz-table-overlay', 'true');

  for (let ci = 0; ci < colCount; ci++) {
    const bar = doc.createElement('button');
    bar.type = 'button';
    bar.tabIndex = -1;
    bar.setAttribute('data-ravz-table-col-bar', String(ci));
    bar.setAttribute('aria-label', `Column ${ci + 1} options`);
    bar.setAttribute('title', 'Click for options · Drag to move');
    bar.textContent = '···';
    overlay.appendChild(bar);
  }
  for (let ri = 0; ri < rowCount; ri++) {
    const bar = doc.createElement('button');
    bar.type = 'button';
    bar.tabIndex = -1;
    bar.setAttribute('data-ravz-table-row-bar', String(ri));
    bar.setAttribute('aria-label', `Row ${ri + 1} options`);
    bar.setAttribute('title', 'Click for options · Drag to move');
    bar.textContent = '⋮';
    overlay.appendChild(bar);
  }
  for (let ci = 0; ci < colCount; ci++) {
    const boundary = doc.createElement('div');
    boundary.setAttribute('data-ravz-table-boundary', String(ci));
    boundary.setAttribute('role', 'separator');
    boundary.setAttribute('aria-orientation', 'vertical');
    boundary.setAttribute('aria-label', `Resize column ${ci + 1}`);
    boundary.tabIndex = 0;
    overlay.appendChild(boundary);
  }
  const drop = doc.createElement('div');
  drop.setAttribute('data-ravz-table-drop-line', 'true');
  drop.setAttribute('aria-hidden', 'true');
  overlay.appendChild(drop);
  return overlay;
}

function createEdgeRails(doc: Document): HTMLElement {
  const cap = doc.createElement('div');
  cap.setAttribute('data-ravz-table-edge-controls', 'true');
  cap.setAttribute(DOM_CONTRACT_ATTRIBUTES.island, 'core.table.controls');

  const addColBtn = doc.createElement('button');
  addColBtn.type = 'button';
  addColBtn.tabIndex = -1;
  addColBtn.setAttribute('data-ravz-block-control', 'table-add-col');
  addColBtn.setAttribute('aria-label', 'Add column');
  addColBtn.setAttribute('title', 'Click to add a column · Drag to add or remove columns');
  addColBtn.textContent = '+';
  cap.appendChild(addColBtn);

  const addRowBtn = doc.createElement('button');
  addRowBtn.type = 'button';
  addRowBtn.tabIndex = -1;
  addRowBtn.setAttribute('data-ravz-block-control', 'table-add-row');
  addRowBtn.setAttribute('aria-label', 'Add row');
  addRowBtn.setAttribute('title', 'Click to add a row · Drag to add or remove rows');
  addRowBtn.textContent = '+';
  cap.appendChild(addRowBtn);
  return cap;
}

/**
 * Re-renders a table block in place. Preserves the focused cell (row/col) across re-renders.
 */
export function renderTableBlock(doc: Document, el: HTMLElement, node: RenderBlockMirror): void {
  el.contentEditable = 'false';
  const grid = node.tableGrid as WireTableGrid | null | undefined;
  const blockId = String(node.id);

  const activeEl = doc.activeElement as HTMLElement | null;
  let activeCellKey: string | null = null;
  if (activeEl && el.contains(activeEl) && activeEl.hasAttribute('data-ravz-table-cell')) {
    activeCellKey = `${activeEl.getAttribute('data-ravz-table-row')}:${activeEl.getAttribute('data-ravz-table-col')}`;
  }

  while (el.firstChild) el.removeChild(el.firstChild);
  if (!grid || !Array.isArray(grid.rows) || grid.rows.length === 0) return;

  const isEditable = node.editable !== false;
  const headRows = grid.rows.filter((r) => r.isHeaderRow);
  const bodyRows = grid.rows.filter((r) => !r.isHeaderRow);

  const scrollWrap = doc.createElement('div');
  scrollWrap.setAttribute('data-ravz-table-scroll', 'true');
  scrollWrap.setAttribute(DOM_CONTRACT_ATTRIBUTES.island, 'core.table.grid');
  const tableEl = doc.createElement('table');
  tableEl.setAttribute('data-ravz-table-inner', 'true');

  const hasExplicitWidths =
    Array.isArray(grid.columnWidths) && grid.columnWidths.some((w) => typeof w === 'number' && w >= MIN_HONORED_WIDTH_PX);
  if (hasExplicitWidths) {
    tableEl.setAttribute('data-ravz-table-sized', 'true');
    let totalW = 0;
    for (let ci = 0; ci < grid.colCount; ci++) {
      const w = grid.columnWidths?.[ci];
      totalW += typeof w === 'number' && w >= MIN_HONORED_WIDTH_PX ? w : TABLE_UNSIZED_MIN_COL_PX;
    }
    tableEl.style.inlineSize = `${Math.round(totalW)}px`;
  } else {
    const minW = unsizedTableMinWidth(grid.colCount);
    if (minW !== null) tableEl.style.minInlineSize = `${minW}px`;
  }

  const colgroup = doc.createElement('colgroup');
  for (let ci = 0; ci < grid.colCount; ci++) {
    const colEl = doc.createElement('col');
    const w = grid.columnWidths?.[ci];
    if (typeof w === 'number' && w >= MIN_HONORED_WIDTH_PX) colEl.style.width = `${w}px`;
    colgroup.appendChild(colEl);
  }
  tableEl.appendChild(colgroup);

  const buildRow = (row: WireTableGridRow): HTMLTableRowElement => {
    const tr = doc.createElement('tr');
    tr.setAttribute('data-ravz-table-row-index', String(row.rowIndex));
    const rowColor = parseAxisColor(grid.rowColors?.[row.rowIndex]);
    for (const cell of row.cells) {
      const colIdx = cell.pos?.colIndex ?? cell.slotIndex;
      const td = createTableCell(doc, row.isHeaderRow ? 'th' : 'td', blockId, row.rowIndex, colIdx, cell.text ?? '', isEditable);
      td.setAttribute('data-ravz-table-col-index', String(colIdx));
      const colColor = parseAxisColor(grid.columnColors?.[colIdx]);
      const align = grid.columnAlignments?.[colIdx];
      const valign = grid.columnValignments?.[colIdx];
      if (align) td.setAttribute('data-ravz-align', align);
      if (valign) td.setAttribute('data-ravz-valign', valign);
      const effTextColor = colColor.text ?? rowColor.text;
      const effBgColor = colColor.bg ?? rowColor.bg;
      if (effTextColor) td.setAttribute('data-ravz-cell-color', effTextColor);
      if (effBgColor) td.setAttribute('data-ravz-cell-bg', effBgColor);
      applyStoredCellFormats(td, blockId, row.rowIndex, colIdx);
      tr.appendChild(td);
    }
    return tr;
  };

  if (headRows.length > 0) {
    const thead = doc.createElement('thead');
    for (const r of headRows) thead.appendChild(buildRow(r));
    tableEl.appendChild(thead);
  }
  const tbody = doc.createElement('tbody');
  for (const r of bodyRows) tbody.appendChild(buildRow(r));
  tableEl.appendChild(tbody);
  scrollWrap.appendChild(tableEl);

  if (isEditable) scrollWrap.appendChild(createOverlay(doc, grid.colCount, grid.rows.length));
  el.appendChild(scrollWrap);
  if (isEditable) el.appendChild(createEdgeRails(doc));
  syncTableCellHeights(el);

  if (activeCellKey) {
    const [rStr, cStr] = activeCellKey.split(':');
    const target = el.querySelector(
      `[data-ravz-table-cell="true"][data-ravz-table-row="${rStr}"][data-ravz-table-col="${cStr}"]`,
    ) as HTMLElement | null;
    target?.focus();
  }
}
