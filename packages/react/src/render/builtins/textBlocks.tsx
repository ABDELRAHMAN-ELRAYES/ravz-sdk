import { memo } from 'react';
import { computeWritingDirection } from '../../adapter/SelectionCoordinator';
import { RichTextEditableBlock } from '../../dom/RichTextEditableBlock';
import { useEditorTheme } from '../../theme/ThemeContext';
import type { BlockRendererProps } from '../BlockRendererRegistry';

export const ParagraphBlock = memo(function ParagraphBlock(props: BlockRendererProps) {
  return (
    <RichTextEditableBlock
      block={props.block}
      editor={props.editor}
      clipboard={props.clipboard}
      interactions={props.interactions}
      keymapResolver={props.keymapResolver}
      inlineRenderers={props.inlineRenderers}
      readOnly={props.readOnly}
      isFocusBlock={props.isFocusBlock}
      placeholder={props.isFocusBlock ? "Type '/' for commands, or '@' to mention..." : undefined}
      onLinkPress={props.onLinkPress}
      onNavigateAdjacentBlock={props.onNavigateAdjacentBlock}
    />
  );
});

export const HeadingBlock = memo(function HeadingBlock(props: BlockRendererProps) {
  const theme = useEditorTheme();
  const level =
    typeof props.block.properties.level === 'number' ? props.block.properties.level : 1;
  const fontSize =
    level === 1
      ? 30
      : level === 2
        ? 24
        : 19;
  const lineHeight =
    level === 1
      ? '38px'
      : level === 2
        ? '31px'
        : '26px';
  const topMargin = level === 1 ? 18 : level === 2 ? 14 : 10;

  return (
    <div style={{ marginTop: props.siblingIndex === 0 ? 0 : topMargin }}>
      <RichTextEditableBlock
        block={props.block}
        editor={props.editor}
        clipboard={props.clipboard}
        interactions={props.interactions}
        keymapResolver={props.keymapResolver}
        inlineRenderers={props.inlineRenderers}
        readOnly={props.readOnly}
        isFocusBlock={props.isFocusBlock}
        role="heading"
        ariaLevel={level}
        placeholder={`Heading ${level}`}
        style={{
          fontSize,
          lineHeight,
          fontWeight: 650,
          letterSpacing: level === 1 ? '-0.02em' : '-0.01em',
        }}
        onLinkPress={props.onLinkPress}
        onNavigateAdjacentBlock={props.onNavigateAdjacentBlock}
      />
    </div>
  );
});


export const QuoteBlock = memo(function QuoteBlock(props: BlockRendererProps) {
  const theme = useEditorTheme();
  const dir = computeWritingDirection(props.block.plainText);

  return (
    <blockquote
      dir={dir === 'auto' ? undefined : dir}
      style={{
        margin: '2px 0',
        borderInlineStart: `3px solid ${theme.colors.textPrimary}`,
        paddingInlineStart: 14,
      }}
    >
      <RichTextEditableBlock
        block={props.block}
        editor={props.editor}
        clipboard={props.clipboard}
        interactions={props.interactions}
        keymapResolver={props.keymapResolver}
        inlineRenderers={props.inlineRenderers}
        readOnly={props.readOnly}
        isFocusBlock={props.isFocusBlock}
        placeholder="Empty quote"
        style={{ color: theme.colors.textSecondary }}
        onLinkPress={props.onLinkPress}
        onNavigateAdjacentBlock={props.onNavigateAdjacentBlock}
      />
      {props.renderChildren(props.block.id, props.depth + 1)}
    </blockquote>
  );
});

