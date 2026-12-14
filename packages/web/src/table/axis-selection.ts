/**
 * Table Axis Selection & Live Menu Dispatch (`@ravz/web/src/table/axis-selection.ts`).
 *
 * Highlights every cell in a selected column or row (`data-ravz-axis-selected="true"`), marks the
 * active handle bar (`data-selected="true"`), and dispatches `ravz:table-menu` with a LIVE
 * `detail.grid` snapshot from the renderer mirror so `TableAxisMenu` never reads stale data.
 */

import type { WireTableGridState } from './grid-model';

/** Clears any column/row selection highlight inside `rootEl`. */
export function clearTableAxisSelection(rootEl: HTMLElement): void {
  for (const el of rootEl.querySelectorAll<HTMLElement>('[data-ravz-axis-selected="true"]')) {
    el.removeAttribute('data-ravz-axis-selected');
  }
  for (const bar of rootEl.querySelectorAll<HTMLElement>(
    '[data-ravz-table-col-bar][data-selected="true"], [data-ravz-table-row-bar][data-selected="true"]',
  )) {
    bar.removeAttribute('data-selected');
  }
}

/** Highlights a full column or row and dispatches `ravz:table-menu` with the live grid. */
export function selectTableAxisAndOpenMenu(opts: {
  readonly surfaceEl: HTMLElement;
  readonly tableBlockEl: HTMLElement;
  readonly blockId: string;
  readonly axis: 'col' | 'row';
  readonly index: number;
  readonly anchorEl: HTMLElement;
  readonly grid: WireTableGridState | null;
}): void {
  const { surfaceEl, tableBlockEl, blockId, axis, index, anchorEl, grid } = opts;
  clearTableAxisSelection(surfaceEl);

  anchorEl.setAttribute('data-selected', 'true');
  if (axis === 'col') {
    for (const cell of tableBlockEl.querySelectorAll<HTMLElement>(`[data-ravz-table-col-index="${index}"]`)) {
      cell.setAttribute('data-ravz-axis-selected', 'true');
    }
  } else {
    const rowEl = tableBlockEl.querySelector<HTMLElement>(`tr[data-ravz-table-row-index="${index}"]`);
    if (rowEl) {
      for (const cell of rowEl.querySelectorAll<HTMLElement>('td, th')) {
        cell.setAttribute('data-ravz-axis-selected', 'true');
      }
    }
  }

  surfaceEl.dispatchEvent(
    new CustomEvent('ravz:table-menu', {
      bubbles: true,
      detail: {
        blockId,
        axis,
        index,
        anchorRect: anchorEl.getBoundingClientRect(),
        grid,
      },
    }),
  );
}
