import { BLOCK_TAGS } from '../../constants/clipboard';
import type { PropertyValueJson, SliceNodeWire, WireSegmentInput } from '../../types/wire';
import type { HtmlNode } from './HtmlTokenizer';
import { collectInlineSegments } from './InlineSegmentMapper';

function pushInlineBufferAsParagraph(buf: WireSegmentInput[], out: SliceNodeWire[]): void {
  if (buf.length === 0) return;
  const allWhitespace = buf.every((s) => s.kind === 'text' && s.text.trim().length === 0);
  if (allWhitespace) {
    buf.length = 0;
    return;
  }
  out.push({
    blockType: 'core.paragraph',
    properties: {},
    content: [...buf],
    children: [],
  });
  buf.length = 0;
}

export function collectBlocksFromChildren(
  nodes: readonly HtmlNode[],
  listContext: 'ul' | 'ol' | null,
  out: SliceNodeWire[],
): void {
  const inlineBuf: WireSegmentInput[] = [];

  for (const node of nodes) {
    if (node.kind === 'text') {
      collectInlineSegments([node], [], false, inlineBuf);
      continue;
    }

    const t = node.tag;
    if (!BLOCK_TAGS.has(t) && t !== 'body' && t !== 'html') {
      collectInlineSegments([node], [], false, inlineBuf);
      continue;
    }

    pushInlineBufferAsParagraph(inlineBuf, out);

    if (t === 'body' || t === 'html' || t === 'div' || t === 'section' || t === 'article' || t === 'main') {
      const hasBlockChild = node.children.some(
        (c) => c.kind === 'elem' && (BLOCK_TAGS.has(c.tag) || c.tag === 'body'),
      );
      if (hasBlockChild) {
        collectBlocksFromChildren(node.children, listContext, out);
      } else {
        const segs: WireSegmentInput[] = [];
        collectInlineSegments(node.children, [], false, segs);
        pushInlineBufferAsParagraph(segs, out);
      }
      continue;
    }

    if (t === 'p') {
      const segs: WireSegmentInput[] = [];
      collectInlineSegments(node.children, [], false, segs);
      out.push({
        blockType: 'core.paragraph',
        properties: {},
        content: segs,
        children: [],
      });
      continue;
    }

    if (t === 'h1' || t === 'h2' || t === 'h3' || t === 'h4' || t === 'h5' || t === 'h6') {
      const rawLevel = Number.parseInt(t.slice(1), 10);
      const level = Math.min(3, Math.max(1, rawLevel));
      const segs: WireSegmentInput[] = [];
      collectInlineSegments(node.children, [], false, segs);
      out.push({
        blockType: 'core.heading',
        properties: { level },
        content: segs,
        children: [],
      });
      continue;
    }

    if (t === 'blockquote') {
      const segs: WireSegmentInput[] = [];
      collectInlineSegments(node.children, [], false, segs);
      out.push({
        blockType: 'core.quote',
        properties: {},
        content: segs,
        children: [],
      });
      continue;
    }

    if (t === 'pre') {
      const rawSegs: WireSegmentInput[] = [];
      collectInlineSegments(node.children, [], true, rawSegs);
      const plainCode = rawSegs
        .map((s) => (s.kind === 'hard_break' ? '\n' : s.kind === 'text' ? s.text : ''))
        .join('');
      const props: Record<string, PropertyValueJson> = { language: 'plain' };
      out.push({
        blockType: 'core.code',
        properties: props,
        content: plainCode.length > 0 ? [{ kind: 'text', text: plainCode, marks: [] }] : [],
        children: [],
      });
      continue;
    }

    if (t === 'hr') {
      out.push({
        blockType: 'core.divider',
        properties: {},
        content: [],
        children: [],
      });
      continue;
    }

    if (t === 'ul' || t === 'ol') {
      collectBlocksFromChildren(node.children, t, out);
      continue;
    }

    if (t === 'li') {
      const itemSegs: WireSegmentInput[] = [];
      const nestedBlocks: SliceNodeWire[] = [];
      for (const ch of node.children) {
        if (ch.kind === 'elem' && (ch.tag === 'ul' || ch.tag === 'ol')) {
          collectBlocksFromChildren(ch.children, ch.tag, nestedBlocks);
        } else {
          collectInlineSegments([ch], [], false, itemSegs);
        }
      }
      const listType =
        listContext === 'ol' ? 'core.numbered_list_item' : 'core.bullet_list_item';
      out.push({
        blockType: listType,
        properties: {},
        content: itemSegs,
        children: nestedBlocks,
      });
    }
  }

  pushInlineBufferAsParagraph(inlineBuf, out);
}
