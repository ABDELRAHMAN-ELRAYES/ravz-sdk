import type { DocumentSliceWire, SliceNodeWire } from '../../types/wire';
import {
  FORBIDDEN_SUBTREE_TAGS,
  MAX_HTML_INPUT_BYTES,
  MAX_TAG_DEPTH,
  VOID_TAGS,
} from '../../constants/clipboard';
import { decodeHtmlEntities, parseTagAttrs } from '../../utils/html';
import { collectBlocksFromChildren } from './BlockMapper';

export interface HtmlElem {
  kind: 'elem';
  tag: string;
  attrs: Record<string, string>;
  children: HtmlNode[];
}

export interface HtmlText {
  kind: 'text';
  text: string;
}

export type HtmlNode = HtmlElem | HtmlText;

/**
 * Pure TypeScript iterative, bounded HTML tokenizer & sanitizer (§6.7, §11).
 * Never invokes browser DOM innerHTML execution; strips scripts, styles, iframes, `on*` handlers,
 * and `javascript:`/`data:` URLs before mapping semantic HTML into a validated `DocumentSliceWire`.
 */
export function sanitizeHtmlToSlice(rawHtml: string): DocumentSliceWire | null {
  if (!rawHtml || rawHtml.length > MAX_HTML_INPUT_BYTES) {
    return null;
  }

  const root: HtmlElem = { kind: 'elem', tag: 'root', attrs: {}, children: [] };
  const stack: HtmlElem[] = [root];
  let skippedDepth = 0;
  let skippedTag = '';

  let cursor = 0;
  while (cursor < rawHtml.length) {
    const lt = rawHtml.indexOf('<', cursor);
    if (lt === -1) {
      if (skippedDepth === 0) {
        const txt = decodeHtmlEntities(rawHtml.slice(cursor));
        if (txt) stack[stack.length - 1]!.children.push({ kind: 'text', text: txt });
      }
      break;
    }

    if (lt > cursor && skippedDepth === 0) {
      const txt = decodeHtmlEntities(rawHtml.slice(cursor, lt));
      if (txt) stack[stack.length - 1]!.children.push({ kind: 'text', text: txt });
    }

    // HTML comment `<!-- ... -->`
    if (rawHtml.startsWith('<!--', lt)) {
      const endComment = rawHtml.indexOf('-->', lt + 4);
      cursor = endComment === -1 ? rawHtml.length : endComment + 3;
      continue;
    }

    // Doctype / CDATA / PI
    if (rawHtml.startsWith('<!', lt) || rawHtml.startsWith('<?', lt)) {
      const gt = rawHtml.indexOf('>', lt + 2);
      cursor = gt === -1 ? rawHtml.length : gt + 1;
      continue;
    }

    const gt = rawHtml.indexOf('>', lt + 1);
    if (gt === -1) {
      break;
    }

    const inside = rawHtml.slice(lt + 1, gt).trim();
    cursor = gt + 1;
    if (!inside) continue;

    if (inside.startsWith('/')) {
      const closeTag = inside
        .slice(1)
        .trim()
        .split(/\s+/)[0]
        ?.toLowerCase();
      if (!closeTag) continue;
      if (skippedDepth > 0) {
        if (closeTag === skippedTag) {
          skippedDepth -= 1;
          if (skippedDepth === 0) skippedTag = '';
        }
        continue;
      }
      for (let s = stack.length - 1; s >= 1; s--) {
        if (stack[s]!.tag === closeTag) {
          stack.length = s;
          break;
        }
      }
      continue;
    }

    const selfClosing = inside.endsWith('/');
    const cleaned = selfClosing ? inside.slice(0, -1).trim() : inside;
    const spaceIdx = cleaned.search(/\s/);
    const tagName = (spaceIdx === -1 ? cleaned : cleaned.slice(0, spaceIdx)).toLowerCase();
    const attrStr = spaceIdx === -1 ? '' : cleaned.slice(spaceIdx + 1);

    if (!tagName) continue;

    if (skippedDepth > 0) {
      if (tagName === skippedTag && !selfClosing && !VOID_TAGS.has(tagName)) {
        skippedDepth += 1;
      }
      continue;
    }

    if (FORBIDDEN_SUBTREE_TAGS.has(tagName)) {
      if (!selfClosing && !VOID_TAGS.has(tagName)) {
        skippedDepth = 1;
        skippedTag = tagName;
      }
      continue;
    }

    const attrs = parseTagAttrs(attrStr);
    const elem: HtmlElem = { kind: 'elem', tag: tagName, attrs, children: [] };
    stack[stack.length - 1]!.children.push(elem);

    if (!selfClosing && !VOID_TAGS.has(tagName) && stack.length < MAX_TAG_DEPTH) {
      stack.push(elem);
    }
  }

  const sliceNodes: SliceNodeWire[] = [];
  collectBlocksFromChildren(root.children, null, sliceNodes);
  if (sliceNodes.length === 0) {
    return null;
  }
  return { nodes: sliceNodes };
}
