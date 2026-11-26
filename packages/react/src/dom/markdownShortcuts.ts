import type { PropertyValueJson } from '../types/wire';

export interface MarkdownAutoformatMatch {
  readonly prefixLengthUtf16: number;
  readonly targetBlockType: string;
  readonly properties?: Record<string, PropertyValueJson>;
  readonly insertParagraphAfterDivider?: boolean;
}

/**
 * Matches Notion-style Markdown block prefix triggers when the user types a space (or `---` / ```` ``` ````)
 * at the beginning of a `core.paragraph` block (`§3.1`, `§6.3`).
 */
export function matchMarkdownBlockPrefix(
  prefixBeforeSpace: string,
  typedChar: string,
): MarkdownAutoformatMatch | null {
  if (typedChar === ' ') {
    switch (prefixBeforeSpace) {
      case '#':
        return { prefixLengthUtf16: 1, targetBlockType: 'core.heading', properties: { level: 1 } };
      case '##':
        return { prefixLengthUtf16: 2, targetBlockType: 'core.heading', properties: { level: 2 } };
      case '###':
        return { prefixLengthUtf16: 3, targetBlockType: 'core.heading', properties: { level: 3 } };
      case '-':
      case '*':
      case '+':
        return { prefixLengthUtf16: 1, targetBlockType: 'core.bullet_list_item' };
      case '1.':
        return { prefixLengthUtf16: 2, targetBlockType: 'core.numbered_list_item' };
      case '[]':
        return { prefixLengthUtf16: 2, targetBlockType: 'core.todo_item', properties: { checked: false } };
      case '[ ]':
        return { prefixLengthUtf16: 3, targetBlockType: 'core.todo_item', properties: { checked: false } };
      case '[x]':
      case '[X]':
        return { prefixLengthUtf16: 3, targetBlockType: 'core.todo_item', properties: { checked: true } };
      case '>':
        return { prefixLengthUtf16: 1, targetBlockType: 'core.quote' };
      case '>>>':
        return { prefixLengthUtf16: 3, targetBlockType: 'core.toggle' };
      default:
        return null;
    }
  }

  if (typedChar === '-' && prefixBeforeSpace === '--') {
    return {
      prefixLengthUtf16: 2,
      targetBlockType: 'core.divider',
      insertParagraphAfterDivider: true,
    };
  }

  if (typedChar === '`' && prefixBeforeSpace === '``') {
    return {
      prefixLengthUtf16: 2,
      targetBlockType: 'core.code',
      properties: { language: 'typescript' },
    };
  }

  return null;
}
