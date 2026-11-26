import { memo } from 'react';
import { Pressable, Text, View } from 'react-native';
import { buildBlockAccessibilityProps } from '../../adapter/AccessibilityProps';
import { computeWritingDirection } from '../../adapter/SelectionCoordinator';
import { useSelection } from '../../store/hooks';
import { useEditorTheme } from '../../theme/ThemeContext';
import type { BlockRendererProps } from '../BlockRendererRegistry';
import { RichTextView } from '../RichTextView';

export const BulletedListItemBlock = memo(function BulletedListItemBlock(props: BlockRendererProps) {
  const theme = useEditorTheme();
  const sel = useSelection(props.store);
  const dir = computeWritingDirection(props.block.plainText);
  return (
    <View>
      <View
        style={{
          flexDirection: dir === 'rtl' ? 'row-reverse' : 'row',
          alignItems: 'flex-start',
        }}
      >
        <Text
          style={{
            width: 20,
            textAlign: 'center',
            color: theme.colors.textSecondary,
            fontSize: theme.typography.bodySize,
            lineHeight: theme.typography.bodyLineHeight,
          }}
        >
          •
        </Text>
        <View style={{ flex: 1 }}>
          <RichTextView
            block={props.block}
            selection={sel}
            adapter={props.adapter}
            inlineRenderers={props.inlineRenderers}
            readOnly={props.readOnly}
            placeholder="List"
            onLinkPress={props.onLinkPress}
          />
        </View>
      </View>
      {props.renderChildren(props.block.id, props.depth + 1) as null}
    </View>
  );
});

export const NumberedListItemBlock = memo(function NumberedListItemBlock(props: BlockRendererProps) {
  const theme = useEditorTheme();
  const sel = useSelection(props.store);
  const dir = computeWritingDirection(props.block.plainText);
  const displayNumber =
    props.numberedRunIndex ??
    (typeof props.block.properties.start === 'number'
      ? props.block.properties.start
      : props.siblingIndex + 1);

  return (
    <View>
      <View
        style={{
          flexDirection: dir === 'rtl' ? 'row-reverse' : 'row',
          alignItems: 'flex-start',
        }}
      >
        <Text
          style={{
            minWidth: 22,
            marginRight: dir === 'rtl' ? 0 : 4,
            marginLeft: dir === 'rtl' ? 4 : 0,
            textAlign: dir === 'rtl' ? 'left' : 'right',
            color: theme.colors.textSecondary,
            fontSize: theme.typography.bodySize,
            lineHeight: theme.typography.bodyLineHeight,
          }}
        >
          {displayNumber}.
        </Text>
        <View style={{ flex: 1 }}>
          <RichTextView
            block={props.block}
            selection={sel}
            adapter={props.adapter}
            inlineRenderers={props.inlineRenderers}
            readOnly={props.readOnly}
            placeholder="List"
            onLinkPress={props.onLinkPress}
          />
        </View>
      </View>
      {props.renderChildren(props.block.id, props.depth + 1) as null}
    </View>
  );
});

export const ToDoListItemBlock = memo(function ToDoListItemBlock(props: BlockRendererProps) {
  const theme = useEditorTheme();
  const sel = useSelection(props.store);
  const checked = props.block.properties.checked === true;
  const dir = computeWritingDirection(props.block.plainText);
  const a11y = buildBlockAccessibilityProps(props.block, false);

  return (
    <View>
      <View
        style={{
          flexDirection: dir === 'rtl' ? 'row-reverse' : 'row',
          alignItems: 'flex-start',
        }}
      >
        <Pressable
          disabled={props.readOnly}
          accessibilityRole={a11y.accessibilityRole}
          accessibilityState={a11y.accessibilityState}
          accessibilityLabel={a11y.accessibilityLabel}
          onPress={() => props.dispatchCommand({ type: 'ToggleTodo', blockId: props.block.id })}
          style={{
            width: 18,
            height: 18,
            marginTop: 3,
            marginRight: dir === 'rtl' ? 0 : theme.spacing.sm,
            marginLeft: dir === 'rtl' ? theme.spacing.sm : 0,
            borderRadius: theme.radii.sm,
            borderWidth: 1.5,
            borderColor: checked ? theme.colors.accent : theme.colors.border,
            backgroundColor: checked ? theme.colors.accent : 'transparent',
            alignItems: 'center',
            justifyContent: 'center',
          }}
        >
          {checked ? <Text style={{ color: theme.colors.accentText, fontSize: 11 }}>✓</Text> : null}
        </Pressable>
        <View style={{ flex: 1 }}>
          <RichTextView
            block={props.block}
            selection={sel}
            adapter={props.adapter}
            inlineRenderers={props.inlineRenderers}
            readOnly={props.readOnly}
            placeholder="To-do"
            textStyle={
              checked
                ? { color: theme.colors.textMuted, textDecorationLine: 'line-through' }
                : undefined
            }
            onLinkPress={props.onLinkPress}
          />
        </View>
      </View>
      {props.renderChildren(props.block.id, props.depth + 1) as null}
    </View>
  );
});
