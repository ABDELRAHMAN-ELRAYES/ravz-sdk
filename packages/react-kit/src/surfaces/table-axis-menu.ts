"use client";

/**
 * Interactive Table Column & Row Context Menus (`@ravz/react-kit/src/surfaces/table-axis-menu.ts`).
 *
 * Listens for `ravz:table-menu` dispatched by `@ravz/web`'s column (`...`) and row (`⋮`) pills.
 * Supports move, insert before/after, sort A-Z / Z-A, color cascading submenu, horizontal & vertical
 * alignment cascading submenu, clear contents, duplicate, header row toggle, and delete.
 */

import {
  createElement,
  useEffect,
  useRef,
  useState,
  type ReactElement,
} from 'react';
import { createPortal } from 'react-dom';
import {
  commands,
  useCommands,
  useOptionalEditor,
  useSurfaceGeometry,
  type RenderBlockMirror,
} from '@ravz/react';
import { KitIcon } from '../icons/icons';
import { useKitTheme } from '../theme/theme';
import { ColorPickerPanel } from './color-picker';

interface TableMenuRequest {
  readonly blockId: string;
  readonly axis: 'col' | 'row';
  readonly index: number;
  readonly anchorRect: DOMRect;
  readonly grid?: WireGrid | null | undefined;
}

interface WireGrid {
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

function findBlockMirror(nodes: readonly RenderBlockMirror[], id: string): RenderBlockMirror | null {
  for (const n of nodes) {
    if (String(n.id) === id) return n;
    if (n.children && n.children.length > 0) {
      const hit = findBlockMirror(n.children, id);
      if (hit) return hit;
    }
  }
  return null;
}

function updateAxisColorToken(existing: string, kind: 'text' | 'bg', colorId: string): string {
  const parts = existing.split('|').filter(Boolean);
  let text = '';
  let bg = '';
  for (const p of parts) {
    if (p.startsWith('text:')) text = p.slice(5);
    else if (p.startsWith('bg:')) bg = p.slice(3);
  }
  if (kind === 'text') text = colorId === 'default' ? '' : colorId;
  else bg = colorId === 'default' ? '' : colorId;
  const out: string[] = [];
  if (text) out.push(`text:${text}`);
  if (bg) out.push(`bg:${bg}`);
  return out.join('|');
}

function padOrCopy<T>(arr: readonly T[] | undefined, len: number, fill: T): T[] {
  const out = arr ? arr.slice(0, len) : [];
  while (out.length < len) out.push(fill);
  return out;
}

export interface TableAxisMenuProps {
  readonly portalContainer?: Element | DocumentFragment | null | undefined;
}

export function TableAxisMenu(props: TableAxisMenuProps): ReactElement | null {
  const { portalContainer } = props;
  const themeCtx = useKitTheme();
  const geometry = useSurfaceGeometry();
  const editor = useOptionalEditor();
  const { dispatch } = useCommands();

  const [req, setReq] = useState<TableMenuRequest | null>(null);
  const [openSub, setOpenSub] = useState<'color' | 'align' | null>(null);
  const [liveColColors, setLiveColColors] = useState<string[] | null>(null);
  const [liveRowColors, setLiveRowColors] = useState<string[] | null>(null);
  const menuRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (typeof document === 'undefined') return;
    const doc = geometry.getSurfaceElement()?.ownerDocument ?? document;
    const onTableMenu = (ev: Event): void => {
      const surf = geometry.getSurfaceElement();
      if (surf && ev.target && ev.target !== surf && !surf.contains(ev.target as Node)) return;
      const detail = (ev as CustomEvent<TableMenuRequest>).detail;
      if (!detail || !detail.blockId) return;
      setOpenSub(null);
      setLiveColColors(null);
      setLiveRowColors(null);
      setReq(detail);
    };
    doc.addEventListener('ravz:table-menu', onTableMenu);
    return () => doc.removeEventListener('ravz:table-menu', onTableMenu);
  }, [geometry]);

  const closeMenu = (): void => {
    setReq(null);
    const doc = geometry.getSurfaceElement()?.ownerDocument ?? (typeof document !== 'undefined' ? document : null);
    doc?.dispatchEvent(new CustomEvent('ravz:table-axis-clear'));
  };

  useEffect(() => {
    if (!req) return;
    const surf = geometry.getSurfaceElement();
    const doc = surf?.ownerDocument;
    if (!doc) return;

    const onKeyDown = (ev: KeyboardEvent): void => {
      if (ev.key === 'Escape') {
        ev.preventDefault();
        ev.stopPropagation();
        if (openSub !== null) {
          setOpenSub(null);
        } else {
          closeMenu();
        }
      }
    };
    const onPointerDown = (ev: Event): void => {
      const t = ev.target as Node | null;
      if (t && menuRef.current?.contains(t)) return;
      closeMenu();
    };
    doc.addEventListener('keydown', onKeyDown, true);
    doc.addEventListener('pointerdown', onPointerDown, true);
    return () => {
      doc.removeEventListener('keydown', onKeyDown, true);
      doc.removeEventListener('pointerdown', onPointerDown, true);
    };
  }, [req, openSub, geometry]);

  if (!req || !editor) return null;

  const snap = editor.store.getSnapshot();
  const mirror = snap.renderTree ? findBlockMirror(snap.renderTree.root, req.blockId) : null;
  const grid = (req.grid ?? mirror?.tableGrid) as WireGrid | null | undefined;
  if (!grid || !Array.isArray(grid.rows) || grid.rows.length === 0) return null;

  const rows: string[][] = grid.rows.map((r) =>
    (r.cells ?? []).map((c: { readonly text?: string }) => String(c.text ?? '')),
  );
  const cols = Number(grid.colCount ?? rows[0]?.length ?? 1);
  const rowCount = rows.length;
  const idx = req.index;

  const commit = (
    next: {
      columns?: number | undefined;
      has_header_row?: boolean | undefined;
      rows?: string[][] | undefined;
      column_widths?: number[] | undefined;
      column_alignments?: string[] | undefined;
      column_valignments?: string[] | undefined;
      column_colors?: string[] | undefined;
      row_colors?: string[] | undefined;
    },
    keepOpen = false,
  ): void => {
    const finalRows = next.rows ?? rows;
    const finalCols = next.columns ?? cols;
    const patch: Record<string, unknown> = {
      columns: finalCols,
      has_header_row: next.has_header_row ?? grid.hasHeaderRow === true,
      rows: finalRows,
    };
    const cw = next.column_widths ?? (grid.columnWidths ? [...grid.columnWidths] : undefined);
    if (cw && cw.length === finalCols) patch.column_widths = cw;
    const ca = next.column_alignments ?? (grid.columnAlignments ? [...grid.columnAlignments] : undefined);
    if (ca && ca.length === finalCols) patch.column_alignments = ca;
    const cv = next.column_valignments ?? (grid.columnValignments ? [...grid.columnValignments] : undefined);
    if (cv && cv.length === finalCols) patch.column_valignments = cv;
    const cc = next.column_colors ?? (grid.columnColors ? [...grid.columnColors] : undefined);
    if (cc && cc.length === finalCols) patch.column_colors = cc;
    const rc = next.row_colors ?? (grid.rowColors ? [...grid.rowColors] : undefined);
    if (rc && rc.length === finalRows.length) patch.row_colors = rc;

    dispatch(commands.updateBlockProperties(req.blockId, patch));
    if (!keepOpen) closeMenu();
  };

  const swapCols = (a: number, b: number): void => {
    if (a < 0 || b < 0 || a >= cols || b >= cols) return;
    const nextRows = rows.map((r) => {
      const c = [...r];
      const tmp = c[a]!;
      c[a] = c[b]!;
      c[b] = tmp;
      return c;
    });
    const swapArr = <T,>(arr: readonly T[] | undefined): T[] | undefined => {
      if (!arr || arr.length !== cols) return undefined;
      const copy = [...arr];
      const t = copy[a]!;
      copy[a] = copy[b]!;
      copy[b] = t;
      return copy;
    };
    commit({
      rows: nextRows,
      ...(swapArr(grid.columnWidths) ? { column_widths: swapArr(grid.columnWidths) } : {}),
      ...(swapArr(grid.columnAlignments) ? { column_alignments: swapArr(grid.columnAlignments) } : {}),
      ...(swapArr(grid.columnValignments) ? { column_valignments: swapArr(grid.columnValignments) } : {}),
      ...(swapArr(grid.columnColors) ? { column_colors: swapArr(grid.columnColors) } : {}),
    });
  };

  const insertColAt = (at: number, copyFrom?: number): void => {
    if (cols >= 32) return;
    const nextRows = rows.map((r) => {
      const c = [...r];
      c.splice(at, 0, copyFrom !== undefined ? (r[copyFrom] ?? '') : '');
      return c;
    });
    const insArr = <T,>(arr: readonly T[] | undefined, fill: T): T[] | undefined => {
      if (!arr || arr.length !== cols) return undefined;
      const copy = [...arr];
      copy.splice(at, 0, copyFrom !== undefined ? (arr[copyFrom] ?? fill) : fill);
      return copy;
    };
    commit({
      columns: cols + 1,
      rows: nextRows,
      ...(insArr(grid.columnWidths, 180) ? { column_widths: insArr(grid.columnWidths, 180) } : {}),
      ...(insArr(grid.columnAlignments, 'left') ? { column_alignments: insArr(grid.columnAlignments, 'left') } : {}),
      ...(insArr(grid.columnValignments, 'top') ? { column_valignments: insArr(grid.columnValignments, 'top') } : {}),
      ...(insArr(grid.columnColors, '') ? { column_colors: insArr(grid.columnColors, '') } : {}),
    });
  };

  const deleteColAt = (at: number): void => {
    if (cols <= 1) return;
    const nextRows = rows.map((r) => r.filter((_, ci) => ci !== at));
    const delArr = <T,>(arr: readonly T[] | undefined): T[] | undefined =>
      arr && arr.length === cols ? arr.filter((_, ci) => ci !== at) : undefined;
    commit({
      columns: cols - 1,
      rows: nextRows,
      ...(delArr(grid.columnWidths) ? { column_widths: delArr(grid.columnWidths) } : {}),
      ...(delArr(grid.columnAlignments) ? { column_alignments: delArr(grid.columnAlignments) } : {}),
      ...(delArr(grid.columnValignments) ? { column_valignments: delArr(grid.columnValignments) } : {}),
      ...(delArr(grid.columnColors) ? { column_colors: delArr(grid.columnColors) } : {}),
    });
  };

  const sortCol = (dir: 1 | -1): void => {
    const startRow = grid.hasHeaderRow ? 1 : 0;
    const head = rows.slice(0, startRow);
    const body = rows.slice(startRow).map((r, i) => ({ r, color: grid.rowColors?.[startRow + i] ?? '' }));
    body.sort((a, b) => dir * (a.r[idx] ?? '').localeCompare(b.r[idx] ?? '', undefined, { numeric: true, sensitivity: 'base' }));
    const nextRows = [...head, ...body.map((b) => b.r)];
    const nextRowColors = grid.rowColors
      ? [...grid.rowColors.slice(0, startRow), ...body.map((b) => b.color)]
      : undefined;
    commit({ rows: nextRows, ...(nextRowColors ? { row_colors: nextRowColors } : {}) });
  };

  const swapRows = (a: number, b: number): void => {
    if (a < 0 || b < 0 || a >= rowCount || b >= rowCount) return;
    const nextRows = [...rows];
    const tmp = nextRows[a]!;
    nextRows[a] = nextRows[b]!;
    nextRows[b] = tmp;
    const nextRc = grid.rowColors ? [...grid.rowColors] : undefined;
    if (nextRc && nextRc.length === rowCount) {
      const tc = nextRc[a]!;
      nextRc[a] = nextRc[b]!;
      nextRc[b] = tc;
    }
    commit({ rows: nextRows, ...(nextRc ? { row_colors: nextRc } : {}) });
  };

  const insertRowAt = (at: number, copyFrom?: number): void => {
    if (rowCount >= 512) return;
    const nextRows = [...rows];
    const newRow = copyFrom !== undefined ? [...rows[copyFrom]!] : Array.from({ length: cols }, () => '');
    nextRows.splice(at, 0, newRow);
    const nextRc = grid.rowColors ? [...grid.rowColors] : undefined;
    if (nextRc && nextRc.length === rowCount) {
      nextRc.splice(at, 0, copyFrom !== undefined ? (grid.rowColors?.[copyFrom] ?? '') : '');
    }
    commit({ rows: nextRows, ...(nextRc ? { row_colors: nextRc } : {}) });
  };

  const deleteRowAt = (at: number): void => {
    if (rowCount <= 1) return;
    const nextRows = rows.filter((_, ri) => ri !== at);
    const nextRc = grid.rowColors && grid.rowColors.length === rowCount
      ? grid.rowColors.filter((_, ri) => ri !== at)
      : undefined;
    commit({ rows: nextRows, ...(nextRc ? { row_colors: nextRc } : {}) });
  };

  const effectiveColColors = liveColColors ?? (grid.columnColors ? [...grid.columnColors] : undefined);
  const effectiveRowColors = liveRowColors ?? (grid.rowColors ? [...grid.rowColors] : undefined);

  const applyColor = (kind: 'text' | 'bg', colorId: string): void => {
    if (req.axis === 'col') {
      const colors = padOrCopy(effectiveColColors, cols, '');
      colors[idx] = updateAxisColorToken(colors[idx] ?? '', kind, colorId);
      setLiveColColors(colors);
      commit({ column_colors: colors }, true);
    } else {
      const colors = padOrCopy(effectiveRowColors, rowCount, '');
      colors[idx] = updateAxisColorToken(colors[idx] ?? '', kind, colorId);
      setLiveRowColors(colors);
      commit({ row_colors: colors }, true);
    }
  };

  const applyAlign = (align: 'left' | 'center' | 'right'): void => {
    const aligns = padOrCopy(grid.columnAlignments, cols, 'left');
    aligns[idx] = align;
    commit({ column_alignments: aligns });
  };

  const applyValign = (valign: 'top' | 'middle' | 'bottom'): void => {
    const valigns = padOrCopy(grid.columnValignments, cols, 'top');
    valigns[idx] = valign;
    commit({ column_valignments: valigns });
  };

  const currentAlign = grid.columnAlignments?.[idx] ?? 'left';
  const currentValign = grid.columnValignments?.[idx] ?? 'top';
  const rawAxisColor = req.axis === 'col' ? (effectiveColColors?.[idx] ?? '') : (effectiveRowColors?.[idx] ?? '');
  let activeAxisTextColor = 'default';
  let activeAxisBgColor = 'default';
  for (const part of rawAxisColor.split('|')) {
    if (part.startsWith('text:')) activeAxisTextColor = part.slice(5);
    else if (part.startsWith('bg:')) activeAxisBgColor = part.slice(3);
  }

  const view = geometry.getSurfaceElement()?.ownerDocument.defaultView;
  const vw = view?.innerWidth ?? 1280;
  const vh = view?.innerHeight ?? 800;
  const left = Math.max(8, Math.min(vw - 240, Math.round(req.anchorRect.left)));
  const top = Math.max(8, Math.min(vh - 340, Math.round(req.anchorRect.bottom + 6)));

  const btn = (label: string, onClick: () => void, opts?: { icon?: string; danger?: boolean; disabled?: boolean; hasSub?: boolean; activeSub?: boolean; onHover?: () => void }): ReactElement =>
    createElement(
      'button',
      {
        key: label,
        type: 'button',
        disabled: opts?.disabled,
        'data-ravz-part': 'menu-item',
        'data-variant': opts?.danger ? 'danger' : undefined,
        'data-active': opts?.activeSub ? 'true' : undefined,
        onMouseEnter: opts?.onHover ?? (() => setOpenSub(null)),
        onClick,
      },
      createElement(
        'span',
        { 'data-ravz-menu-row': 'true' },
        createElement(
          'span',
          { 'data-ravz-menu-label': 'true' },
          opts?.icon ? createElement('span', { 'data-ravz-menu-glyph': 'true' }, opts.icon) : null,
          label,
        ),
        opts?.hasSub ? createElement(KitIcon, { name: 'chevron-right', size: 14 }) : null,
      ),
    );

  const colorSubmenu = openSub === 'color'
    ? createElement(
        'div',
        { 'data-ravz-submenu': 'true', 'data-ravz-submenu-color': 'true' },
        createElement(ColorPickerPanel, {
          activeTextColor: activeAxisTextColor,
          activeBgColor: activeAxisBgColor,
          onSelectTextColor: (id: string) => applyColor('text', id),
          onSelectBgColor: (id: string) => applyColor('bg', id),
        }),
      )
    : null;

  const alignSubmenu = openSub === 'align' && req.axis === 'col'
    ? createElement(
        'div',
        { 'data-ravz-submenu': 'true', 'data-ravz-part': 'table-submenu' },
        ...(['left', 'center', 'right'] as const).map((a) =>
          createElement(
            'button',
            {
              key: `al-${a}`,
              type: 'button',
              'data-ravz-part': 'menu-item',
              'data-active': currentAlign === a ? 'true' : undefined,
              onClick: () => applyAlign(a),
            },
            createElement('span', { 'data-ravz-menu-label': 'true' }, `Align ${a}`),
          ),
        ),
        createElement('div', { role: 'separator' }),
        ...(['top', 'middle', 'bottom'] as const).map((va) =>
          createElement(
            'button',
            {
              key: `va-${va}`,
              type: 'button',
              'data-ravz-part': 'menu-item',
              'data-active': currentValign === va ? 'true' : undefined,
              onClick: () => applyValign(va),
            },
            createElement('span', { 'data-ravz-menu-label': 'true' }, `Align ${va}`),
          ),
        ),
      )
    : null;

  const node = createElement(
    'div',
    {
      ref: menuRef,
      role: 'menu',
      'aria-label': req.axis === 'col' ? 'Column options' : 'Row options',
      'data-ravz-part': 'table-axis-menu',
      style: { position: 'fixed', left: `${left}px`, top: `${top}px` },
    },
    req.axis === 'col'
      ? [
          btn('Move column left', () => swapCols(idx, idx - 1), { icon: '←', disabled: idx === 0 }),
          btn('Move column right', () => swapCols(idx, idx + 1), { icon: '→', disabled: idx >= cols - 1 }),
          createElement('div', { key: 'sep1', role: 'separator' }),
          btn('Insert column left', () => insertColAt(idx), { icon: '◧' }),
          btn('Insert column right', () => insertColAt(idx + 1), { icon: '◨' }),
          createElement('div', { key: 'sep2', role: 'separator' }),
          btn('Sort column A–Z', () => sortCol(1), { icon: '↓' }),
          btn('Sort column Z–A', () => sortCol(-1), { icon: '↑' }),
          createElement('div', { key: 'sep3', role: 'separator' }),
          btn('Color', () => setOpenSub('color'), {
            icon: '◐',
            hasSub: true,
            activeSub: openSub === 'color',
            onHover: () => setOpenSub('color'),
          }),
          btn('Alignment', () => setOpenSub('align'), {
            icon: '≡',
            hasSub: true,
            activeSub: openSub === 'align',
            onHover: () => setOpenSub('align'),
          }),
          btn(
            'Clear column contents',
            () => commit({ rows: rows.map((r) => r.map((v, ci) => (ci === idx ? '' : v))) }),
            { icon: '×' },
          ),
          createElement('div', { key: 'sep4', role: 'separator' }),
          btn('Duplicate column', () => insertColAt(idx + 1, idx), { icon: '❐' }),
          btn('Delete column', () => deleteColAt(idx), { icon: '⌫', danger: true, disabled: cols <= 1 }),
        ]
      : [
          btn('Move row up', () => swapRows(idx, idx - 1), { icon: '↑', disabled: idx === 0 }),
          btn('Move row down', () => swapRows(idx, idx + 1), { icon: '↓', disabled: idx >= rowCount - 1 }),
          createElement('div', { key: 'rsep1', role: 'separator' }),
          btn('Insert row above', () => insertRowAt(idx), { icon: '⬒' }),
          btn('Insert row below', () => insertRowAt(idx + 1), { icon: '⬓' }),
          idx === 0
            ? btn(
                grid.hasHeaderRow ? 'Unset header row' : 'Set as header row',
                () => commit({ has_header_row: !grid.hasHeaderRow }),
                { icon: '▤' },
              )
            : null,
          createElement('div', { key: 'rsep2', role: 'separator' }),
          btn('Color', () => setOpenSub('color'), {
            icon: '◐',
            hasSub: true,
            activeSub: openSub === 'color',
            onHover: () => setOpenSub('color'),
          }),
          btn(
            'Clear row contents',
            () => commit({ rows: rows.map((r, ri) => (ri === idx ? r.map(() => '') : r)) }),
            { icon: '×' },
          ),
          createElement('div', { key: 'rsep3', role: 'separator' }),
          btn('Duplicate row', () => insertRowAt(idx + 1, idx), { icon: '❐' }),
          btn('Delete row', () => deleteRowAt(idx), { icon: '⌫', danger: true, disabled: rowCount <= 1 }),
        ],
    colorSubmenu,
    alignSubmenu,
  );

  const target = portalContainer ?? themeCtx.portalContainer ?? geometry.getSurfaceElement()?.ownerDocument.body;
  return target ? createPortal(node, target) : node;
}
TableAxisMenu.displayName = 'TableAxisMenu';
