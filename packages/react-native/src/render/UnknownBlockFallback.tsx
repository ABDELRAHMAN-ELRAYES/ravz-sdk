import { memo } from 'react';
import { Pressable, Text, View } from 'react-native';
import { useEditorTheme } from '../theme/ThemeContext';
import type { BlockRendererProps } from './BlockRendererRegistry';

/**
 * Calm, non-destructive preserved block banner (`RND-002`, `ADR-R08`, `RC-10`).
 * Unknown blocks preserve their properties, content, and children intact across exports.
 */
export const UnknownBlockFallback = memo(function UnknownBlockFallback(props: BlockRendererProps) {
  const { block, readOnly, dispatchCommand } = props;
  const theme = useEditorTheme();
  return (
    <View
      accessible
      accessibilityRole="summary"
      accessibilityLabel={`Preserved custom block ${block.blockType}`}
      style={{
        paddingHorizontal: theme.spacing.md,
        paddingVertical: theme.spacing.sm,
        borderRadius: theme.radii.md,
        borderWidth: 1,
        borderColor: theme.colors.border,
        backgroundColor: theme.colors.surface,
        flexDirection: 'row',
        justifyContent: 'space-between',
        alignItems: 'center',
      }}
    >
      <View style={{ flex: 1 }}>
        <Text style={{ color: theme.colors.textSecondary, fontWeight: '500', fontSize: 13 }}>
          ◇ {block.blockType}
          {block.plainText ? ` — ${block.plainText}` : ''}
        </Text>
        <Text style={{ color: theme.colors.textMuted, fontSize: 11 }}>
          Unregistered extension block · preserved intact on export
        </Text>
      </View>
      {!readOnly ? (
        <Pressable
          accessibilityRole="button"
          accessibilityLabel={`Remove block ${block.blockType}`}
          onPress={() => dispatchCommand({ type: 'DeleteBlocks', blockIds: [block.id] })}
          style={{
            paddingHorizontal: theme.spacing.sm,
            paddingVertical: 4,
            borderRadius: theme.radii.sm,
          }}
        >
          <Text style={{ color: theme.colors.textMuted, fontSize: 12 }}>Remove</Text>
        </Pressable>
      ) : null}
    </View>
  );
});
