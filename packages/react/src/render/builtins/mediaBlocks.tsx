import { memo } from 'react';
import { useEditorTheme } from '../../theme/ThemeContext';
import { formatBytes } from '../../utils/format';
import { isSafeHttpUrl as isSafeMediaUrl } from '../../utils/url';
import type { BlockRendererProps } from '../BlockRendererRegistry';

export const ImageBlock = memo(function ImageBlock(props: BlockRendererProps) {
  const theme = useEditorTheme();
  const uri = typeof props.block.properties.uri === 'string' ? props.block.properties.uri : '';
  const alt = typeof props.block.properties.alt === 'string' ? props.block.properties.alt : 'Image';
  const caption =
    typeof props.block.properties.caption === 'string' ? props.block.properties.caption : '';

  return (
    <figure style={{ margin: '6px 0' }}>
      <div
        style={{
          borderRadius: theme.radii.md,
          overflow: 'hidden',
          border: `1px solid ${theme.colors.border}`,
          backgroundColor: theme.colors.surface,
        }}
      >
        {isSafeMediaUrl(uri) ? (
          <img
            src={uri}
            alt={alt}
            style={{ display: 'block', width: '100%', maxHeight: 420, objectFit: 'cover' }}
          />
        ) : (
          <div
            style={{
              padding: '28px 20px',
              display: 'flex',
              flexDirection: 'column',
              alignItems: 'center',
              gap: 8,
              color: theme.colors.textMuted,
              fontSize: 13,
            }}
          >
            <span>🖼 {alt}</span>
            {!props.readOnly ? (
              <input
                type="url"
                placeholder="Paste https:// image URL..."
                defaultValue={uri}
                onBlur={(ev) => {
                  const next = ev.currentTarget.value.trim();
                  if (isSafeMediaUrl(next)) {
                    props.dispatchCommand({
                      type: 'UpdateBlockProperties',
                      blockId: props.block.id,
                      patch: { uri: next },
                    });
                  }
                }}
                style={{
                  width: '100%',
                  maxWidth: 340,
                  padding: '5px 10px',
                  borderRadius: theme.radii.sm,
                  border: `1px solid ${theme.colors.border}`,
                  backgroundColor: theme.colors.background,
                  color: theme.colors.textPrimary,
                  fontSize: 12,
                }}
              />
            ) : null}
          </div>
        )}
      </div>
      {!props.readOnly ? (
        <input
          type="text"
          value={caption}
          placeholder="Write a caption..."
          onChange={(ev) =>
            props.dispatchCommand({
              type: 'UpdateBlockProperties',
              blockId: props.block.id,
              patch: { caption: ev.target.value },
            })
          }
          style={{
            width: '100%',
            border: 'none',
            background: 'transparent',
            color: theme.colors.textMuted,
            fontSize: 12,
            padding: '6px 2px 0',
            outline: 'none',
          }}
        />
      ) : caption ? (
        <figcaption style={{ color: theme.colors.textMuted, fontSize: 12, paddingTop: 6 }}>
          {caption}
        </figcaption>
      ) : null}
    </figure>
  );
});

export const FileBlock = memo(function FileBlock(props: BlockRendererProps) {
  const theme = useEditorTheme();
  const fileName =
    typeof props.block.properties.file_name === 'string' && props.block.properties.file_name
      ? props.block.properties.file_name
      : typeof props.block.properties.title === 'string' && props.block.properties.title
        ? props.block.properties.title
        : 'attachment.pdf';
  const mime =
    typeof props.block.properties.mime === 'string'
      ? props.block.properties.mime
      : 'application/octet-stream';
  const size =
    typeof props.block.properties.byte_size === 'number'
      ? props.block.properties.byte_size
      : typeof props.block.properties.size_bytes === 'number'
        ? props.block.properties.size_bytes
        : 0;
  const uri = typeof props.block.properties.uri === 'string' ? props.block.properties.uri : undefined;

  return (
    <div
      onClick={() => {
        if (isSafeMediaUrl(uri) && props.onLinkPress) props.onLinkPress(uri);
      }}
      style={{
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'space-between',
        padding: '10px 14px',
        borderRadius: theme.radii.md,
        border: `1px solid ${theme.colors.border}`,
        backgroundColor: theme.colors.surface,
        cursor: isSafeMediaUrl(uri) ? 'pointer' : 'default',
      }}
    >
      <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
        <span style={{ fontSize: 16 }}>📎</span>
        <div>
          <div style={{ fontSize: 14, fontWeight: 500, color: theme.colors.textPrimary }}>
            {fileName}
          </div>
          <div style={{ fontSize: 12, color: theme.colors.textMuted }}>
            {mime} · {formatBytes(size)}
          </div>
        </div>
      </div>
    </div>
  );
});

export const BookmarkBlock = memo(function BookmarkBlock(props: BlockRendererProps) {
  const theme = useEditorTheme();
  const url = typeof props.block.properties.url === 'string' ? props.block.properties.url : '';
  const title =
    typeof props.block.properties.title === 'string' && props.block.properties.title
      ? props.block.properties.title
      : url;
  const description =
    typeof props.block.properties.description === 'string'
      ? props.block.properties.description
      : '';
  const siteName =
    typeof props.block.properties.site_name === 'string' ? props.block.properties.site_name : '';

  return (
    <a
      href={isSafeMediaUrl(url) ? url : undefined}
      target="_blank"
      rel="noopener noreferrer"
      onClick={(ev) => {
        if (props.onLinkPress && isSafeMediaUrl(url)) {
          ev.preventDefault();
          props.onLinkPress(url);
        }
      }}
      style={{
        display: 'block',
        textDecoration: 'none',
        padding: '12px 14px',
        borderRadius: theme.radii.md,
        border: `1px solid ${theme.colors.border}`,
        backgroundColor: theme.colors.surface,
      }}
    >
      <div style={{ fontSize: 14, fontWeight: 600, color: theme.colors.textPrimary }}>
        {title}
      </div>
      {description ? (
        <div style={{ fontSize: 12.5, color: theme.colors.textSecondary, marginTop: 4 }}>
          {description}
        </div>
      ) : null}
      <div style={{ fontSize: 11.5, color: theme.colors.textMuted, marginTop: 6 }}>
        🔗 {siteName ? `${siteName} · ${url}` : url}
      </div>
    </a>
  );
});

