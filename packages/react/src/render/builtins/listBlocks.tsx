import { memo } from 'react';
import { computeWritingDirection } from '../../adapter/SelectionCoordinator';
import { RichTextEditableBlock } from '../../dom/RichTextEditableBlock';
import { useEditorTheme } from '../../theme/ThemeContext';
import type { BlockRendererProps } from '../BlockRendererRegistry';

export const BulletedListItemBlock = memo(function BulletedListItemBlock(props: BlockRendererProps) {
  const theme = useEditorTheme();
  const dir = computeWritingDirection(props.block.plainText);
  return (
    <div dir={dir === 'auto' ? undefined : dir}>
      <div style={{ display: 'flex', alignItems: 'flex-start', gap: 8 }}>
        <span
          aria-hidden="true"
          style={{
            width: 18,
            flexShrink: 0,
            textAlign: 'center',
            color: theme.colors.textSecondary,
            lineHeight: `${theme.typography.bodyLineHeight}px`,
            userSelect: 'none',
            fontSize: 18,
          }}
        >
          •
        </span>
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
            placeholder="List"
            onLinkPress={props.onLinkPress}
            onNavigateAdjacentBlock={props.onNavigateAdjacentBlock}
          />
        </div>
      </div>
      {props.renderChildren(props.block.id, props.depth + 1)}
    </div>
  );
});

export const NumberedListItemBlock = memo(function NumberedListItemBlock(props: BlockRendererProps) {
  const theme = useEditorTheme();
  const dir = computeWritingDirection(props.block.plainText);
  const displayNum =
    props.numberedRunIndex ??
    (typeof props.block.properties.start === 'number'
      ? props.block.properties.start
      : props.siblingIndex + 1);

  return (
    <div dir={dir === 'auto' ? undefined : dir}>
      <div style={{ display: 'flex', alignItems: 'flex-start', gap: 8 }}>
        <span
          aria-hidden="true"
          style={{
            minWidth: 20,
            flexShrink: 0,
            textAlign: 'end',
            color: theme.colors.textSecondary,
            lineHeight: `${theme.typography.bodyLineHeight}px`,
            fontVariantNumeric: 'tabular-nums',
            userSelect: 'none',
          }}
        >
          {displayNum}.
        </span>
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
            placeholder="List"
            onLinkPress={props.onLinkPress}
            onNavigateAdjacentBlock={props.onNavigateAdjacentBlock}
          />
        </div>
      </div>
      {props.renderChildren(props.block.id, props.depth + 1)}
    </div>
  );
});

export const ToDoListItemBlock = memo(function ToDoListItemBlock(props: BlockRendererProps) {
  const theme = useEditorTheme();
  const checked = props.block.properties.checked === true;
  const dir = computeWritingDirection(props.block.plainText);

  return (
    <div dir={dir === 'auto' ? undefined : dir}>
      <div style={{ display: 'flex', alignItems: 'flex-start', gap: 9 }}>
        <button
          type="button"
          role="checkbox"
          aria-checked={checked}
          aria-label={props.block.plainText || 'To-do checkbox'}
          disabled={props.readOnly}
          onMouseDown={(ev) => ev.preventDefault()}
          onClick={() => props.dispatchCommand({ type: 'ToggleTodo', blockId: props.block.id })}
          style={{
            width: 17,
            height: 17,
            marginTop: 3.5,
            flexShrink: 0,
            borderRadius: 4,
            border: `1.5px solid ${checked ? theme.colors.accent : theme.colors.textMuted}`,
            backgroundColor: checked ? theme.colors.accent : 'transparent',
            color: theme.colors.accentText,
            display: 'inline-flex',
            alignItems: 'center',
            justifyContent: 'center',
            cursor: props.readOnly ? 'default' : 'pointer',
            padding: 0,
            fontSize: 11,
            fontWeight: 700,
            transition: 'background-color 120ms ease, border-color 120ms ease',
          }}
        >
          {checked ? '✓' : ''}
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
            placeholder="To-do"
            style={
              checked
                ? { color: theme.colors.textMuted, textDecoration: 'line-through' }
                : undefined
            }
            onLinkPress={props.onLinkPress}
            onNavigateAdjacentBlock={props.onNavigateAdjacentBlock}
          />
        </div>
      </div>
      {props.renderChildren(props.block.id, props.depth + 1)}
    </div>
  );
});

