import { memo } from 'react';
import { Pressable, ScrollView, Text, View } from 'react-native';
import { useEditorTheme } from '../theme/ThemeContext';
import type { BlockIdString, CommandInput } from '../types/wire';

/** Custom block action entry rendered in {@link BlockActionsMenu}. */
export interface BlockActionItem {
  readonly id: string;
  readonly label: string;
  readonly danger?: boolean | undefined;
  readonly createCommand: (blockId: BlockIdString) => CommandInput;
}

export interface BlockActionsMenuProps {
  readonly blockId: BlockIdString | null;
  readonly convertibleTargets?: readonly string[] | undefined;
  readonly customActions?: readonly BlockActionItem[] | undefined;
  readonly onDispatch: (cmd: CommandInput) => void;
  readonly onClose: () => void;
}

const TURN_INTO_LABELS: Readonly<
  Record<string, { label: string; properties?: Record<string, boolean | number | string> }>
> = {
  'core.paragraph': { label: 'Turn into Text' },
  'core.heading': { label: 'Turn into Heading 2', properties: { level: 2 } },
  'core.bullet_list_item': { label: 'Turn into Bulleted list' },
  'core.numbered_list_item': { label: 'Turn into Numbered list' },
  'core.todo_item': { label: 'Turn into To-do item' },
  'core.quote': { label: 'Turn into Quote' },
  'core.callout': { label: 'Turn into Callout', properties: { tone: 'info', icon: '💡' } },
  'core.toggle': { label: 'Turn into Toggle' },
  'core.code': { label: 'Turn into Code block', properties: { language: 'typescript' } },
};

export const BlockActionsMenu = memo(function BlockActionsMenu(props: BlockActionsMenuProps) {
  const { blockId, convertibleTargets, customActions, onDispatch, onClose } = props;
  const theme = useEditorTheme();
  if (!blockId) return null;

  const turnIntoActions: Array<{ id: string; label: string; cmd: CommandInput }> = [];
  const targets = convertibleTargets ?? ['core.paragraph', 'core.heading', 'core.todo_item', 'core.bullet_list_item', 'core.quote'];
  for (const target of targets) {
    const spec = TURN_INTO_LABELS[target];
    if (spec) {
      turnIntoActions.push({
        id: `turn-${target}`,
        label: spec.label,
        cmd: {
          type: 'ChangeBlockType',
          blockId,
          newType: target,
          ...(spec.properties ? { newProperties: spec.properties } : {}),
          childPolicy: 'LiftToParent',
        },
      });
    }
  }

  const builtins: Array<{ id: string; label: string; cmd: CommandInput; danger?: boolean }> = [
    { id: 'duplicate', label: 'Duplicate', cmd: { type: 'DuplicateBlocks', blockIds: [blockId] } },
    { id: 'moveUp', label: 'Move up', cmd: { type: 'MoveBlockUp', blockId } },
    { id: 'moveDown', label: 'Move down', cmd: { type: 'MoveBlockDown', blockId } },
    { id: 'indent', label: 'Indent', cmd: { type: 'IndentBlock', blockId } },
    { id: 'outdent', label: 'Outdent', cmd: { type: 'OutdentBlock', blockId } },
    ...turnIntoActions,
    { id: 'delete', label: 'Delete', cmd: { type: 'DeleteBlocks', blockIds: [blockId] }, danger: true },
  ];

  const customs = (customActions ?? []).map((item) => ({
    id: item.id,
    label: item.label,
    cmd: item.createCommand(blockId),
    danger: item.danger === true,
  }));
  const actions = [...builtins, ...customs];

  return (
    <View
      style={{
        backgroundColor: theme.colors.surfaceElevated,
        borderWidth: 1,
        borderColor: theme.colors.border,
        borderRadius: theme.radii.md,
        maxHeight: 280,
        padding: theme.spacing.xs,
      }}
    >
      <ScrollView keyboardShouldPersistTaps="handled">
        {actions.map((a) => (
          <Pressable
            key={a.id}
            accessibilityRole="button"
            accessibilityLabel={a.label}
            onPress={() => {
              onDispatch(a.cmd);
              onClose();
            }}
            style={{
              paddingHorizontal: theme.spacing.sm,
              paddingVertical: theme.spacing.xs,
              borderRadius: theme.radii.sm,
            }}
          >
            <Text
              style={{
                color: a.danger ? theme.colors.danger : theme.colors.textPrimary,
                fontSize: 14,
              }}
            >
              {a.label}
            </Text>
          </Pressable>
        ))}
      </ScrollView>
    </View>
  );
});
