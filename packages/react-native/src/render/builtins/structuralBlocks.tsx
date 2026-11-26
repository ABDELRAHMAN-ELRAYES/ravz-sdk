import { memo } from 'react';
import { Pressable, ScrollView, Text, TextInput, View } from 'react-native';
import { buildBlockAccessibilityProps } from '../../adapter/AccessibilityProps';
import { computeWritingDirection } from '../../adapter/SelectionCoordinator';
import { useChildIds, useSelection } from '../../store/hooks';
import { useEditorTheme } from '../../theme/ThemeContext';
import type { PropertyValueJson } from '../../types/wire';
import type { BlockRendererProps } from '../BlockRendererRegistry';
import { RichTextView } from '../RichTextView';

export const ToggleBlock = memo(function ToggleBlock(props: BlockRendererProps) {
  const theme = useEditorTheme();
  const sel = useSelection(props.store);
  const childIds = useChildIds(props.store, props.block.id);
  const collapsed = props.block.properties.collapsed_default === true;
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
          onPress={() =>
            props.dispatchCommand({ type: 'ToggleCollapse', blockId: props.block.id })
          }
          style={{
            paddingRight: dir === 'rtl' ? 0 : theme.spacing.xs,
            paddingLeft: dir === 'rtl' ? theme.spacing.xs : 0,
            paddingTop: 2,
          }}
        >
          <Text style={{ color: theme.colors.textSecondary, fontSize: 13 }}>
            {collapsed ? (dir === 'rtl' ? '◀' : '▶') : '▼'}
          </Text>
        </Pressable>
        <View style={{ flex: 1 }}>
          <RichTextView
            block={props.block}
            selection={sel}
            adapter={props.adapter}
            inlineRenderers={props.inlineRenderers}
            readOnly={props.readOnly}
            placeholder="Toggle"
            onLinkPress={props.onLinkPress}
          />
        </View>
      </View>
      {!collapsed ? (
        <View>
          {props.renderChildren(props.block.id, props.depth + 1) as null}
          {!props.readOnly && childIds.length === 0 ? (
            <Pressable
              accessibilityRole="button"
              accessibilityLabel="Add block inside toggle"
              onPress={() =>
                props.dispatchCommand({
                  type: 'InsertChildBlock',
                  parentBlockId: props.block.id,
                  blockType: 'core.paragraph',
                })
              }
              style={{
                paddingLeft: theme.spacing.indentStep,
                paddingVertical: 4,
              }}
            >
              <Text style={{ color: theme.colors.textMuted, fontSize: 13 }}>
                + Empty toggle. Click to add a block inside.
              </Text>
            </Pressable>
          ) : null}
        </View>
      ) : null}
    </View>
  );
});

export const DividerBlock = memo(function DividerBlock(props: BlockRendererProps) {
  const theme = useEditorTheme();
  const a11y = buildBlockAccessibilityProps(props.block, false);
  return (
    <View
      accessible={a11y.accessible}
      accessibilityRole={a11y.accessibilityRole}
      accessibilityLabel={a11y.accessibilityLabel}
      style={{
        height: 1,
        backgroundColor: theme.colors.border,
        marginVertical: theme.spacing.sm,
      }}
    />
  );
});

function extractTableRows(raw: PropertyValueJson | undefined, columns: number): string[][] {
  if (Array.isArray(raw)) {
    const matrix: string[][] = [];
    for (const row of raw) {
      if (Array.isArray(row)) {
        const cells = row.map((cell) => (typeof cell === 'string' ? cell : String(cell ?? '')));
        while (cells.length < columns) cells.push('');
        matrix.push(cells.slice(0, columns));
      }
    }
    if (matrix.length > 0) return matrix;
  }
  return [
    Array.from({ length: columns }, (_, i) => `Column ${i + 1}`),
    Array.from({ length: columns }, () => ''),
  ];
}

export const TableBlock = memo(function TableBlock(props: BlockRendererProps) {
  const theme = useEditorTheme();
  const columns =
    typeof props.block.properties.columns === 'number' && props.block.properties.columns >= 1
      ? props.block.properties.columns
      : 2;
  const hasHeader = props.block.properties.has_header_row !== false;
  const rows = extractTableRows(props.block.properties.rows, columns);
  const a11y = buildBlockAccessibilityProps(props.block, false);

  const updateMatrix = (nextCols: number, nextRows: string[][]) => {
    props.dispatchCommand({
      type: 'UpdateBlockProperties',
      blockId: props.block.id,
      patch: {
        columns: nextCols,
        rows: nextRows,
      },
    });
  };

  return (
    <View
      accessible={a11y.accessible}
      accessibilityRole={a11y.accessibilityRole}
      accessibilityLabel={a11y.accessibilityLabel}
    >
      <ScrollView horizontal showsHorizontalScrollIndicator={false}>
        <View
          style={{
            borderWidth: 1,
            borderColor: theme.colors.border,
            borderRadius: theme.radii.sm,
            overflow: 'hidden',
          }}
        >
          {rows.map((row, rIdx) => {
            const isHeader = hasHeader && rIdx === 0;
            return (
              <View
                key={`${props.block.id}-tr-${rIdx}`}
                style={{
                  flexDirection: 'row',
                  borderBottomWidth: rIdx < rows.length - 1 ? 1 : 0,
                  borderColor: theme.colors.border,
                  backgroundColor: isHeader ? theme.colors.surface : 'transparent',
                }}
              >
                {row.map((cell, cIdx) => (
                  <View
                    key={`${props.block.id}-tc-${rIdx}-${cIdx}`}
                    style={{
                      minWidth: 132,
                      borderRightWidth: cIdx < row.length - 1 ? 1 : 0,
                      borderColor: theme.colors.border,
                      paddingHorizontal: theme.spacing.sm,
                      paddingVertical: theme.spacing.xs,
                    }}
                  >
                    {!props.readOnly ? (
                      <TextInput
                        value={cell}
                        onChangeText={(next: string) => {
                          const cloned = rows.map((r) => [...r]);
                          const targetRow = cloned[rIdx];
                          if (targetRow) {
                            targetRow[cIdx] = next;
                            updateMatrix(columns, cloned);
                          }
                        }}
                        style={{
                          color: theme.colors.textPrimary,
                          fontWeight: isHeader ? '600' : '400',
                          fontSize: 14,
                          padding: 0,
                        }}
                      />
                    ) : (
                      <Text
                        style={{
                          color: theme.colors.textPrimary,
                          fontWeight: isHeader ? '600' : '400',
                          fontSize: 14,
                        }}
                      >
                        {cell}
                      </Text>
                    )}
                  </View>
                ))}
              </View>
            );
          })}
        </View>
      </ScrollView>
      {!props.readOnly ? (
        <View style={{ flexDirection: 'row', gap: theme.spacing.sm, marginTop: theme.spacing.xs }}>
          <Pressable
            accessibilityRole="button"
            accessibilityLabel="Add table row"
            onPress={() => {
              if (rows.length >= 512) return;
              updateMatrix(columns, [...rows, Array.from({ length: columns }, () => '')]);
            }}
          >
            <Text style={{ color: theme.colors.textMuted, fontSize: 12 }}>+ Row</Text>
          </Pressable>
          <Pressable
            accessibilityRole="button"
            accessibilityLabel="Add table column"
            onPress={() => {
              if (columns >= 32) return;
              const nextCols = columns + 1;
              updateMatrix(
                nextCols,
                rows.map((r, idx) => [...r, hasHeader && idx === 0 ? `Column ${nextCols}` : '']),
              );
            }}
          >
            <Text style={{ color: theme.colors.textMuted, fontSize: 12 }}>+ Column</Text>
          </Pressable>
        </View>
      ) : null}
    </View>
  );
});
