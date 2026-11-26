import { memo } from 'react';
import { View } from 'react-native';
import { useEditorTheme } from '../theme/ThemeContext';

export interface DragDropIndicatorProps {
  readonly visible: boolean;
  readonly y: number;
}

export const DragDropIndicator = memo(function DragDropIndicator(props: DragDropIndicatorProps) {
  const theme = useEditorTheme();
  if (!props.visible) return null;
  return (
    <View
      style={{
        position: 'absolute',
        left: 0,
        right: 0,
        top: props.y,
        height: 2,
        backgroundColor: theme.colors.accent,
      }}
    />
  );
});
