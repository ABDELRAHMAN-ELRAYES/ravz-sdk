import { Text } from 'react-native';
import type { InlineRendererProps } from '@ravz/react-native';

export function TallyBadgePill(props: InlineRendererProps) {
  const label = typeof props.attrs.label === 'string' ? props.attrs.label : '@tag';
  return (
    <Text
      style={{
        backgroundColor: props.theme.colors.selectionFill,
        color: props.theme.colors.accent,
        fontWeight: '600',
        paddingHorizontal: 4,
        borderRadius: props.theme.radii.sm,
      }}
    >
      {label}
    </Text>
  );
}
