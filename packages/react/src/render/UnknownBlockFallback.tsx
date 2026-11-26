import { memo } from 'react';
import { useEditorTheme } from '../theme/ThemeContext';
import type { BlockRendererProps } from './BlockRendererRegistry';

/**
 * Calm, non-destructive preserved block banner (`RC-10`, `§7.3`):
 * displays unknown extension blocks cleanly without error styling and preserves
 * all properties, rich text, and child blocks intact on export.
 */
export const UnknownBlockFallback = memo(function UnknownBlockFallback(props: BlockRendererProps) {
  const { block, readOnly, dispatchCommand } = props;
  const theme = useEditorTheme();

  return (
    <div
      role="region"
      aria-label={`Preserved custom block ${block.blockType}`}
      data-ravz-unknown-block={block.blockType}
      style={{
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'space-between',
        gap: 12,
        padding: '10px 14px',
        borderRadius: theme.radii.md,
        border: `1px dashed ${theme.colors.border}`,
        backgroundColor: theme.colors.surface,
        color: theme.colors.textSecondary,
        fontSize: 13,
      }}
    >
      <div style={{ minWidth: 0 }}>
        <div style={{ fontWeight: 500, color: theme.colors.textSecondary }}>
          <span style={{ opacity: 0.7, marginInlineEnd: 6 }}>◇</span>
          <code style={{ fontFamily: theme.typography.monoFontFamily, fontSize: 12 }}>
            {block.blockType}
          </code>
          {block.plainText ? (
            <span style={{ color: theme.colors.textMuted }}> — {block.plainText}</span>
          ) : null}
        </div>
        <div style={{ fontSize: 11, color: theme.colors.textMuted, marginTop: 2 }}>
          Extension not registered in this host · data preserved intact on export
        </div>
      </div>
      {!readOnly ? (
        <button
          type="button"
          aria-label={`Remove block ${block.blockType}`}
          onClick={() => dispatchCommand({ type: 'DeleteBlocks', blockIds: [block.id] })}
          style={{
            border: `1px solid ${theme.colors.border}`,
            background: 'transparent',
            color: theme.colors.textMuted,
            borderRadius: theme.radii.sm,
            padding: '4px 8px',
            fontSize: 12,
            cursor: 'pointer',
          }}
        >
          Remove
        </button>
      ) : null}
    </div>
  );
});
