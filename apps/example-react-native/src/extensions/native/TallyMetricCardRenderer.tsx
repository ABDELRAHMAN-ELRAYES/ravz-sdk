import { Pressable, Text, View } from 'react-native';
import type { CustomBlockRendererProps } from '@ravz/react-native';

export function TallyMetricCardRenderer(props: CustomBlockRendererProps) {
  const { block, readOnly, theme, actions } = props;
  const label = typeof block.properties.label === 'string' ? block.properties.label : 'Metric';
  const score = typeof block.properties.score === 'number' ? block.properties.score : 0;
  const trend = block.properties.trend === 'down' ? 'down' : 'up';

  return (
    <View
      accessible
      accessibilityRole="summary"
      accessibilityLabel={`${label} metric score ${score} trend ${trend}`}
      style={{
        padding: theme.spacing.md,
        borderRadius: theme.radii.md,
        borderWidth: 1,
        borderColor: theme.colors.border,
        backgroundColor: theme.colors.surfaceElevated,
      }}
    >
      <View style={{ flexDirection: 'row', justifyContent: 'space-between', alignItems: 'center' }}>
        <Text style={{ color: theme.colors.textSecondary, fontSize: theme.typography.captionSize }}>
          {label}
        </Text>
        <Pressable
          disabled={readOnly}
          accessibilityRole="button"
          accessibilityLabel="Toggle metric trend"
          onPress={() =>
            actions.updateProperties({
              trend: trend === 'up' ? 'down' : 'up',
              score: Math.round((score + 1.5) * 100) / 100,
            })
          }
          style={{
            paddingHorizontal: theme.spacing.sm,
            paddingVertical: theme.spacing.xs,
            borderRadius: theme.radii.pill,
            backgroundColor: theme.colors.selectionFill,
          }}
        >
          <Text style={{ color: theme.colors.accent, fontSize: theme.typography.captionSize }}>
            {trend === 'up' ? '▲ Up' : '▼ Down'}
          </Text>
        </Pressable>
      </View>
      <Text style={{ color: theme.colors.textPrimary, fontSize: theme.typography.h2Size, fontWeight: '700' }}>
        {score.toFixed(1)}%
      </Text>
      {block.plainText ? (
        <Text style={{ color: theme.colors.textSecondary, fontSize: theme.typography.bodySize }}>
          {block.plainText}
        </Text>
      ) : null}
    </View>
  );
}
