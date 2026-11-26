import { memo, useState } from 'react';
import { CODE_LANGUAGES } from '../../constants/menus';
import { RichTextEditableBlock } from '../../dom/RichTextEditableBlock';
import { useEditorTheme } from '../../theme/ThemeContext';
import type { BlockRendererProps } from '../BlockRendererRegistry';

export const CodeBlock = memo(function CodeBlock(props: BlockRendererProps) {
  const theme = useEditorTheme();
  const [copied, setCopied] = useState(false);
  const language =
    typeof props.block.properties.language === 'string'
      ? props.block.properties.language
      : 'typescript';

  return (
    <div
      style={{
        backgroundColor: theme.colors.codeBlockBg,
        borderRadius: theme.radii.md,
        border: `1px solid ${theme.colors.border}`,
        padding: '10px 14px 14px',
        margin: '4px 0',
      }}
    >
      <div
        style={{
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          marginBottom: 8,
        }}
      >
        {!props.readOnly ? (
          <select
            aria-label="Code language"
            value={language}
            onChange={(ev) =>
              props.dispatchCommand({
                type: 'UpdateBlockProperties',
                blockId: props.block.id,
                patch: { language: ev.target.value },
              })
            }
            style={{
              background: 'transparent',
              border: 'none',
              color: theme.colors.textMuted,
              fontSize: 12,
              cursor: 'pointer',
              outline: 'none',
            }}
          >
            {CODE_LANGUAGES.map((lang) => (
              <option key={lang} value={lang}>
                {lang}
              </option>
            ))}
          </select>
        ) : (
          <span style={{ color: theme.colors.textMuted, fontSize: 12 }}>{language}</span>
        )}
        <button
          type="button"
          onClick={() => {
            if (typeof navigator !== 'undefined' && navigator.clipboard) {
              void navigator.clipboard.writeText(props.block.plainText);
            }
            setCopied(true);
            setTimeout(() => setCopied(false), 1400);
          }}
          style={{
            border: 'none',
            background: 'transparent',
            color: theme.colors.textMuted,
            fontSize: 12,
            cursor: 'pointer',
          }}
        >
          {copied ? 'Copied' : 'Copy'}
        </button>
      </div>
      <div style={{ overflowX: 'auto' }}>
        <RichTextEditableBlock
          block={props.block}
          editor={props.editor}
          clipboard={props.clipboard}
          interactions={props.interactions}
          keymapResolver={props.keymapResolver}
          inlineRenderers={props.inlineRenderers}
          readOnly={props.readOnly}
          isFocusBlock={props.isFocusBlock}
          placeholder="// Write code..."
          style={{
            fontFamily: theme.typography.monoFontFamily,
            fontSize: theme.typography.codeSize,
            lineHeight: `${theme.typography.codeLineHeight}px`,
          }}
          onNavigateAdjacentBlock={props.onNavigateAdjacentBlock}
        />
      </div>
    </div>
  );
});

