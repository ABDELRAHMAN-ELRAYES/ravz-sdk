/**
 * Pure Table Grid Model (`@ravz/web/src/table/grid-model.ts`).
 *
 * DOM-free, deterministic transforms over the wire table grid. Every interactive table gesture
 * (resize, pull-to-add, push-to-remove, reorder) computes its single engine commit through these
 * functions so the behavior is unit-testable without a browser.
 */

/** Wire table grid as exposed by the renderer mirror (`tableGrid`). */
export interface WireTableGridState {
  readonly rowCount: number;
  readonly colCount: number;
  readonly hasHeaderRow: boolean;
  readonly rows: readonly { readonly cells?: readonly { readonly text?: string }[] }[];
  readonly columnWidths?: readonly number[];
  readonly columnAlignments?: readonly string[];
  readonly columnValignments?: readonly string[];
  readonly columnColors?: readonly string[];
  readonly rowColors?: readonly string[];
}

/** Engine-level table property overrides. */
export interface TablePropertyOverrides {
  readonly columns?: number | undefined;
  readonly has_header_row?: boolean | undefined;
  readonly rows?: string[][] | undefined;
  readonly column_widths?: number[] | undefined;
  readonly column_alignments?: string[] | undefined;
  readonly column_valignments?: string[] | undefined;
  readonly column_colors?: string[] | undefined;
  readonly row_colors?: string[] | undefined;
}

export const TABLE_MIN_ROWS = 1;
export const TABLE_MAX_ROWS = 512;
export const TABLE_MIN_COLS = 1;
export const TABLE_MAX_COLS = 32;
export const TABLE_MIN_COL_WIDTH_PX = 64;
export const TABLE_MAX_COL_WIDTH_PX = 1200;
export const TABLE_DEFAULT_COL_WIDTH_PX = 180;

/** Reads the grid cell texts as a mutable matrix. */
export function readRows(grid: WireTableGridState): string[][] {
  return grid.rows.map((r) => (r.cells ?? []).map((c) => String(c.text ?? '')));
}

/** Column count, tolerant of missing `colCount`. */
export function readColCount(grid: WireTableGridState): number {
  const n = Number(grid.colCount ?? grid.rows[0]?.cells?.length ?? 1);
  return Number.isFinite(n) && n > 0 ? n : 1;
}

/** Builds a complete, axis-aligned `updateBlockProperties` patch. */
export function buildTablePropertiesPatch(
  grid: WireTableGridState,
  overrides: TablePropertyOverrides,
): Record<string, unknown> {
  const rows = overrides.rows ?? readRows(grid);
  const columns = overrides.columns ?? readColCount(grid);
  const patch: Record<string, unknown> = {
    columns,
    has_header_row: overrides.has_header_row ?? grid.hasHeaderRow === true,
    rows,
  };
  const cw = overrides.column_widths ?? (grid.columnWidths ? [...grid.columnWidths] : undefined);
  if (cw && cw.length === columns) patch.column_widths = cw;
  const ca = overrides.column_alignments ?? (grid.columnAlignments ? [...grid.columnAlignments] : undefined);
  if (ca && ca.length === columns) patch.column_alignments = ca;
  const cv = overrides.column_valignments ?? (grid.columnValignments ? [...grid.columnValignments] : undefined);
  if (cv && cv.length === columns) patch.column_valignments = cv;
  const cc = overrides.column_colors ?? (grid.columnColors ? [...grid.columnColors] : undefined);
  if (cc && cc.length === columns) patch.column_colors = cc;
  const rc = overrides.row_colors ?? (grid.rowColors ? [...grid.rowColors] : undefined);
  if (rc && rc.length === rows.length) patch.row_colors = rc;
  return patch;
}

/** Truncates or pads an optional per-axis array; returns `undefined` when the array is absent. */
export function resizeAxisArray<T>(arr: readonly T[] | undefined, nextLen: number, fill: T): T[] | undefined {
  if (!arr || arr.length === 0) return undefined;
  const out = arr.slice(0, nextLen);
  while (out.length < nextLen) out.push(fill);
  return out;
}

function isRowEmpty(row: readonly string[] | undefined): boolean {
  return !row || row.every((v) => v.trim() === '');
}

/**
 * Number of trailing rows that may be removed without discarding text.
 * Never removes below `TABLE_MIN_ROWS` and never removes the header row when one is set.
 */
export function maxRemovableTrailingRows(grid: WireTableGridState): number {
  const rows = readRows(grid);
  const floor = Math.max(TABLE_MIN_ROWS, grid.hasHeaderRow ? 2 : 1);
  let n = 0;
  for (let i = rows.length - 1; i >= floor; i--) {
    if (!isRowEmpty(rows[i])) break;
    n++;
  }
  // Allow shrinking down to the floor only when the floor row itself is not needed for content.
  return Math.min(n, Math.max(0, rows.length - floor));
}

/** Number of trailing columns that may be removed without discarding text. */
export function maxRemovableTrailingCols(grid: WireTableGridState): number {
  const rows = readRows(grid);
  const cols = readColCount(grid);
  let n = 0;
  for (let c = cols - 1; c >= TABLE_MIN_COLS; c--) {
    const hasText = rows.some((r) => (r[c] ?? '').trim() !== '');
    if (hasText) break;
    n++;
  }
  return Math.min(n, cols - TABLE_MIN_COLS);
}

/** Clamps a requested row delta to the engine limits and the content-protection floor. */
export function clampRowDelta(grid: WireTableGridState, requested: number): number {
  const rowCount = grid.rows.length;
  if (requested >= 0) return Math.min(requested, TABLE_MAX_ROWS - rowCount);
  return -Math.min(-requested, maxRemovableTrailingRows(grid));
}

/** Clamps a requested column delta to the engine limits and the content-protection floor. */
export function clampColDelta(grid: WireTableGridState, requested: number): number {
  const cols = readColCount(grid);
  if (requested >= 0) return Math.min(requested, TABLE_MAX_COLS - cols);
  return -Math.min(-requested, maxRemovableTrailingCols(grid));
}

/** Patch adding (`delta > 0`) or removing trailing (`delta < 0`) rows. `null` when nothing changes. */
export function applyRowDelta(grid: WireTableGridState, requested: number): Record<string, unknown> | null {
  const delta = clampRowDelta(grid, requested);
  if (delta === 0) return null;
  const rows = readRows(grid);
  const cols = readColCount(grid);
  const nextCount = rows.length + delta;
  const nextRows = rows.slice(0, nextCount);
  while (nextRows.length < nextCount) nextRows.push(Array.from({ length: cols }, () => ''));
  const rc = resizeAxisArray(grid.rowColors, nextCount, '');
  return buildTablePropertiesPatch(grid, { rows: nextRows, ...(rc ? { row_colors: rc } : {}) });
}

/** Patch adding (`delta > 0`) or removing trailing (`delta < 0`) columns. `null` when nothing changes. */
export function applyColDelta(grid: WireTableGridState, requested: number): Record<string, unknown> | null {
  const delta = clampColDelta(grid, requested);
  if (delta === 0) return null;
  const rows = readRows(grid);
  const cols = readColCount(grid);
  const nextCols = cols + delta;
  const nextRows = rows.map((r) => {
    const copy = r.slice(0, nextCols);
    while (copy.length < nextCols) copy.push('');
    return copy;
  });
  const cw = resizeAxisArray(grid.columnWidths, nextCols, TABLE_DEFAULT_COL_WIDTH_PX);
  const ca = resizeAxisArray(grid.columnAlignments, nextCols, 'left');
  const cv = resizeAxisArray(grid.columnValignments, nextCols, 'top');
  const cc = resizeAxisArray(grid.columnColors, nextCols, '');
  return buildTablePropertiesPatch(grid, {
    columns: nextCols,
    rows: nextRows,
    ...(cw ? { column_widths: cw } : {}),
    ...(ca ? { column_alignments: ca } : {}),
    ...(cv ? { column_valignments: cv } : {}),
    ...(cc ? { column_colors: cc } : {}),
  });
}

function moveItem<T>(arr: readonly T[], from: number, to: number): T[] {
  const copy = [...arr];
  const [item] = copy.splice(from, 1);
  copy.splice(to, 0, item as T);
  return copy;
}

function moveAligned<T>(arr: readonly T[] | undefined, len: number, from: number, to: number): T[] | undefined {
  return arr && arr.length === len ? moveItem(arr, from, to) : undefined;
}

/** Patch moving column `from` to index `to` (all per-column arrays stay aligned). */
export function moveColumn(grid: WireTableGridState, from: number, to: number): Record<string, unknown> | null {
  const cols = readColCount(grid);
  if (from === to || from < 0 || to < 0 || from >= cols || to >= cols) return null;
  const rows = readRows(grid).map((r) => moveItem(r, from, to));
  const cw = moveAligned(grid.columnWidths, cols, from, to);
  const ca = moveAligned(grid.columnAlignments, cols, from, to);
  const cv = moveAligned(grid.columnValignments, cols, from, to);
  const cc = moveAligned(grid.columnColors, cols, from, to);
  return buildTablePropertiesPatch(grid, {
    rows,
    ...(cw ? { column_widths: cw } : {}),
    ...(ca ? { column_alignments: ca } : {}),
    ...(cv ? { column_valignments: cv } : {}),
    ...(cc ? { column_colors: cc } : {}),
  });
}

/** Patch moving row `from` to index `to` (row colors stay aligned). */
export function moveRow(grid: WireTableGridState, from: number, to: number): Record<string, unknown> | null {
  const rowsIn = readRows(grid);
  const n = rowsIn.length;
  if (from === to || from < 0 || to < 0 || from >= n || to >= n) return null;
  const rows = moveItem(rowsIn, from, to);
  const rc = moveAligned(grid.rowColors, n, from, to);
  return buildTablePropertiesPatch(grid, { rows, ...(rc ? { row_colors: rc } : {}) });
}

/** Clamps a column width to the supported range. */
export function clampColumnWidth(px: number): number {
  if (!Number.isFinite(px)) return TABLE_DEFAULT_COL_WIDTH_PX;
  return Math.max(TABLE_MIN_COL_WIDTH_PX, Math.min(TABLE_MAX_COL_WIDTH_PX, Math.round(px)));
}

/** Returns new widths with column `index` resized to `px`. */
export function withColumnWidth(widths: readonly number[], index: number, px: number): number[] {
  const next = [...widths];
  if (index >= 0 && index < next.length) next[index] = clampColumnWidth(px);
  return next;
}

/**
 * Resizes column `index` by `dx` while the right neighbor absorbs the change so the total width
 * stays constant. Falls back to a plain resize for the last column.
 */
export function withCompensatedWidths(widths: readonly number[], index: number, dx: number): number[] {
  const next = [...widths];
  const neighbor = index + 1;
  if (index < 0 || index >= next.length) return next;
  if (neighbor >= next.length) return withColumnWidth(next, index, next[index]! + dx);
  const total = next[index]! + next[neighbor]!;
  let left = clampColumnWidth(next[index]! + dx);
  let right = total - left;
  if (right < TABLE_MIN_COL_WIDTH_PX) {
    right = TABLE_MIN_COL_WIDTH_PX;
    left = total - right;
  }
  next[index] = left;
  next[neighbor] = right;
  return next;
}

/** Converts a signed pointer travel into whole steps (truncates toward zero). */
export function travelToSteps(travelPx: number, stepPx: number): number {
  if (stepPx <= 0 || !Number.isFinite(travelPx)) return 0;
  const raw = travelPx / stepPx;
  return raw >= 0 ? Math.floor(raw + 0.35) : Math.ceil(raw - 0.35);
}
