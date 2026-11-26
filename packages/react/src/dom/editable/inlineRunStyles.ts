import type { CSSProperties } from 'react';
import { resolveHighlightColor, resolveTextColor } from '../../theme/colorTokens';
import type { EditorTheme } from '../../theme/tokens';
import type { MarkSnapshot } from '../../types/wire';

export function buildInlineRunCss(marks: readonly MarkSnapshot[], theme: EditorTheme): CSSProperties {
  const style: CSSProperties = {};
  const decorations: string[] = [];
  const isDark = theme.mode === 'dark';

  for (const m of marks) {
    switch (m.type) {
      case 'bold':
        style.fontWeight = 700;
        break;
      case 'italic':
        style.fontStyle = 'italic';
        break;
      case 'underline':
        decorations.push('underline');
        break;
      case 'strikethrough':
        decorations.push('line-through');
        break;
      case 'code':
        style.fontFamily = theme.typography.monoFontFamily;
        style.backgroundColor = theme.colors.inlineCodeBg;
        style.color = theme.colors.inlineCodeText;
        style.padding = '1px 5px';
        style.borderRadius = 4;
        style.fontSize = '0.88em';
        break;
      case 'link':
        style.color = theme.colors.link;
        decorations.push('underline');
        style.textUnderlineOffset = '2px';
        style.cursor = 'pointer';
        break;
      case 'textColor': {
        const c = resolveTextColor(m.color, isDark);
        if (c) style.color = c;
        break;
      }
      case 'highlight': {
        const bg = resolveHighlightColor(m.color, isDark);
        if (bg) {
          style.backgroundColor = bg;
          style.borderRadius = 3;
          style.padding = '0 2px';
        }
        break;
      }
    }
  }
  if (decorations.length > 0) {
    style.textDecoration = decorations.join(' ');
  }
  return style;
}
