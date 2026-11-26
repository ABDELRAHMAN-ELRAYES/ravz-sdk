import { memo, useEffect, useState } from 'react';
import { ScrollView, Text, View } from 'react-native';
import { useSelection } from '../../store/hooks';
import { useEditorTheme } from '../../theme/ThemeContext';
import type { BlockRendererProps } from '../BlockRendererRegistry';
import { tokenizeCodeChunk } from '../CodeTokenizer';
import type { CodeToken } from '../CodeTokenizer';
import { RichTextView } from '../RichTextView';

export const CodeBlock = memo(function CodeBlock(props: BlockRendererProps) {
  const theme = useEditorTheme();
  const sel = useSelection(props.store);
  const language =
    typeof props.block.properties.language === 'string' ? props.block.properties.language : 'text';
  const [tokenLines, setTokenLines] = useState<CodeToken[][] | null>(null);
  const blockSel =
    sel.kind === 'collapsed'
      ? sel.blockId === props.block.id
      : sel.kind === 'textRange'
        ? sel.focus.blockId === props.block.id
        : false;

  // Lazy non-blocking idle tokenization (`RND-002`)
  useEffect(() => {
    if (blockSel && !props.readOnly) {
      setTokenLines(null);
      return;
    }
    let cancelled = false;
    let cursor = 0;
    const accumulated: CodeToken[][] = [];

    const step = () => {
      if (cancelled) return;
      const chunk = tokenizeCodeChunk(props.block.plainText, cursor, 40);
      accumulated.push(...chunk.lines);
      cursor = chunk.nextLine;
      if (chunk.done) {
        setTokenLines(accumulated);
      } else {
        setTimeout(step, 0);
      }
    };
    const timer = setTimeout(step, 0);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [props.block.plainText, blockSel, props.readOnly]);

  return (
    <View
      style={{
        backgroundColor: theme.colors.codeBlockBg,
        borderRadius: theme.radii.md,
        borderWidth: 1,
        borderColor: theme.colors.border,
        padding: theme.spacing.md,
      }}
    >
      <Text
        style={{
          color: theme.colors.textMuted,
          fontSize: theme.typography.captionSize,
          marginBottom: theme.spacing.xs,
        }}
      >
        {language}
      </Text>
      <ScrollView horizontal showsHorizontalScrollIndicator={false}>
        {blockSel && !props.readOnly ? (
          <RichTextView
            block={props.block}
            selection={sel}
            adapter={props.adapter}
            readOnly={props.readOnly}
            textStyle={{
              fontFamily: theme.typography.monoFontFamily,
              fontSize: theme.typography.codeSize,
              lineHeight: theme.typography.codeLineHeight,
            }}
          />
        ) : tokenLines ? (
          <View>
            {tokenLines.map((tokens, lineIdx) => (
              <Text
                key={`${props.block.id}-cl-${lineIdx}`}
                style={{
                  fontFamily: theme.typography.monoFontFamily,
                  fontSize: theme.typography.codeSize,
                  lineHeight: theme.typography.codeLineHeight,
                  color: theme.colors.textPrimary,
                }}
              >
                {tokens.map((tok, tIdx) => (
                  <Text
                    key={tIdx}
                    style={{
                      color:
                        tok.kind === 'keyword'
                          ? theme.colors.accent
                          : tok.kind === 'comment'
                            ? theme.colors.textMuted
                            : tok.kind === 'string'
                              ? theme.colors.inlineCodeText
                              : theme.colors.textPrimary,
                    }}
                  >
                    {tok.text}
                  </Text>
                ))}
              </Text>
            ))}
          </View>
        ) : (
          <Text
            style={{
              fontFamily: theme.typography.monoFontFamily,
              fontSize: theme.typography.codeSize,
              lineHeight: theme.typography.codeLineHeight,
              color: theme.colors.textPrimary,
            }}
          >
            {props.block.plainText}
          </Text>
        )}
      </ScrollView>
    </View>
  );
});
