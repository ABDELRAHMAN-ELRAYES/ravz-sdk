import type { MarkSnapshot, WireSegmentInput } from '../../types/wire';
import { isSafeHref } from '../../utils/url';
import type { HtmlNode } from './HtmlTokenizer';

export function cloneMarksWith(marks: readonly MarkSnapshot[], extra: MarkSnapshot): MarkSnapshot[] {
  const filtered = marks.filter((m) => m.type !== extra.type);
  filtered.push(extra);
  return filtered;
}

export function collectInlineSegments(
  nodes: readonly HtmlNode[],
  activeMarks: readonly MarkSnapshot[],
  preserveWhitespace: boolean,
  out: WireSegmentInput[],
): void {
  for (const node of nodes) {
    if (node.kind === 'text') {
      const normalized = preserveWhitespace
        ? node.text.replace(/\r\n?/g, '\n')
        : node.text.replace(/[\r\n\t]+/g, ' ');
      if (normalized.length > 0) {
        out.push({ kind: 'text', text: normalized, marks: [...activeMarks] });
      }
      continue;
    }

    const t = node.tag;
    if (t === 'br') {
      out.push({ kind: 'hard_break' });
      continue;
    }

    let nextMarks = activeMarks;
    if (t === 'b' || t === 'strong') {
      nextMarks = cloneMarksWith(nextMarks, { type: 'bold' });
    } else if (t === 'i' || t === 'em') {
      nextMarks = cloneMarksWith(nextMarks, { type: 'italic' });
    } else if (t === 'u' || t === 'ins') {
      nextMarks = cloneMarksWith(nextMarks, { type: 'underline' });
    } else if (t === 's' || t === 'strike' || t === 'del') {
      nextMarks = cloneMarksWith(nextMarks, { type: 'strikethrough' });
    } else if (t === 'code' || t === 'kbd' || t === 'samp') {
      nextMarks = cloneMarksWith(nextMarks, { type: 'code' });
    } else if (t === 'a') {
      const href = node.attrs.href?.trim() ?? '';
      if (isSafeHref(href)) {
        nextMarks = cloneMarksWith(nextMarks, {
          type: 'link',
          href,
          title: node.attrs.title ?? null,
        });
      }
    } else if (t === 'mark') {
      nextMarks = cloneMarksWith(nextMarks, { type: 'highlight', color: 'amber' });
    }

    collectInlineSegments(node.children, nextMarks, preserveWhitespace, out);
  }
}
