import { memo } from 'react';
import { Pressable, ScrollView, Text, View } from 'react-native';
import { useEditorTheme } from '../theme/ThemeContext';
import type { CommandInput } from '../types/wire';
import { BUILTIN_SLASH_ITEMS, filterSlashItems } from './slashItems';
import type { SlashCommandItem } from './slashItems';

export { BUILTIN_SLASH_ITEMS, filterSlashItems } from './slashItems';
export type { SlashCommandItem } from './slashItems';

export interface SlashCommandMenuProps {
  readonly visible: boolean;
  readonly query: string;
  readonly customItems?: readonly SlashCommandItem[] | undefined;
  readonly onSelect: (cmd: CommandInput) => void;
  readonly onSelectItem?: ((item: SlashCommandItem) => void) | undefined;
  readonly onClose: () => void;
}

export const SlashCommandMenu = memo(function SlashCommandMenu(props: SlashCommandMenuProps) {
  const { visible, query, customItems, onSelect, onSelectItem, onClose } = props;
  const theme = useEditorTheme();
  if (!visible) return null;

  const allItems = customItems ? [...BUILTIN_SLASH_ITEMS, ...customItems] : BUILTIN_SLASH_ITEMS;
  const filtered = filterSlashItems(allItems, query);

  return (
    <View
      style={{
        backgroundColor: theme.colors.surfaceElevated,
        borderWidth: 1,
        borderColor: theme.colors.border,
        borderRadius: theme.radii.md,
        maxHeight: 260,
        padding: theme.spacing.xs,
      }}
    >
      <ScrollView keyboardShouldPersistTaps="handled">
        {filtered.length === 0 ? (
          <View style={{ padding: theme.spacing.sm }}>
            <Text style={{ color: theme.colors.textMuted, fontSize: 13 }}>No matching blocks</Text>
          </View>
        ) : (
          filtered.map((item) => (
            <Pressable
              key={item.id}
              accessibilityRole="button"
              accessibilityLabel={`Insert ${item.label}`}
              onPress={() => {
                if (onSelectItem) {
                  onSelectItem(item);
                } else {
                  onSelect(item.command);
                }
                onClose();
              }}
              style={{
                paddingHorizontal: theme.spacing.sm,
                paddingVertical: theme.spacing.xs,
                borderRadius: theme.radii.sm,
                flexDirection: 'row',
                alignItems: 'center',
                gap: theme.spacing.sm,
              }}
            >
              <View
                style={{
                  width: 28,
                  height: 28,
                  borderRadius: theme.radii.sm,
                  backgroundColor: theme.colors.surface,
                  borderWidth: 1,
                  borderColor: theme.colors.border,
                  alignItems: 'center',
                  justifyContent: 'center',
                }}
              >
                <Text style={{ color: theme.colors.textSecondary, fontSize: 12, fontWeight: '600' }}>
                  {item.icon ?? '•'}
                </Text>
              </View>
              <View style={{ flex: 1 }}>
                <Text style={{ color: theme.colors.textPrimary, fontSize: 14, fontWeight: '500' }}>
                  {item.label}
                </Text>
                {item.description ? (
                  <Text style={{ color: theme.colors.textMuted, fontSize: 11 }}>
                    {item.description}
                  </Text>
                ) : null}
              </View>
            </Pressable>
          ))
        )}
      </ScrollView>
    </View>
  );
});
