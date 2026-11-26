import { memo } from 'react';
import { Pressable, ScrollView, Text, View } from 'react-native';
import { useToolbarState } from '../store/hooks';
import type { EditorStore } from '../store/EditorStore';
import { useEditorTheme } from '../theme/ThemeContext';
import type { CommandInput, MarkKindName, ToolbarSnapshot } from '../types/wire';

/** Custom item added to {@link FormattingToolbar}. */
export interface ToolbarItemSpec {
  readonly id: string;
  readonly label: string;
  readonly accessibilityLabel?: string | undefined;
  readonly command: CommandInput;
  readonly isActive?: ((toolbar: ToolbarSnapshot) => boolean) | undefined;
  readonly isDisabled?: ((toolbar: ToolbarSnapshot) => boolean) | undefined;
}

export interface FormattingToolbarProps {
  readonly store: EditorStore;
  readonly dispatchCommand: (cmd: CommandInput) => void;
  readonly customItems?: readonly ToolbarItemSpec[] | undefined;
  readonly onOpenSlashMenu?: (() => void) | undefined;
}

const MARK_ITEMS: ReadonlyArray<{ mark: MarkKindName; label: string }> = [
  { mark: 'bold', label: 'B' },
  { mark: 'italic', label: 'I' },
  { mark: 'underline', label: 'U' },
  { mark: 'strikethrough', label: 'S' },
  { mark: 'code', label: '</>' },
];

export const FormattingToolbar = memo(function FormattingToolbar(props: FormattingToolbarProps) {
  const { store, dispatchCommand, customItems, onOpenSlashMenu } = props;
  const theme = useEditorTheme();
  const toolbar = useToolbarState(store);

  if (toolbar.mode === 'readOnly') {
    return null;
  }

  const partialMarks = toolbar.partialMarks ?? [];

  return (
    <View
      style={{
        height: theme.toolbar.height,
        borderTopWidth: 1,
        borderColor: theme.colors.border,
        backgroundColor: theme.colors.surfaceElevated,
        paddingHorizontal: theme.spacing.sm,
      }}
    >
      <ScrollView horizontal showsHorizontalScrollIndicator={false} keyboardShouldPersistTaps="handled">
        <View style={{ flexDirection: 'row', alignItems: 'center', gap: theme.spacing.xs }}>
          {MARK_ITEMS.map((item) => {
            const active = toolbar.activeMarks.some((m) => m.type === item.mark);
            const partial = !active && partialMarks.some((m) => m.type === item.mark);
            return (
              <Pressable
                key={item.mark}
                accessibilityRole="button"
                accessibilityLabel={`Toggle ${item.mark}`}
                accessibilityState={{ selected: active }}
                onPress={() => dispatchCommand({ type: 'ToggleMark', mark: item.mark })}
                style={{
                  paddingHorizontal: theme.spacing.sm,
                  paddingVertical: theme.spacing.xs,
                  borderRadius: theme.radii.sm,
                  backgroundColor: active ? theme.toolbar.activeItemBg : 'transparent',
                  borderBottomWidth: partial ? 2 : 0,
                  borderBottomColor: theme.colors.accent,
                }}
              >
                <Text
                  style={{
                    color: active || partial ? theme.colors.accent : theme.toolbar.inactiveItemText,
                    fontWeight: '700',
                    fontSize: 14,
                  }}
                >
                  {item.label}
                </Text>
              </Pressable>
            );
          })}
          <Pressable
            accessibilityRole="button"
            accessibilityLabel="Highlight yellow"
            onPress={() => {
              const hasHighlight = toolbar.activeMarks.some((m) => m.type === 'highlight');
              dispatchCommand(
                hasHighlight
                  ? { type: 'RemoveMark', mark: 'highlight' }
                  : { type: 'ApplyMark', mark: { type: 'highlight', color: 'yellow' } },
              );
            }}
            style={{
              paddingHorizontal: theme.spacing.sm,
              paddingVertical: theme.spacing.xs,
              borderRadius: theme.radii.sm,
              backgroundColor: toolbar.activeMarks.some((m) => m.type === 'highlight')
                ? theme.toolbar.activeItemBg
                : 'transparent',
            }}
          >
            <Text style={{ color: theme.toolbar.inactiveItemText, fontWeight: '600', fontSize: 13 }}>
              A🖍
            </Text>
          </Pressable>
          {customItems?.map((item) => {
            const active = item.isActive ? item.isActive(toolbar) : false;
            const disabled = item.isDisabled ? item.isDisabled(toolbar) : false;
            return (
              <Pressable
                key={item.id}
                disabled={disabled}
                accessibilityRole="button"
                accessibilityLabel={item.accessibilityLabel ?? item.label}
                accessibilityState={{ selected: active, disabled }}
                onPress={() => dispatchCommand(item.command)}
                style={{
                  paddingHorizontal: theme.spacing.sm,
                  paddingVertical: theme.spacing.xs,
                  borderRadius: theme.radii.sm,
                  backgroundColor: active ? theme.toolbar.activeItemBg : 'transparent',
                }}
              >
                <Text
                  style={{
                    color: disabled
                      ? theme.colors.textMuted
                      : active
                        ? theme.colors.accent
                        : theme.toolbar.inactiveItemText,
                    fontWeight: '600',
                    fontSize: 13,
                  }}
                >
                  {item.label}
                </Text>
              </Pressable>
            );
          })}
          {onOpenSlashMenu ? (
            <Pressable
              accessibilityRole="button"
              accessibilityLabel="Insert block menu"
              onPress={onOpenSlashMenu}
              style={{
                paddingHorizontal: theme.spacing.sm,
                paddingVertical: theme.spacing.xs,
                borderRadius: theme.radii.sm,
              }}
            >
              <Text style={{ color: theme.colors.textSecondary, fontSize: 14 }}>/</Text>
            </Pressable>
          ) : null}
          <Pressable
            disabled={!toolbar.canUndo}
            accessibilityRole="button"
            accessibilityLabel="Undo"
            onPress={() => dispatchCommand({ type: 'Undo' })}
            style={{ paddingHorizontal: theme.spacing.sm, paddingVertical: theme.spacing.xs }}
          >
            <Text
              style={{
                color: toolbar.canUndo ? theme.colors.textPrimary : theme.colors.textMuted,
                fontSize: 14,
              }}
            >
              ↶
            </Text>
          </Pressable>
          <Pressable
            disabled={!toolbar.canRedo}
            accessibilityRole="button"
            accessibilityLabel="Redo"
            onPress={() => dispatchCommand({ type: 'Redo' })}
            style={{ paddingHorizontal: theme.spacing.sm, paddingVertical: theme.spacing.xs }}
          >
            <Text
              style={{
                color: toolbar.canRedo ? theme.colors.textPrimary : theme.colors.textMuted,
                fontSize: 14,
              }}
            >
              ↷
            </Text>
          </Pressable>
        </View>
      </ScrollView>
    </View>
  );
});
