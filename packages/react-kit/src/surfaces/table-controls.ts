"use client";

/**
 * Accessible Table Insertion Dialog & Contextual Table Controls
 * (`@ravz/react-kit/src/surfaces/table-controls.ts`, §10.7, ADR-K07).
 *
 * Enforces engine `TablePropertyValidator` bounds (`1..=512` rows, `1..=32` columns) and
 * rectangular row/column invariants via `InsertBlockAfter` / `UpdateBlockProperties` / `DeleteBlocks`.
 */

import {
  createElement,
  useId,
  useState,
  type FormEvent,
  type ReactElement,
} from 'react';
import {
  commands,
  Dialog,
  DialogContent,
  DialogTitle,
  useCapabilityDetails,
  useCommands,
  useEditorState,
  useSurfaceGeometry,
} from '@ravz/react';
import type { PartClassNames } from '../styles/parts';
import { useKitTheme } from '../theme/theme';

const MAX_TABLE_ROWS = 512;
const MAX_TABLE_COLS = 32;

function clampInt(val: number, min: number, max: number): number {
  if (!Number.isFinite(val)) return min;
  return Math.max(min, Math.min(max, Math.floor(val)));
}

function buildEmptyRows(rowCount: number, colCount: number): string[][] {
  return Array.from({ length: rowCount }, () => Array.from({ length: colCount }, () => ''));
}

/** @public */
export interface TableInsertDialogProps {
  readonly open: boolean;
  readonly onOpenChange: (open: boolean) => void;
  readonly classNames?: PartClassNames | undefined;
  readonly portalContainer?: Element | DocumentFragment | null | undefined;
}

/** @public */
export function TableInsertDialog(props: TableInsertDialogProps): ReactElement | null {
  const { open, onOpenChange, classNames, portalContainer } = props;
  const themeCtx = useKitTheme();
  const { dispatch } = useCommands();
  const geometry = useSurfaceGeometry();

  const [rows, setRows] = useState(3);
  const [cols, setCols] = useState(3);
  const rowsId = useId();
  const colsId = useId();

  if (!open) return null;

  const closeAndReturnFocus = (): void => {
    onOpenChange(false);
    geometry.getSurfaceElement()?.focus({ preventScroll: true });
  };

  const handleSubmit = (ev: FormEvent): void => {
    ev.preventDefault();
    const safeRows = clampInt(rows, 1, MAX_TABLE_ROWS);
    const safeCols = clampInt(cols, 1, MAX_TABLE_COLS);
    dispatch(
      commands.insertBlockAfter('core.table', {
        columns: safeCols,
        has_header_row: true,
        rows: buildEmptyRows(safeRows, safeCols),
      }),
    );
    closeAndReturnFocus();
  };

  return createElement(
    Dialog,
    { open, onOpenChange },
    createElement(
      DialogContent,
      {
        portalContainer: portalContainer ?? themeCtx.portalContainer,
        className: classNames?.dialog,
        'data-ravz-part': 'dialog',
      },
      createElement(DialogTitle, null, themeCtx.messages['table.dialogTitle']),
      createElement(
        'form',
        { onSubmit: handleSubmit },
        createElement('label', { htmlFor: rowsId }, themeCtx.messages['table.rowsLabel']),
        createElement('input', {
          id: rowsId,
          type: 'number',
          min: 1,
          max: MAX_TABLE_ROWS,
          value: rows,
          onChange: (ev: { target: { value: string } }) => setRows(Number(ev.target.value)),
        }),
        createElement('label', { htmlFor: colsId }, themeCtx.messages['table.columnsLabel']),
        createElement('input', {
          id: colsId,
          type: 'number',
          min: 1,
          max: MAX_TABLE_COLS,
          value: cols,
          onChange: (ev: { target: { value: string } }) => setCols(Number(ev.target.value)),
        }),
        createElement(
          'div',
          { 'data-ravz-part': 'toolbar-group' },
          createElement(
            'button',
            { type: 'submit', 'data-ravz-button-variant': 'primary' },
            themeCtx.messages['table.insert'],
          ),
          createElement(
            'button',
            {
              type: 'button',
              'data-ravz-part': 'toolbar-button',
              onClick: closeAndReturnFocus,
            },
            themeCtx.messages['table.cancel'],
          ),
        ),
      ),
    ),
  );
}
TableInsertDialog.displayName = 'TableInsertDialog';

/** @public */
export interface TableControlsProps {
  readonly classNames?: PartClassNames | undefined;
}

/**
 * Contextual table manipulation strip shown only when the active block is `core.table` (`§10.7`).
 * @public
 */
export function TableControls(props: TableControlsProps): ReactElement | null {
  const themeCtx = useKitTheme();
  const capabilities = useCapabilityDetails();
  const { dispatch } = useCommands();

  const tableBlock = useEditorState((snap) => {
    const tid = capabilities.tableContext?.blockId;
    if (!tid || !snap.renderTree) return null;
    const findBlock = (
      nodes: readonly { readonly id: string | number; readonly attrs: Record<string, unknown>; readonly children: readonly any[] }[],
    ): Record<string, unknown> | null => {
      for (const n of nodes) {
        if (String(n.id) === tid) return n.attrs;
        const hit = findBlock(n.children);
        if (hit) return hit;
      }
      return null;
    };
    return findBlock(snap.renderTree.root);
  });

  const ctx = capabilities.tableContext;
  if (!ctx || capabilities.readOnly) return null;

  const currentRows: string[][] = Array.isArray(tableBlock?.rows)
    ? (tableBlock!.rows as string[][]).map((r) => (Array.isArray(r) ? r.map(String) : []))
    : buildEmptyRows(Math.max(1, ctx.rows), Math.max(1, ctx.columns));
  const colCount = Math.max(1, ctx.columns || currentRows[0]?.length || 2);

  const updateTable = (nextRows: string[][], nextCols: number): void => {
    dispatch(
      commands.updateBlockProperties(ctx.blockId, {
        columns: nextCols,
        has_header_row: ctx.hasHeaderRow,
        rows: nextRows,
      }),
    );
  };

  const addRow = (): void => {
    if (currentRows.length >= MAX_TABLE_ROWS) return;
    updateTable([...currentRows, Array.from({ length: colCount }, () => '')], colCount);
  };

  const deleteRow = (): void => {
    if (currentRows.length <= 1) return;
    updateTable(currentRows.slice(0, -1), colCount);
  };

  const addColumn = (): void => {
    if (colCount >= MAX_TABLE_COLS) return;
    updateTable(
      currentRows.map((r) => [...r, '']),
      colCount + 1,
    );
  };

  const deleteColumn = (): void => {
    if (colCount <= 1) return;
    updateTable(
      currentRows.map((r) => r.slice(0, -1)),
      colCount - 1,
    );
  };

  const deleteTable = (): void => {
    dispatch(commands.deleteBlocks([ctx.blockId]));
  };

  return createElement(
    'div',
    {
      role: 'toolbar',
      'aria-label': themeCtx.messages['table.controlsLabel'],
      className: props.classNames?.['table-controls'],
      'data-ravz-part': 'table-controls',
    },
    createElement(
      'button',
      {
        type: 'button',
        'data-ravz-part': 'toolbar-button',
        disabled: currentRows.length >= MAX_TABLE_ROWS,
        onClick: addRow,
      },
      themeCtx.messages['table.addRow'],
    ),
    createElement(
      'button',
      {
        type: 'button',
        'data-ravz-part': 'toolbar-button',
        disabled: currentRows.length <= 1,
        onClick: deleteRow,
      },
      themeCtx.messages['table.deleteRow'],
    ),
    createElement(
      'button',
      {
        type: 'button',
        'data-ravz-part': 'toolbar-button',
        disabled: colCount >= MAX_TABLE_COLS,
        onClick: addColumn,
      },
      themeCtx.messages['table.addColumn'],
    ),
    createElement(
      'button',
      {
        type: 'button',
        'data-ravz-part': 'toolbar-button',
        disabled: colCount <= 1,
        onClick: deleteColumn,
      },
      themeCtx.messages['table.deleteColumn'],
    ),
    createElement(
      'button',
      {
        type: 'button',
        'data-ravz-part': 'toolbar-button',
        onClick: deleteTable,
      },
      themeCtx.messages['table.deleteTable'],
    ),
  );
}
TableControls.displayName = 'TableControls';
