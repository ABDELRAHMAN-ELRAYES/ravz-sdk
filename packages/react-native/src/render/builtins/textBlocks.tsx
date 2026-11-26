import { memo } from 'react';
import { Text, View } from 'react-native';
import { buildBlockAccessibilityProps } from '../../adapter/AccessibilityProps';
import { computeWritingDirection } from '../../adapter/SelectionCoordinator';
import { useSelection } from '../../store/hooks';
import { useEditorTheme } from '../../theme/ThemeContext';
import type { BlockRendererProps } from '../BlockRendererRegistry';
import { RichTextView } from '../RichTextView';

export const ParagraphBlock = memo(function ParagraphBlock(props: BlockRendererProps) {
  const sel = useSelection(props.store);
  const isFocused =
    sel.kind === 'collapsed'
      ? sel.blockId === props.block.id
      : sel.kind === 'textRange'
        ? sel.focus.blockId === props.block.id
        : false;
  return (
    <RichTextView
      block={props.block}
      selection={sel}
      adapter={props.adapter}
      inlineRenderers={props.inlineRenderers}
      readOnly={props.readOnly}
      placeholder={isFocused ? "Type '/' for commands" : undefined}
      onLinkPress={props.onLinkPress}
    />
  );
});

export const HeadingBlock = memo(function HeadingBlock(props: BlockRendererProps) {
  const theme = useEditorTheme();
  const sel = useSelection(props.store);
  const level = typeof props.block.properties.level === 'number' ? props.block.properties.level : 1;
  const fontSize =
    level === 1
      ? theme.typography.h1Size
      : level === 2
        ? theme.typography.h2Size
        : theme.typography.h3Size;
  const lineHeight =
    level === 1
      ? theme.typography.h1LineHeight
      : level === 2
        ? theme.typography.h2LineHeight
        : theme.typography.h3LineHeight;
  const a11y = buildBlockAccessibilityProps(props.block, false);

  return (
    <View accessible={false} accessibilityRole={a11y.accessibilityRole} accessibilityLabel={a11y.accessibilityLabel}>
      <RichTextView
        block={props.block}
        selection={sel}
        adapter={props.adapter}
        inlineRenderers={props.inlineRenderers}
        readOnly={props.readOnly}
        placeholder={`Heading ${level}`}
        textStyle={{ fontSize, lineHeight, fontWeight: '700' }}
        onLinkPress={props.onLinkPress}
      />
    </View>
  );
});

export const QuoteBlock = memo(function QuoteBlock(props: BlockRendererProps) {
  const theme = useEditorTheme();
  const sel = useSelection(props.store);
  const dir = computeWritingDirection(props.block.plainText);
  return (
    <View
      style={
        dir === 'rtl'
          ? {
              borderRightWidth: 3,
              borderRightColor: theme.colors.quoteBorder,
              paddingRight: theme.spacing.md,
            }
          : {
              borderLeftWidth: 3,
              borderLeftColor: theme.colors.quoteBorder,
              paddingLeft: theme.spacing.md,
            }
      }
    >
      <RichTextView
        block={props.block}
        selection={sel}
        adapter={props.adapter}
        inlineRenderers={props.inlineRenderers}
        readOnly={props.readOnly}
        placeholder="Empty quote"
        textStyle={{ color: theme.colors.textSecondary }}
        onLinkPress={props.onLinkPress}
      />
      {props.renderChildren(props.block.id, props.depth + 1) as null}
    </View>
  );
});

export const CalloutBlock = memo(function CalloutBlock(props: BlockRendererProps) {
  const theme = useEditorTheme();
  const sel = useSelection(props.store);
  const dir = computeWritingDirection(props.block.plainText);
  const icon = typeof props.block.properties.icon === 'string' ? props.block.properties.icon : '💡';
  return (
    <View
      style={{
        backgroundColor: theme.colors.calloutBg,
        borderRadius: theme.radii.md,
        padding: theme.spacing.md,
      }}
    >
      <View
        style={{
          flexDirection: dir === 'rtl' ? 'row-reverse' : 'row',
          alignItems: 'flex-start',
        }}
      >
        <Text
          style={{
            fontSize: 18,
            marginRight: dir === 'rtl' ? 0 : theme.spacing.sm,
            marginLeft: dir === 'rtl' ? theme.spacing.sm : 0,
          }}
        >
          {icon}
        </Text>
        <View style={{ flex: 1 }}>
          <RichTextView
            block={props.block}
            selection={sel}
            adapter={props.adapter}
            inlineRenderers={props.inlineRenderers}
            readOnly={props.readOnly}
            placeholder="Type something..."
            onLinkPress={props.onLinkPress}
          />
        </View>
      </View>
      {props.renderChildren(props.block.id, props.depth + 1) as null}
    </View>
  );
});
