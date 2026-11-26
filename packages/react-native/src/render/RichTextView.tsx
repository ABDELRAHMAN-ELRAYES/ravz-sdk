import { memo } from 'react';
import { Text, TextInput } from 'react-native';
import { computeWritingDirection, selectionCoordsForBlock } from '../adapter/SelectionCoordinator';
import type { EditorInputAdapter } from '../adapter/InputController';
import { useEditorTheme } from '../theme/ThemeContext';
import type { EditorTheme } from '../theme/tokens';
import type { BlockSnapshot, InlineRunSnapshot, MarkSnapshot, SelectionSnapshot } from '../types/wire';
import { BlockErrorBoundary } from './BlockErrorBoundary';
import type { InlineRendererRegistry } from './BlockRendererRegistry';

export interface RichTextViewProps {
  readonly block: BlockSnapshot;
  readonly selection: SelectionSnapshot;
  readonly adapter: EditorInputAdapter | null;
  readonly inlineRenderers?: InlineRendererRegistry | undefined;
  readonly readOnly: boolean;
  readonly placeholder?: string | undefined;
  readonly textStyle?: Record<string, unknown> | undefined;
  readonly onLinkPress?: ((href: string) => void) | undefined;
}

const LIGHT_TEXT_COLORS: Readonly<Record<string, string>> = {
  default: '#2F3437',
  gray: '#787774',
  brown: '#9F6B53',
  orange: '#D9730D',
  yellow: '#CB912F',
  amber: '#CB912F',
  green: '#448361',
  blue: '#337EA9',
  purple: '#9065B0',
  pink: '#C14C8A',
  red: '#D44C47',
};

const DARK_TEXT_COLORS: Readonly<Record<string, string>> = {
  default: '#EBEBEB',
  gray: '#9B9B9B',
  brown: '#BA856F',
  orange: '#FFA344',
  yellow: '#FFDC49',
  amber: '#FFDC49',
  green: '#4DAB9A',
  blue: '#529CCA',
  purple: '#9A6DD7',
  pink: '#E255A1',
  red: '#FF7369',
};

const LIGHT_HIGHLIGHT_COLORS: Readonly<Record<string, string>> = {
  gray: '#F1F1EF',
  brown: '#F4EEEE',
  orange: '#FBECDD',
  yellow: '#FBF3DB',
  amber: '#FBF3DB',
  green: '#EDF3EC',
  blue: '#E7F3F8',
  purple: '#F6F3F9',
  pink: '#FAF1F5',
  red: '#FDEBEC',
};

const DARK_HIGHLIGHT_COLORS: Readonly<Record<string, string>> = {
  gray: '#373737',
  brown: '#43302B',
  orange: '#593925',
  yellow: '#594A24',
  amber: '#594A24',
  green: '#243D30',
  blue: '#1F3A4D',
  purple: '#3A2C4B',
  pink: '#4B283B',
  red: '#52292A',
};

export function resolveTextColorToken(color: string, isDark: boolean): string | undefined {
  const key = color.trim().toLowerCase();
  const map = isDark ? DARK_TEXT_COLORS : LIGHT_TEXT_COLORS;
  if (key in map) return map[key];
  if (/^#[0-9a-f]{3,8}$/i.test(key)) return color;
  return undefined;
}

export function resolveHighlightColorToken(color: string, isDark: boolean): string | undefined {
  const key = color.trim().toLowerCase();
  const map = isDark ? DARK_HIGHLIGHT_COLORS : LIGHT_HIGHLIGHT_COLORS;
  if (key in map) return map[key];
  if (/^#[0-9a-f]{3,8}$/i.test(key)) return color;
  return undefined;
}

function isLinkAllowed(href: string): boolean {
  const lower = href.trim().toLowerCase();
  return (
    lower.startsWith('https://') ||
    lower.startsWith('http://') ||
    lower.startsWith('mailto:') ||
    lower.startsWith('tel:')
  );
}

function buildRunStyle(
  marks: readonly MarkSnapshot[],
  theme: EditorTheme,
): Record<string, unknown> {
  const style: Record<string, unknown> = {};
  const textDecorations: string[] = [];
  const isDark = theme.mode === 'dark';

  for (const m of marks) {
    switch (m.type) {
      case 'bold':
        style.fontWeight = '700';
        break;
      case 'italic':
        style.fontStyle = 'italic';
        break;
      case 'underline':
        textDecorations.push('underline');
        break;
      case 'strikethrough':
        textDecorations.push('line-through');
        break;
      case 'code':
        style.fontFamily = theme.typography.monoFontFamily;
        style.backgroundColor = theme.colors.inlineCodeBg;
        style.color = theme.colors.inlineCodeText;
        break;
      case 'link':
        style.color = theme.colors.link;
        textDecorations.push('underline');
        break;
      case 'textColor': {
        const resolved = resolveTextColorToken(m.color, isDark);
        if (resolved) style.color = resolved;
        break;
      }
      case 'highlight': {
        const resolved = resolveHighlightColorToken(m.color, isDark);
        if (resolved) style.backgroundColor = resolved;
        break;
      }
    }
  }
  if (textDecorations.length > 0) {
    style.textDecorationLine = textDecorations.join(' ');
  }
  return style;
}

function renderInlineRuns(
  block: BlockSnapshot,
  theme: EditorTheme,
  inlineRenderers: InlineRendererRegistry | undefined,
  readOnly: boolean,
  onLinkPress: ((href: string) => void) | undefined,
) {
  return block.runs.map((run: InlineRunSnapshot, idx: number) => {
    if (run.kind === 'inline_node') {
      const nodeType = run.nodeType ?? 'unknown';
      const InlineComp = inlineRenderers?.resolve(nodeType) ?? null;
      const attrs = run.attrs ?? {};
      const mentionLabel =
        nodeType === 'inline.mention'
          ? `@${typeof attrs.label === 'string' && attrs.label.length > 0 ? attrs.label : typeof attrs.id === 'string' ? attrs.id : 'mention'}`
          : null;
      const fallbackPill = (
        <Text
          style={{
            backgroundColor: theme.colors.surfaceElevated,
            color: theme.colors.accent,
            fontWeight: '600',
            fontSize: theme.typography.captionSize,
          }}
        >
          {mentionLabel ?? `[${nodeType}]`}
        </Text>
      );
      if (InlineComp) {
        return (
          <BlockErrorBoundary
            key={`${block.id}-r-${idx}`}
            blockId={block.id}
            blockType={nodeType}
            fallback={fallbackPill}
          >
            <InlineComp
              kind={nodeType}
              attrs={attrs}
              marks={run.marks}
              readOnly={readOnly}
              theme={theme}
              onLinkPress={onLinkPress}
            />
          </BlockErrorBoundary>
        );
      }
      return <Text key={`${block.id}-r-${idx}`}>{fallbackPill}</Text>;
    }
    const linkMark = run.marks.find((m) => m.type === 'link');
    const runStyle = buildRunStyle(run.marks, theme);
    const safeHref =
      linkMark && linkMark.type === 'link' && isLinkAllowed(linkMark.href)
        ? linkMark.href
        : undefined;
    return (
      <Text
        key={`${block.id}-r-${idx}`}
        style={runStyle}
        onPress={safeHref && onLinkPress ? () => onLinkPress(safeHref) : undefined}
      >
        {run.text}
      </Text>
    );
  });
}

/**
 * Pure React Native rich-text presenter + active `TextInput` bridge (`INP-001`..`INP-003`).
 * Active composing/focused blocks keep native `TextInput` mounted with `INP-002` lock
 * and styled `<Text>` child runs so formatting remains visible while editing (`RC-01`).
 */
export const RichTextView = memo(function RichTextView(props: RichTextViewProps) {
  const {
    block,
    selection,
    adapter,
    inlineRenderers,
    readOnly,
    placeholder,
    textStyle,
    onLinkPress,
  } = props;
  const theme = useEditorTheme();
  const dir = computeWritingDirection(block.plainText);
  const blockSel = selectionCoordsForBlock(selection, block.id);
  const isEditableActive = !readOnly && adapter !== null && blockSel !== undefined;

  if (isEditableActive) {
    const handlers = adapter.handlersForBlock(block.id);
    const lockedVal = adapter.getLockedValueOrNull(block.id);
    const hasRichRuns =
      lockedVal !== null &&
      block.runs.some((r) => r.kind === 'inline_node' || r.marks.length > 0);
    const inputProps: Record<string, unknown> = {
      multiline: true,
      scrollEnabled: false,
      autoFocus: true,
      placeholder: placeholder ?? '',
      placeholderTextColor: theme.colors.textMuted,
      style: [
        {
          color: theme.colors.textPrimary,
          fontFamily: theme.typography.bodyFontFamily,
          fontSize: theme.typography.bodySize,
          lineHeight: theme.typography.bodyLineHeight,
          writingDirection: dir === 'auto' ? 'auto' : dir,
          textAlign: dir === 'rtl' ? 'right' : 'left',
          padding: 0,
          margin: 0,
        },
        textStyle,
      ],
      accessibilityRole: 'text',
      onFocus: handlers.onFocus,
      onBlur: handlers.onBlur,
      onChangeText: handlers.onChangeText,
      onSelectionChange: (ev: { nativeEvent: { selection: { start: number; end: number } } }) => {
        const s = ev.nativeEvent.selection;
        handlers.onSelectionChange(s.start, s.end);
      },
      onKeyPress: (ev: {
        nativeEvent: { key: string; shiftKey?: boolean; metaKey?: boolean; ctrlKey?: boolean };
      }) => {
        handlers.onKeyPress(ev.nativeEvent);
      },
    };
    // INP-002: Never overwrite native TextInput value while OS IME composition is active!
    if (lockedVal !== null) {
      if (blockSel) {
        inputProps.selection = blockSel;
      }
      if (hasRichRuns) {
        return (
          <TextInput {...inputProps}>
            {renderInlineRuns(block, theme, inlineRenderers, false, onLinkPress)}
          </TextInput>
        );
      }
      inputProps.value = lockedVal;
    }
    return <TextInput {...inputProps} />;
  }

  const isEmptyWithPlaceholder = !readOnly && block.runs.length === 0 && Boolean(placeholder);

  return (
    <Text
      onPress={
        !readOnly && adapter !== null ? () => adapter.handlersForBlock(block.id).onFocus() : undefined
      }
      style={[
        {
          minHeight: theme.typography.bodyLineHeight,
          color: isEmptyWithPlaceholder ? theme.colors.textMuted : theme.colors.textPrimary,
          fontFamily: theme.typography.bodyFontFamily,
          fontSize: theme.typography.bodySize,
          lineHeight: theme.typography.bodyLineHeight,
          writingDirection: dir === 'auto' ? 'auto' : dir,
          textAlign: dir === 'rtl' ? 'right' : 'left',
        },
        textStyle,
      ]}
    >
      {block.runs.length === 0
        ? isEmptyWithPlaceholder
          ? placeholder
          : ''
        : renderInlineRuns(block, theme, inlineRenderers, readOnly, onLinkPress)}
    </Text>
  );
});
