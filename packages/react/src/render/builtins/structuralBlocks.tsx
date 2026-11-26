import { memo, useState } from 'react';
import { computeWritingDirection } from '../../adapter/SelectionCoordinator';
import { CALLOUT_ICONS } from '../../constants/menus';
import { RichTextEditableBlock } from '../../dom/RichTextEditableBlock';
import { useChildIds } from '../../store/hooks';
import { useEditorTheme } from '../../theme/ThemeContext';
import { extractMatrix } from '../../utils/format';
import type { BlockRendererProps } from '../BlockRendererRegistry';

export const CalloutBlock = memo(function CalloutBlock(props: BlockRendererProps) {
  const theme = useEditorTheme();
  const dir = computeWritingDirection(props.block.plainText);
  const icon = typeof props.block.properties.icon === 'string' ? props.block.properties.icon : '💡';

  return (
    <div
      dir={dir === 'auto' ? undefined : dir}
      style={{
        backgroundColor: theme.colors.calloutBg,
        borderRadius: theme.radii.md,
        padding: '12px 14px',
        border: `1px solid ${theme.colors.border}`,
      }}
    >
      <div style={{ display: 'flex', alignItems: 'flex-start', gap: 10 }}>
        <button
          type="button"
          aria-label="Cycle callout icon"
          disabled={props.readOnly}
          onMouseDown={(ev) => ev.preventDefault()}
          onClick={() => {
            if (props.readOnly) return;
            const idx = CALLOUT_ICONS.indexOf(icon as (typeof CALLOUT_ICONS)[number]);
            const nextIcon = CALLOUT_ICONS[(idx + 1) % CALLOUT_ICONS.length] ?? '💡';
            props.dispatchCommand({
              type: 'UpdateBlockProperties',
              blockId: props.block.id,
              patch: { icon: nextIcon },
            });
          }}
          style={{
            border: 'none',
            background: 'transparent',
            fontSize: 18,
            lineHeight: '24px',
            padding: 0,
            cursor: props.readOnly ? 'default' : 'pointer',
            flexShrink: 0,
          }}
        >
          {icon}
        </button>
        <div style={{ flex: 1, minWidth: 0 }}>
          <RichTextEditableBlock
            block={props.block}
            editor={props.editor}
            clipboard={props.clipboard}
            interactions={props.interactions}
            keymapResolver={props.keymapResolver}
            inlineRenderers={props.inlineRenderers}
            readOnly={props.readOnly}
            isFocusBlock={props.isFocusBlock}
            placeholder="Write a callout note..."
            onLinkPress={props.onLinkPress}
            onNavigateAdjacentBlock={props.onNavigateAdjacentBlock}
          />
          {props.renderChildren(props.block.id, props.depth + 1)}
        </div>
      </div>
    </div>
  );
});

export const ToggleBlock = memo(function ToggleBlock(props: BlockRendererProps) {
  const theme = useEditorTheme();
  const childIds = useChildIds(props.store, props.block.id);
  const collapsed = props.block.properties.collapsed_default === true;
  const dir = computeWritingDirection(props.block.plainText);

  return (
    <div dir={dir === 'auto' ? undefined : dir}>
      <div style={{ display: 'flex', alignItems: 'flex-start', gap: 6 }}>
        <button
          type="button"
          aria-expanded={!collapsed}
          aria-label={collapsed ? 'Expand toggle' : 'Collapse toggle'}
          onMouseDown={(ev) => ev.preventDefault()}
          onClick={() => props.dispatchCommand({ type: 'ToggleCollapse', blockId: props.block.id })}
          style={{
            width: 20,
            height: 24,
            flexShrink: 0,
            border: 'none',
            background: 'transparent',
            color: theme.colors.textSecondary,
            cursor: 'pointer',
            padding: 0,
            display: 'inline-flex',
            alignItems: 'center',
            justifyContent: 'center',
            fontSize: 11,
            transform: collapsed ? 'rotate(0deg)' : 'rotate(90deg)',
            transition: 'transform 120ms ease',
          }}
        >
          ▶
        </button>
        <div style={{ flex: 1, minWidth: 0 }}>
          <RichTextEditableBlock
            block={props.block}
            editor={props.editor}
            clipboard={props.clipboard}
            interactions={props.interactions}
            keymapResolver={props.keymapResolver}
            inlineRenderers={props.inlineRenderers}
            readOnly={props.readOnly}
            isFocusBlock={props.isFocusBlock}
            placeholder="Toggle"
            style={{ fontWeight: 500 }}
            onLinkPress={props.onLinkPress}
            onNavigateAdjacentBlock={props.onNavigateAdjacentBlock}
          />
        </div>
      </div>
      {!collapsed ? (
        <div>
          {props.renderChildren(props.block.id, props.depth + 1)}
          {!props.readOnly && childIds.length === 0 ? (
            <button
              type="button"
              onClick={() =>
                props.dispatchCommand({
                  type: 'InsertChildBlock',
                  parentBlockId: props.block.id,
                  blockType: 'core.paragraph',
                })
              }
              style={{
                marginInlineStart: 26,
                marginTop: 2,
                border: 'none',
                background: 'transparent',
                color: theme.colors.textMuted,
                fontSize: 13,
                padding: '2px 0',
                cursor: 'pointer',
              }}
            >
              Empty toggle. Click to add a block inside.
            </button>
          ) : null}
        </div>
      ) : null}
    </div>
  );
});

export const DividerBlock = memo(function DividerBlock(props: BlockRendererProps) {
  const theme = useEditorTheme();
  return (
    <div
      role="separator"
      onClick={() => {
        if (!props.readOnly) {
          props.editor.setSelection({ kind: 'block', blockIds: [props.block.id] });
        }
      }}
      style={{
        padding: '10px 0',
        cursor: props.readOnly ? 'default' : 'pointer',
      }}
    >
      <hr
        style={{
          border: 'none',
          borderTop: `1px solid ${theme.colors.border}`,
          margin: 0,
        }}
      />
    </div>
  );
});


export const TableBlock = memo(function TableBlock(props: BlockRendererProps) {
  const theme = useEditorTheme();
  const cols =
    typeof props.block.properties.columns === 'number' && props.block.properties.columns >= 1
      ? props.block.properties.columns
      : 2;
  const hasHeader = props.block.properties.has_header_row !== false;
  const rows = extractMatrix(props.block.properties.rows, cols);

  const commitTable = (nextCols: number, nextRows: string[][]) => {
    props.dispatchCommand({
      type: 'UpdateBlockProperties',
      blockId: props.block.id,
      patch: { columns: nextCols, rows: nextRows },
    });
  };

  return (
    <div style={{ margin: '6px 0', overflowX: 'auto' }}>
      <table
        style={{
          width: '100%',
          borderCollapse: 'collapse',
          border: `1px solid ${theme.colors.border}`,
          fontSize: 14,
        }}
      >
        <tbody>
          {rows.map((row, rIdx) => {
            const isHeader = hasHeader && rIdx === 0;
            return (
              <tr
                key={`${props.block.id}-r-${rIdx}`}
                style={{
                  backgroundColor: isHeader ? theme.colors.surface : 'transparent',
                }}
              >
                {row.map((cell, cIdx) => (
                  <td
                    key={`${props.block.id}-c-${rIdx}-${cIdx}`}
                    style={{
                      border: `1px solid ${theme.colors.border}`,
                      padding: '6px 10px',
                      minWidth: 120,
                    }}
                  >
                    {!props.readOnly ? (
                      <input
                        type="text"
                        value={cell}
                        onChange={(ev) => {
                          const copy = rows.map((r) => [...r]);
                          const targetRow = copy[rIdx];
                          if (targetRow) {
                            targetRow[cIdx] = ev.target.value;
                            commitTable(cols, copy);
                          }
                        }}
                        style={{
                          width: '100%',
                          border: 'none',
                          background: 'transparent',
                          color: theme.colors.textPrimary,
                          fontWeight: isHeader ? 600 : 400,
                          fontSize: 14,
                          outline: 'none',
                        }}
                      />
                    ) : (
                      <span style={{ fontWeight: isHeader ? 600 : 400 }}>{cell}</span>
                    )}
                  </td>
                ))}
              </tr>
            );
          })}
        </tbody>
      </table>
      {!props.readOnly ? (
        <div style={{ display: 'flex', gap: 10, marginTop: 6 }}>
          <button
            type="button"
            onClick={() => {
              if (rows.length < 512) {
                commitTable(cols, [...rows, Array.from({ length: cols }, () => '')]);
              }
            }}
            style={{
              border: 'none',
              background: 'transparent',
              color: theme.colors.textMuted,
              fontSize: 12,
              cursor: 'pointer',
              padding: 0,
            }}
          >
            + Row
          </button>
          <button
            type="button"
            onClick={() => {
              if (cols < 32) {
                const nextCols = cols + 1;
                commitTable(
                  nextCols,
                  rows.map((r, i) => [...r, hasHeader && i === 0 ? `Column ${nextCols}` : '']),
                );
              }
            }}
            style={{
              border: 'none',
              background: 'transparent',
              color: theme.colors.textMuted,
              fontSize: 12,
              cursor: 'pointer',
              padding: 0,
            }}
          >
            + Column
          </button>
        </div>
      ) : null}
    </div>
  );
});

