/**
 * Table Overlay Geometry Measurement (`@ravz/web/src/table/table-geometry.ts`).
 *
 * Pure rect-to-range computation plus live DOM measurement relative to `[data-ravz-table-scroll]`
 * and `[data-ravz-block-kind="core.table"]`. Separates read math from DOM writes so overlay
 * positioning never causes layout thrashing.
 */

export interface AxisRange {
  readonly index: number;
  readonly start: number;
  readonly size: number;
  readonly end: number;
}

export interface RectLike {
  readonly left: number;
  readonly top: number;
  readonly width: number;
  readonly height: number;
  readonly right?: number | undefined;
  readonly bottom?: number | undefined;
}

export interface TableGeometrySnapshot {
  /** Inner `<table>` origin relative to `[data-ravz-table-scroll]` content box (scroll-adjusted). */
  readonly tableLeft: number;
  readonly tableTop: number;
  readonly tableWidth: number;
  readonly tableHeight: number;
  /** Inner `<table>` origin relative to `[data-ravz-block-kind="core.table"]` for edge rails. */
  readonly blockTableLeft: number;
  readonly blockTableTop: number;
  readonly visibleTableWidth: number;
  /** Bottom of `[data-ravz-table-scroll]` relative to block top so add-row rail never covers scrollbar. */
  readonly scrollBottomInBlock: number;
  readonly cols: readonly AxisRange[];
  readonly rows: readonly AxisRange[];
}

/**
 * Pure geometry computation from measured DOM rects (unit-testable without a browser).
 */
export function computeTableGeometryFromRects(input: {
  readonly blockRect: RectLike;
  readonly scrollRect: RectLike;
  readonly scrollLeft: number;
  readonly scrollTop: number;
  readonly tableRect: RectLike;
  readonly firstRowCellRects: readonly RectLike[];
  readonly rowRects: readonly RectLike[];
}): TableGeometrySnapshot {
  const { blockRect, scrollRect, scrollLeft, scrollTop, tableRect, firstRowCellRects, rowRects } = input;
  const originX = scrollRect.left - scrollLeft;
  const originY = scrollRect.top - scrollTop;

  const tableLeft = tableRect.left - originX;
  const tableTop = tableRect.top - originY;
  const tableWidth = tableRect.width;
  const tableHeight = tableRect.height;

  const cols: AxisRange[] = firstRowCellRects.map((r, index) => {
    const start = r.left - originX;
    return { index, start, size: r.width, end: start + r.width };
  });

  const rows: AxisRange[] = rowRects.map((r, index) => {
    const start = r.top - originY;
    return { index, start, size: r.height, end: start + r.height };
  });

  const blockTableLeft = Math.max(0, tableRect.left - blockRect.left);
  const blockTableTop = Math.max(0, tableRect.top - blockRect.top);
  const visibleTableWidth = Math.min(tableWidth, Math.max(0, blockRect.width - blockTableLeft));
  const scrollBottomInBlock = Math.max(
    blockTableTop + tableHeight,
    scrollRect.top + scrollRect.height - blockRect.top,
  );

  return {
    tableLeft,
    tableTop,
    tableWidth,
    tableHeight,
    blockTableLeft,
    blockTableTop,
    visibleTableWidth,
    scrollBottomInBlock,
    cols,
    rows,
  };
}

/** Measures live geometry of a rendered `core.table` block element. */
export function measureTableGeometry(tableBlockEl: HTMLElement): TableGeometrySnapshot | null {
  const scrollEl = tableBlockEl.querySelector('[data-ravz-table-scroll="true"]') as HTMLElement | null;
  const tableEl = scrollEl?.querySelector('[data-ravz-table-inner="true"]') as HTMLTableElement | null;
  if (!scrollEl || !tableEl) return null;

  const rowEls = Array.from(tableEl.querySelectorAll('tr[data-ravz-table-row-index]')) as HTMLElement[];
  if (rowEls.length === 0) return null;
  const firstRowCells = Array.from(rowEls[0]!.children).filter(
    (c): c is HTMLElement => c.tagName === 'TD' || c.tagName === 'TH',
  );
  if (firstRowCells.length === 0) return null;

  return computeTableGeometryFromRects({
    blockRect: tableBlockEl.getBoundingClientRect(),
    scrollRect: scrollEl.getBoundingClientRect(),
    scrollLeft: scrollEl.scrollLeft,
    scrollTop: scrollEl.scrollTop,
    tableRect: tableEl.getBoundingClientRect(),
    firstRowCellRects: firstRowCells.map((c) => c.getBoundingClientRect()),
    rowRects: rowEls.map((r) => r.getBoundingClientRect()),
  });
}

/** Finds which column/row index a client-space point falls into (or `-1` if outside). */
export function hitTestAxisRange(ranges: readonly AxisRange[], coordInScroll: number): number {
  for (const r of ranges) {
    if (coordInScroll >= r.start && coordInScroll <= r.end) return r.index;
  }
  return -1;
}

/** Measures the insertion index (`0..ranges.length-1`) for reordering along an axis. */
export function computeReorderTargetIndex(ranges: readonly AxisRange[], coordInScroll: number): {
  readonly targetIndex: number;
  readonly linePos: number;
} {
  if (ranges.length === 0) return { targetIndex: 0, linePos: 0 };
  for (let i = 0; i < ranges.length; i++) {
    const r = ranges[i]!;
    const mid = r.start + r.size / 2;
    if (coordInScroll < mid) {
      return { targetIndex: i, linePos: r.start };
    }
  }
  const last = ranges[ranges.length - 1]!;
  return { targetIndex: ranges.length - 1, linePos: last.end };
}
