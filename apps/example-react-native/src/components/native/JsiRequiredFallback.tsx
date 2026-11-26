import { Text, View } from 'react-native';
import { EXTENSION_ABI_VERSION, PUBLIC_API_VERSION } from '@ravz/react-native';
import type { EditorTheme } from '@ravz/react-native';

export interface JsiRequiredFallbackProps {
  readonly detail: string;
  readonly theme: EditorTheme;
}

export function JsiRequiredFallback({ detail, theme }: JsiRequiredFallbackProps) {
  return (
    <View style={{ flex: 1, padding: 24, justifyContent: 'center', gap: 14 }}>
      <Text style={{ fontSize: 20, fontWeight: '700', color: theme.colors.textPrimary }}>
        Ravz SDK Native JSI Binding Required
      </Text>
      <Text style={{ fontSize: 14, color: theme.colors.textSecondary }}>{detail}</Text>
      <Text style={{ fontSize: 12, color: theme.colors.textMuted }}>
        Public API v{PUBLIC_API_VERSION} · Ext ABI v{EXTENSION_ABI_VERSION}
      </Text>
    </View>
  );
}
