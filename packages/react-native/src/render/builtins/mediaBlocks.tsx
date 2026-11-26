import { memo } from 'react';
import { Image, Pressable, Text, TextInput, View } from 'react-native';
import { buildBlockAccessibilityProps, formatFileSize } from '../../adapter/AccessibilityProps';
import { useEditorTheme } from '../../theme/ThemeContext';
import type { BlockRendererProps } from '../BlockRendererRegistry';

function isSafeMediaUri(uri: string | undefined): uri is string {
  if (!uri) return false;
  const lower = uri.trim().toLowerCase();
  return lower.startsWith('https://') || lower.startsWith('http://');
}

export const ImageBlock = memo(function ImageBlock(props: BlockRendererProps) {
  const theme = useEditorTheme();
  const rawUri = typeof props.block.properties.uri === 'string' ? props.block.properties.uri : undefined;
  const width = typeof props.block.properties.width === 'number' ? props.block.properties.width : undefined;
  const height = typeof props.block.properties.height === 'number' ? props.block.properties.height : undefined;
  const aspectRatio =
    typeof props.block.properties.aspect_ratio === 'number' && props.block.properties.aspect_ratio > 0
      ? props.block.properties.aspect_ratio
      : width && height && height > 0
        ? width / height
        : 16 / 9;
  const caption =
    typeof props.block.properties.caption === 'string' ? props.block.properties.caption : '';
  const a11y = buildBlockAccessibilityProps(props.block, false);

  return (
    <View
      accessible={a11y.accessible}
      accessibilityRole={a11y.accessibilityRole}
      accessibilityLabel={a11y.accessibilityLabel}
      style={{
        borderRadius: theme.radii.md,
        overflow: 'hidden',
        backgroundColor: theme.colors.surface,
        borderWidth: 1,
        borderColor: theme.colors.border,
      }}
    >
      {isSafeMediaUri(rawUri) ? (
        <Image
          source={{ uri: rawUri }}
          resizeMode="cover"
          style={{ width: '100%', aspectRatio }}
          accessibilityLabel={a11y.accessibilityLabel}
        />
      ) : (
        <View style={{ width: '100%', aspectRatio, alignItems: 'center', justifyContent: 'center', padding: theme.spacing.md }}>
          <Text style={{ color: theme.colors.textMuted, fontSize: theme.typography.captionSize }}>
            🖼 {a11y.accessibilityLabel}
          </Text>
        </View>
      )}
      {!props.readOnly ? (
        <TextInput
          value={caption}
          placeholder="Add a caption..."
          placeholderTextColor={theme.colors.textMuted}
          onChangeText={(next: string) =>
            props.dispatchCommand({
              type: 'UpdateBlockProperties',
              blockId: props.block.id,
              patch: { caption: next },
            })
          }
          style={{
            padding: theme.spacing.sm,
            color: theme.colors.textSecondary,
            fontSize: theme.typography.captionSize,
          }}
        />
      ) : caption ? (
        <Text
          style={{
            padding: theme.spacing.sm,
            color: theme.colors.textMuted,
            fontSize: theme.typography.captionSize,
          }}
        >
          {caption}
        </Text>
      ) : null}
    </View>
  );
});

export const FileBlock = memo(function FileBlock(props: BlockRendererProps) {
  const theme = useEditorTheme();
  const title =
    typeof props.block.properties.file_name === 'string' && props.block.properties.file_name.length > 0
      ? props.block.properties.file_name
      : typeof props.block.properties.title === 'string' && props.block.properties.title.length > 0
        ? props.block.properties.title
        : 'Attachment';
  const mime =
    typeof props.block.properties.mime === 'string'
      ? props.block.properties.mime
      : 'application/octet-stream';
  const sizeBytes =
    typeof props.block.properties.byte_size === 'number'
      ? props.block.properties.byte_size
      : typeof props.block.properties.size_bytes === 'number'
        ? props.block.properties.size_bytes
        : 0;
  const caption =
    typeof props.block.properties.caption === 'string' ? props.block.properties.caption : '';
  const rawUri = typeof props.block.properties.uri === 'string' ? props.block.properties.uri : undefined;
  const a11y = buildBlockAccessibilityProps(props.block, false);

  return (
    <Pressable
      accessible={a11y.accessible}
      accessibilityRole={a11y.accessibilityRole}
      accessibilityLabel={a11y.accessibilityLabel}
      onPress={isSafeMediaUri(rawUri) && props.onLinkPress ? () => props.onLinkPress!(rawUri) : undefined}
      style={{
        padding: theme.spacing.md,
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
        <Text style={{ color: theme.colors.textPrimary, fontWeight: '600', fontSize: 14 }}>
          📎 {title}
        </Text>
        <Text style={{ color: theme.colors.textMuted, fontSize: theme.typography.captionSize }}>
          {mime} · {formatFileSize(sizeBytes)}
          {caption ? ` · ${caption}` : ''}
        </Text>
      </View>
    </Pressable>
  );
});

export const BookmarkBlock = memo(function BookmarkBlock(props: BlockRendererProps) {
  const theme = useEditorTheme();
  const url = typeof props.block.properties.url === 'string' ? props.block.properties.url : '';
  const title =
    typeof props.block.properties.title === 'string' && props.block.properties.title.length > 0
      ? props.block.properties.title
      : url;
  const description =
    typeof props.block.properties.description === 'string' ? props.block.properties.description : '';
  const siteName =
    typeof props.block.properties.site_name === 'string' ? props.block.properties.site_name : '';
  const a11y = buildBlockAccessibilityProps(props.block, false);

  return (
    <Pressable
      accessible={a11y.accessible}
      accessibilityRole={a11y.accessibilityRole}
      accessibilityLabel={a11y.accessibilityLabel}
      onPress={isSafeMediaUri(url) && props.onLinkPress ? () => props.onLinkPress!(url) : undefined}
      style={{
        padding: theme.spacing.md,
        borderRadius: theme.radii.md,
        borderWidth: 1,
        borderColor: theme.colors.border,
        backgroundColor: theme.colors.surface,
        gap: 4,
      }}
    >
      <Text style={{ color: theme.colors.textPrimary, fontWeight: '600', fontSize: 14 }}>
        🔗 {title}
      </Text>
      {description ? (
        <Text
          numberOfLines={2}
          style={{ color: theme.colors.textSecondary, fontSize: theme.typography.captionSize }}
        >
          {description}
        </Text>
      ) : null}
      <Text
        numberOfLines={1}
        style={{ color: theme.colors.textMuted, fontSize: 12 }}
      >
        {siteName ? `${siteName} · ${url}` : url}
      </Text>
    </Pressable>
  );
});
