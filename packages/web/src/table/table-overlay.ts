/**
 * Table Overlay Sync & Cached Hover Tracking (`@ravz/web/src/table/table-overlay.ts`).
 *
 * Positions full-width column tabs, full-height row tabs, full-height column resize boundaries,
 * and scrollbar-safe add-row / add-col rails from `measureTableGeometry`.
 *
 * Performance guarantees:
 * - Caches `TableGeometrySnapshot` per table so `pointermove` hover tracking does ZERO forced layout.
 * - Coalesces both hover updates and geometry syncs via `requestAnimationFrame`.
 * - Ignores `MutationObserver` & `ResizeObserver` notifications for any table currently in an active
 *   pointer gesture (`data-ravz-table-gesture="active"`), eliminating feedback loops and freezes.
 */

import { createRafScheduler } from './gesture-lock';
import { hitTestAxisRange, measureTableGeometry, type TableGeometrySnapshot } from './table-geometry';

const BAR_THICKNESS_PX = 16;
const BOUNDARY_HIT_WIDTH_PX = 8;
const RAIL_GAP_PX = 4;

const geometryCache = new WeakMap<HTMLElement, TableGeometrySnapshot>();

function isTableGestureActive(tableBlockEl: HTMLElement): boolean {
  return tableBlockEl.querySelector('[data-ravz-table-inner="true"]')?.getAttribute('data-ravz-table-gesture') === 'active';
}

/** Positions all overlay controls for a single `core.table` block from live DOM geometry. */
export function syncTableOverlayLayout(tableBlockEl: HTMLElement): TableGeometrySnapshot | null {
  const geo = measureTableGeometry(tableBlockEl);
  if (!geo) return null;
  geometryCache.set(tableBlockEl, geo);

  const overlay = tableBlockEl.querySelector('[data-ravz-table-overlay="true"]') as HTMLElement | null;
  if (overlay) {
    // Sit flush on the top table border (+1px overlap merges hairline border cleanly)
    const colBarTop = Math.max(0, Math.round(geo.tableTop - BAR_THICKNESS_PX + 1));
    const colBars = overlay.querySelectorAll<HTMLElement>('[data-ravz-table-col-bar]');
    for (const bar of colBars) {
      const idx = Number(bar.getAttribute('data-ravz-table-col-bar') ?? '-1');
      const col = geo.cols[idx];
      if (!col) continue;
      bar.style.insetInlineStart = `${Math.round(col.start)}px`;
      bar.style.inlineSize = `${Math.max(1, Math.round(col.size))}px`;
      bar.style.insetBlockStart = `${colBarTop}px`;
    }

    // Sit flush on the left table border (+1px overlap merges hairline border cleanly)
    const rowBarLeft = Math.max(0, Math.round(geo.tableLeft - BAR_THICKNESS_PX + 1));
    const rowBars = overlay.querySelectorAll<HTMLElement>('[data-ravz-table-row-bar]');
    for (const bar of rowBars) {
      const idx = Number(bar.getAttribute('data-ravz-table-row-bar') ?? '-1');
      const row = geo.rows[idx];
      if (!row) continue;
      bar.style.insetBlockStart = `${Math.round(row.start)}px`;
      bar.style.blockSize = `${Math.max(1, Math.round(row.size))}px`;
      bar.style.insetInlineStart = `${rowBarLeft}px`;
    }

    const boundaries = overlay.querySelectorAll<HTMLElement>('[data-ravz-table-boundary]');
    const lastIdx = geo.cols.length - 1;
    for (const b of boundaries) {
      const idx = Number(b.getAttribute('data-ravz-table-boundary') ?? '-1');
      const col = geo.cols[idx];
      if (!col) continue;
      const startX = idx === lastIdx ? col.end - BOUNDARY_HIT_WIDTH_PX : col.end - BOUNDARY_HIT_WIDTH_PX / 2;
      b.style.insetInlineStart = `${Math.round(startX)}px`;
      b.style.insetBlockStart = `${Math.round(geo.tableTop)}px`;
      b.style.blockSize = `${Math.max(1, Math.round(geo.tableHeight))}px`;
      b.setAttribute('aria-valuenow', String(Math.round(col.size)));
    }
  }

  // Place add-row rail BELOW [data-ravz-table-scroll] so the horizontal scrollbar is 100% grabbable
  const addRowBtn = tableBlockEl.querySelector('[data-ravz-block-control="table-add-row"]') as HTMLElement | null;
  if (addRowBtn && !addRowBtn.hasAttribute('data-dragging')) {
    addRowBtn.style.insetInlineStart = `${Math.round(geo.blockTableLeft)}px`;
    addRowBtn.style.inlineSize = `${Math.max(1, Math.round(geo.visibleTableWidth))}px`;
    addRowBtn.style.insetBlockStart = `${Math.round(geo.scrollBottomInBlock + RAIL_GAP_PX)}px`;
  }

  const addColBtn = tableBlockEl.querySelector('[data-ravz-block-control="table-add-col"]') as HTMLElement | null;
  if (addColBtn && !addColBtn.hasAttribute('data-dragging')) {
    addColBtn.style.insetBlockStart = `${Math.round(geo.blockTableTop)}px`;
    addColBtn.style.blockSize = `${Math.max(1, Math.round(geo.tableHeight))}px`;
    addColBtn.style.insetInlineStart = `${Math.round(geo.blockTableLeft + geo.visibleTableWidth + RAIL_GAP_PX)}px`;
  }

  return geo;
}

/** Updates hover indicators using cached geometry (zero per-frame full-table layout reads). */
function updateHoverBars(tableBlockEl: HTMLElement, clientX: number, clientY: number): void {
  const scrollEl = tableBlockEl.querySelector('[data-ravz-table-scroll="true"]') as HTMLElement | null;
  const overlay = tableBlockEl.querySelector('[data-ravz-table-overlay="true"]') as HTMLElement | null;
  if (!scrollEl || !overlay) return;

  const geo = geometryCache.get(tableBlockEl) ?? syncTableOverlayLayout(tableBlockEl);
  if (!geo) return;
  const sRect = scrollEl.getBoundingClientRect();
  const xInScroll = clientX - sRect.left + scrollEl.scrollLeft;
  const yInScroll = clientY - sRect.top + scrollEl.scrollTop;

  const hoverCol = hitTestAxisRange(geo.cols, xInScroll);
  const hoverRow = hitTestAxisRange(geo.rows, yInScroll);

  for (const bar of overlay.querySelectorAll<HTMLElement>('[data-ravz-table-col-bar]')) {
    const idx = Number(bar.getAttribute('data-ravz-table-col-bar') ?? '-1');
    if (idx === hoverCol) bar.setAttribute('data-hover', 'true');
    else bar.removeAttribute('data-hover');
  }
  for (const bar of overlay.querySelectorAll<HTMLElement>('[data-ravz-table-row-bar]')) {
    const idx = Number(bar.getAttribute('data-ravz-table-row-bar') ?? '-1');
    if (idx === hoverRow) bar.setAttribute('data-hover', 'true');
    else bar.removeAttribute('data-hover');
  }
}

function clearHoverBars(tableBlockEl: HTMLElement): void {
  for (const el of tableBlockEl.querySelectorAll<HTMLElement>('[data-hover="true"]')) {
    el.removeAttribute('data-hover');
  }
}

/**
 * Attaches automatic overlay synchronization and rAF-coalesced hover tracking across all
 * `core.table` blocks inside `surfaceEl`. Returns a cleanup function.
 */
export function attachTableOverlayManager(
  surfaceEl: HTMLElement,
  trackListener?: ((label: string) => () => void) | undefined,
): () => void {
  const syncScheduler = createRafScheduler();
  const hoverScheduler = createRafScheduler();
  const dirtyTables = new Set<HTMLElement>();
  let lastHoveredTable: HTMLElement | null = null;

  const syncAll = (): void => {
    for (const el of surfaceEl.querySelectorAll<HTMLElement>('[data-ravz-block-kind="core.table"]')) {
      if (!isTableGestureActive(el)) syncTableOverlayLayout(el);
    }
  };

  const scheduleSync = (el?: HTMLElement): void => {
    if (el) {
      if (isTableGestureActive(el)) return;
      dirtyTables.add(el);
    }
    syncScheduler.schedule(() => {
      if (dirtyTables.size === 0) {
        syncAll();
      } else {
        for (const t of dirtyTables) {
          if (t.isConnected && !isTableGestureActive(t)) syncTableOverlayLayout(t);
        }
        dirtyTables.clear();
      }
    });
  };

  const ro =
    typeof ResizeObserver !== 'undefined'
      ? new ResizeObserver(() => scheduleSync())
      : null;
  ro?.observe(surfaceEl);

  const mo =
    typeof MutationObserver !== 'undefined'
      ? new MutationObserver((records) => {
          let sawTable = false;
          for (const r of records) {
            const target = r.target as HTMLElement | null;
            const tableEl = target?.closest?.('[data-ravz-block-kind="core.table"]') as HTMLElement | null;
            if (tableEl) {
              if (!isTableGestureActive(tableEl)) {
                dirtyTables.add(tableEl);
                sawTable = true;
              }
            } else if (r.addedNodes.length > 0) {
              for (const n of r.addedNodes) {
                if (n.nodeType === 1 && (n as HTMLElement).getAttribute?.('data-ravz-block-kind') === 'core.table') {
                  dirtyTables.add(n as HTMLElement);
                  sawTable = true;
                }
              }
            }
          }
          if (sawTable) scheduleSync();
        })
      : null;
  mo?.observe(surfaceEl, { childList: true, subtree: true });

  const onScroll = (ev: Event): void => {
    const t = ev.target as HTMLElement | null;
    const tableEl = t?.closest?.('[data-ravz-block-kind="core.table"]') as HTMLElement | null;
    if (tableEl && !isTableGestureActive(tableEl)) scheduleSync(tableEl);
  };

  const onPointerMove = (ev: PointerEvent): void => {
    const x = ev.clientX;
    const y = ev.clientY;
    const target =
      (ev.target as Node | null)?.nodeType === 1
        ? (ev.target as HTMLElement)
        : (ev.target as Node | null)?.parentElement ?? null;
    const tableEl = target?.closest?.('[data-ravz-block-kind="core.table"]') as HTMLElement | null;
    hoverScheduler.schedule(() => {
      if (lastHoveredTable && lastHoveredTable !== tableEl) {
        clearHoverBars(lastHoveredTable);
      }
      lastHoveredTable = tableEl;
      if (!tableEl || isTableGestureActive(tableEl)) return;
      updateHoverBars(tableEl, x, y);
    });
  };

  const onPointerLeave = (): void => {
    hoverScheduler.cancel();
    if (lastHoveredTable) {
      clearHoverBars(lastHoveredTable);
      lastHoveredTable = null;
    }
  };

  surfaceEl.addEventListener('scroll', onScroll, true);
  const relScroll = trackListener?.('table:overlay-scroll') ?? (() => {});
  surfaceEl.addEventListener('pointermove', onPointerMove);
  const relMove = trackListener?.('table:overlay-pointermove') ?? (() => {});
  surfaceEl.addEventListener('pointerleave', onPointerLeave);
  const relLeave = trackListener?.('table:overlay-pointerleave') ?? (() => {});

  scheduleSync();

  return () => {
    syncScheduler.cancel();
    hoverScheduler.cancel();
    ro?.disconnect();
    mo?.disconnect();
    surfaceEl.removeEventListener('scroll', onScroll, true);
    relScroll();
    surfaceEl.removeEventListener('pointermove', onPointerMove);
    relMove();
    surfaceEl.removeEventListener('pointerleave', onPointerLeave);
    relLeave();
  };
}
