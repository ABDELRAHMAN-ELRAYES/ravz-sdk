"use client";

/**
 * Experimental Composable Side Panels: `OutlinePanel` and `InsertPanel`
 * (`@ravz/react-kit/src/surfaces/panels.ts`, ADR-K07, ADR-K09).
 *
 * Composed strictly from `@ravz/react` public hooks (`useOutline`, `useSelection`,
 * `useSchemaFeatures`, `useCommands`, `useOptionalEditor`) and `@ravz/icons`.
 */

import {
  createElement,
  useState,
  type ReactElement,
} from 'react';
import {
  commands,
  useCommands,
  useOptionalEditor,
  useOutline,
  useSchemaFeatures,
  useSelection,
} from '@ravz/react';
import type { IconName } from '@ravz/icons';
import { KitIcon } from '../icons/icons';

/** @public */
export interface OutlinePanelProps {
  readonly title?: string | undefined;
  readonly emptyLabel?: string | undefined;
  readonly className?: string | undefined;
}

/**
 * Accessible document outline navigation panel driven by Layer 1 `useOutline()`.
 * Clicking or activating any heading moves the engine selection to that heading block.
 * @public
 */
export function OutlinePanel(props: OutlinePanelProps): ReactElement {
  const { title = 'Outline', emptyLabel = 'No headings yet', className } = props;
  const entries = useOutline();
  const selection = useSelection();
  const editor = useOptionalEditor();

  const activeBlockId =
    selection.kind === 'collapsed'
      ? selection.position.blockId
      : selection.kind === 'range'
        ? selection.focus.blockId
        : selection.kind === 'blocks'
          ? (selection.blockIds[0] ?? null)
          : null;

  const jumpToBlock = (blockId: string): void => {
    if (!editor) return;
    editor.callBatch([
      {
        kind: 'set_selection',
        payload: {
          selection: {
            kind: 'collapsed',
            position: { blockId, offset: { unit: 'utf16', value: 0 } },
          },
        },
      },
    ]);
  };

  return createElement(
    'nav',
    {
      'data-ravz-part': 'outline-panel',
      'aria-label': title,
      className,
    },
    createElement(
      'div',
      {
        style: {
          fontSize: 'var(--ravz-ui-font-size-sm)',
          fontWeight: 'var(--ravz-ui-font-weight-semibold)',
          color: 'var(--ravz-text-secondary)',
          display: 'flex',
          alignItems: 'center',
          gap: 'var(--ravz-space-xs)',
        },
      },
      createElement(KitIcon, { name: 'outline-list', size: 15 }),
      createElement('span', null, title),
    ),
    entries.length === 0
      ? createElement(
          'p',
          {
            style: {
              margin: 0,
              fontSize: 'var(--ravz-ui-font-size-sm)',
              color: 'var(--ravz-text-muted)',
            },
          },
          emptyLabel,
        )
      : entries.map((entry) =>
          createElement(
            'button',
            {
              key: entry.blockId,
              type: 'button',
              'data-active': activeBlockId === entry.blockId ? 'true' : 'false',
              style: {
                paddingInlineStart: `calc(var(--ravz-space-sm) + ${(entry.level - 1) * 12}px)`,
              },
              onClick: () => jumpToBlock(entry.blockId),
            },
            entry.text || `Heading ${entry.level}`,
          ),
        ),
  );
}

interface PaletteEntry {
  readonly id: string;
  readonly label: string;
  readonly icon: IconName;
  readonly schemaKind: string;
  readonly blockType: string;
  readonly properties?: Record<string, unknown>;
}

const PALETTE_ITEMS: readonly PaletteEntry[] = Object.freeze([
  { id: 'paragraph', label: 'Text', icon: 'text', schemaKind: 'core.paragraph', blockType: 'paragraph' },
  { id: 'h1', label: 'Heading 1', icon: 'heading-1', schemaKind: 'core.heading', blockType: 'heading', properties: { level: 1 } },
  { id: 'h2', label: 'Heading 2', icon: 'heading-2', schemaKind: 'core.heading', blockType: 'heading', properties: { level: 2 } },
  { id: 'h3', label: 'Heading 3', icon: 'heading-3', schemaKind: 'core.heading', blockType: 'heading', properties: { level: 3 } },
  { id: 'bullet', label: 'Bulleted list', icon: 'bulleted-list', schemaKind: 'core.bullet_list_item', blockType: 'bulletListItem' },
  { id: 'numbered', label: 'Numbered list', icon: 'numbered-list', schemaKind: 'core.numbered_list_item', blockType: 'numberedListItem' },
  { id: 'todo', label: 'To-do item', icon: 'todo-list', schemaKind: 'core.todo_item', blockType: 'todo', properties: { checked: false } },
  { id: 'quote', label: 'Quote', icon: 'quote', schemaKind: 'core.quote', blockType: 'quote' },
  { id: 'callout', label: 'Callout', icon: 'callout', schemaKind: 'core.callout', blockType: 'callout' },
  { id: 'code', label: 'Code block', icon: 'code-block', schemaKind: 'core.code', blockType: 'codeBlock' },
  { id: 'divider', label: 'Divider', icon: 'divider', schemaKind: 'core.divider', blockType: 'divider' },
]);

/** @public */
export interface InsertPanelProps {
  readonly title?: string | undefined;
  readonly readOnly?: boolean | undefined;
  readonly className?: string | undefined;
}

/**
 * Accessible block insertion palette and interactive 6×4 table grid picker.
 * Every item is gated by the engine's `useSchemaFeatures()` and dispatches real commands.
 * @public
 */
export function InsertPanel(props: InsertPanelProps): ReactElement {
  const { title = 'Insert', readOnly = false, className } = props;
  const schema = useSchemaFeatures();
  const { dispatch } = useCommands();
  const [hoverCell, setHoverCell] = useState<{ rows: number; cols: number }>({ rows: 0, cols: 0 });

  const supported = PALETTE_ITEMS.filter((item) => schema.blockKinds.includes(item.schemaKind));
  const supportsTable = schema.blockKinds.includes('core.table');

  const gridCells: ReactElement[] = [];
  if (supportsTable) {
    for (let r = 1; r <= 4; r += 1) {
      for (let c = 1; c <= 6; c += 1) {
        const active = r <= hoverCell.rows && c <= hoverCell.cols;
        gridCells.push(
          createElement('button', {
            key: `${r}x${c}`,
            type: 'button',
            disabled: readOnly,
            'data-active': active ? 'true' : 'false',
            'aria-label': `Insert ${r} by ${c} table`,
            onMouseEnter: () => setHoverCell({ rows: r, cols: c }),
            onFocus: () => setHoverCell({ rows: r, cols: c }),
            onClick: () => {
              dispatch(
                commands.insertBlockAfter('table', {
                  rows: r,
                  columns: c,
                  hasHeaderRow: true,
                }),
              );
            },
          }),
        );
      }
    }
  }

  return createElement(
    'aside',
    {
      'data-ravz-part': 'insert-panel',
      'aria-label': title,
      className,
    },
    createElement(
      'div',
      {
        style: {
          fontSize: 'var(--ravz-ui-font-size-sm)',
          fontWeight: 'var(--ravz-ui-font-weight-semibold)',
          color: 'var(--ravz-text-secondary)',
          display: 'flex',
          alignItems: 'center',
          gap: 'var(--ravz-space-xs)',
        },
      },
      createElement(KitIcon, { name: 'insert-panel', size: 15 }),
      createElement('span', null, title),
    ),
    ...supported.map((item) =>
      createElement(
        'button',
        {
          key: item.id,
          type: 'button',
          disabled: readOnly,
          onClick: () => dispatch(commands.insertBlockAfter(item.blockType, item.properties)),
        },
        createElement(KitIcon, { name: item.icon, size: 16 }),
        createElement('span', null, item.label),
      ),
    ),
    supportsTable
      ? createElement(
          'div',
          { style: { marginTop: 'var(--ravz-space-sm)' } },
          createElement(
            'div',
            {
              style: {
                fontSize: 'var(--ravz-ui-font-size-sm)',
                color: 'var(--ravz-text-secondary)',
                marginBottom: 'var(--ravz-space-xs)',
              },
            },
            hoverCell.rows > 0
              ? `Table (${hoverCell.rows} × ${hoverCell.cols})`
              : 'Insert table',
          ),
          createElement(
            'div',
            {
              'data-ravz-part': 'table-grid',
              role: 'grid',
              'aria-label': 'Table dimensions',
              onMouseLeave: () => setHoverCell({ rows: 0, cols: 0 }),
            },
            ...gridCells,
          ),
        )
      : null,
  );
}
