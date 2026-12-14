/**
 * Zero-Dependency Hostile-Safe HTML <-> Ravz `DocumentSlice` Clipboard Codec
 * (`@ravz/web/src/input/html-clipboard.ts`).
 *
 * - Decodes untrusted `text/html` using a detached inert `DOMParser` document (scripts and
 *   event handlers never execute; no HTML injection sinks).
 * - Preserves headings, paragraphs, nested bullet/numbered/task lists, quotes, callouts,
 *   code blocks (with language detection), dividers, tables, and all inline marks
 *   (`bold`, `italic`, `underline`, `strikethrough`, `code`, validated `link`, `textColor`, `highlight`).
 * - Encodes Ravz `DocumentSlice` JSON into clean semantic `text/html` for pasting into
 *   external rich-text applications.
 */

import { sanitizeLinkUrl } from '../security/url-policy';
import type { ClipboardCodec, DecodedClipboardIntent, ExportedSelectionPayload } from './clipboard';

interface SliceMarkWire {
  readonly type: string;
  readonly href?: string;
  readonly title?: string;
  readonly color?: string;
}

interface SliceSegmentWire {
  readonly kind: 'text' | 'hardBreak';
  readonly text?: string;
  readonly marks?: readonly SliceMarkWire[];
}

interface SliceNodeWire {
  readonly type: string;
  readonly content: readonly SliceSegmentWire[];
  readonly properties?: Record<string, unknown>;
  readonly children: readonly SliceNodeWire[];
}

interface SliceEnvelopeWire {
  readonly sliceVersion: 1;
  readonly nodes: readonly SliceNodeWire[];
}

const MAX_HTML_DOM_NODES = 12000;
const MAX_SLICE_BLOCKS = 512;

const SAFE_COLOR_TOKENS = new Set([
  'gray',
  'brown',
  'orange',
  'yellow',
  'green',
  'blue',
  'purple',
  'pink',
  'red',
]);

function escapeHtml(raw: string): string {
  return raw
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

function normalizeCssColorToToken(raw: string | null | undefined): string | null {
  if (!raw) return null;
  const v = raw.trim().toLowerCase();
  if (!v || v === 'inherit' || v === 'initial' || v === 'transparent' || v === 'none') {
    return null;
  }
  if (SAFE_COLOR_TOKENS.has(v)) return v;
  // Match #RGB or #RRGGBB
  const hexMatch = /^#([0-9a-f]{3}|[0-9a-f]{6})$/.exec(v);
  if (hexMatch) {
    const h = hexMatch[1]!;
    if (h === '000' || h === '000000' || h === 'fff' || h === 'ffffff') return null;
    return `#${h}`;
  }
  // Convert rgb(r, g, b) / rgba(r, g, b, a) -> #rrggbb
  const rgbMatch = /^rgba?\(\s*(\d{1,3})\s*[,\s]\s*(\d{1,3})\s*[,\s]\s*(\d{1,3})(?:\s*[,/]\s*([0-9.]+))?\s*\)$/.exec(v);
  if (rgbMatch) {
    const r = Math.min(255, Number(rgbMatch[1]));
    const g = Math.min(255, Number(rgbMatch[2]));
    const b = Math.min(255, Number(rgbMatch[3]));
    const a = rgbMatch[4] !== undefined ? Number(rgbMatch[4]) : 1;
    if (a <= 0.02) return null;
    if ((r < 25 && g < 25 && b < 25) || (r > 245 && g > 245 && b > 245)) return null;
    const toHex = (n: number): string => n.toString(16).padStart(2, '0');
    return `#${toHex(r)}${toHex(g)}${toHex(b)}`;
  }
  return null;
}

function mergeMarks(base: readonly SliceMarkWire[], extra: readonly SliceMarkWire[]): readonly SliceMarkWire[] {
  if (extra.length === 0) return base;
  const byType = new Map<string, SliceMarkWire>();
  for (const m of base) byType.set(m.type, m);
  for (const m of extra) byType.set(m.type, m);
  return Array.from(byType.values());
}

function extractInlineMarks(el: Element): SliceMarkWire[] {
  const tag = el.tagName.toLowerCase();
  const marks: SliceMarkWire[] = [];

  if (tag === 'strong' || tag === 'b') marks.push({ type: 'bold' });
  if (tag === 'em' || tag === 'i') marks.push({ type: 'italic' });
  if (tag === 'u' || tag === 'ins') marks.push({ type: 'underline' });
  if (tag === 's' || tag === 'del' || tag === 'strike') marks.push({ type: 'strikethrough' });
  if (tag === 'code' && el.parentElement?.tagName.toLowerCase() !== 'pre') {
    marks.push({ type: 'code' });
  }
  if (tag === 'mark') {
    const attrColor = el.getAttribute('data-ravz-highlight-color');
    const styleBg = (el as HTMLElement).style?.backgroundColor;
    const color = normalizeCssColorToToken(attrColor ?? styleBg) ?? 'yellow';
    marks.push({ type: 'highlight', color });
  }
  if (tag === 'a') {
    const href = sanitizeLinkUrl(el.getAttribute('href'));
    if (href) {
      const title = el.getAttribute('title');
      marks.push(title ? { type: 'link', href, title } : { type: 'link', href });
    }
  }

  const attrTextColor = el.getAttribute('data-ravz-text-color');
  if (attrTextColor) {
    const tc = normalizeCssColorToToken(attrTextColor);
    if (tc) marks.push({ type: 'textColor', color: tc });
  }
  const attrHighlight = el.getAttribute('data-ravz-highlight-color');
  if (attrHighlight && tag !== 'mark') {
    const hl = normalizeCssColorToToken(attrHighlight);
    if (hl) marks.push({ type: 'highlight', color: hl });
  }

  const styleAttr = el.getAttribute('style');
  if (styleAttr) {
    const style = (el as HTMLElement).style;
    if (style) {
      const fw = style.fontWeight;
      if (fw === 'bold' || fw === 'bolder' || (fw && Number(fw) >= 600)) {
        marks.push({ type: 'bold' });
      }
      if (style.fontStyle === 'italic' || style.fontStyle === 'oblique') {
        marks.push({ type: 'italic' });
      }
      const td = `${style.textDecoration ?? ''} ${style.textDecorationLine ?? ''}`;
      if (td.includes('underline')) marks.push({ type: 'underline' });
      if (td.includes('line-through')) marks.push({ type: 'strikethrough' });
      if (!attrTextColor && style.color) {
        const tc = normalizeCssColorToToken(style.color);
        if (tc) marks.push({ type: 'textColor', color: tc });
      }
      if (!attrHighlight && tag !== 'mark' && style.backgroundColor) {
        const hl = normalizeCssColorToToken(style.backgroundColor);
        if (hl) marks.push({ type: 'highlight', color: hl });
      }
    }
  }
  return marks;
}

function coalesceSegments(raw: readonly SliceSegmentWire[]): SliceSegmentWire[] {
  const out: SliceSegmentWire[] = [];
  for (const seg of raw) {
    if (seg.kind === 'text' && (!seg.text || seg.text.length === 0)) continue;
    const prev = out[out.length - 1];
    if (
      prev &&
      prev.kind === 'text' &&
      seg.kind === 'text' &&
      JSON.stringify(prev.marks ?? []) === JSON.stringify(seg.marks ?? [])
    ) {
      out[out.length - 1] = {
        kind: 'text',
        text: (prev.text ?? '') + (seg.text ?? ''),
        ...(prev.marks && prev.marks.length > 0 ? { marks: prev.marks } : {}),
      };
    } else {
      out.push(seg);
    }
  }
  return out;
}

function collectInlineSegments(
  root: Node,
  inheritedMarks: readonly SliceMarkWire[],
  budget: { visited: number },
): SliceSegmentWire[] {
  const segments: SliceSegmentWire[] = [];
  const stack: Array<{ node: Node; marks: readonly SliceMarkWire[] }> = [];

  for (let i = root.childNodes.length - 1; i >= 0; i--) {
    stack.push({ node: root.childNodes[i]!, marks: inheritedMarks });
  }

  while (stack.length > 0) {
    if (++budget.visited > MAX_HTML_DOM_NODES) break;
    const { node, marks } = stack.pop()!;
    if (node.nodeType === 3) {
      const rawText = (node.textContent ?? '').replace(/\r\n/g, '\n').replace(/\r/g, '\n');
      const cleaned = rawText.replace(/\n+/g, ' ');
      if (cleaned.length > 0) {
        segments.push({
          kind: 'text',
          text: cleaned,
          ...(marks.length > 0 ? { marks } : {}),
        });
      }
      continue;
    }
    if (node.nodeType !== 1) continue;
    const el = node as Element;
    const tag = el.tagName.toLowerCase();
    if (tag === 'script' || tag === 'style' || tag === 'meta' || tag === 'link' || tag === 'noscript') {
      continue;
    }
    if (tag === 'br') {
      segments.push({ kind: 'hardBreak' });
      continue;
    }
    // Skip nested block lists inside <li> when extracting the <li>'s own text
    if (tag === 'ul' || tag === 'ol' || tag === 'input') {
      continue;
    }
    const nextMarks = mergeMarks(marks, extractInlineMarks(el));
    for (let i = el.childNodes.length - 1; i >= 0; i--) {
      stack.push({ node: el.childNodes[i]!, marks: nextMarks });
    }
  }
  return coalesceSegments(segments);
}

const BLOCK_TAGS = new Set([
  'p',
  'div',
  'section',
  'article',
  'header',
  'footer',
  'main',
  'h1',
  'h2',
  'h3',
  'h4',
  'h5',
  'h6',
  'ul',
  'ol',
  'li',
  'blockquote',
  'pre',
  'hr',
  'table',
  'aside',
  'details',
]);

function hasBlockChild(el: Element): boolean {
  for (let i = 0; i < el.children.length; i++) {
    if (BLOCK_TAGS.has(el.children[i]!.tagName.toLowerCase())) return true;
  }
  return false;
}

function detectCodeLanguage(preEl: Element): string {
  const codeEl = preEl.querySelector('code');
  const attrLang =
    preEl.getAttribute('data-ravz-code-language') ??
    codeEl?.getAttribute('data-language') ??
    preEl.getAttribute('data-language');
  if (attrLang && attrLang.trim().length > 0) return attrLang.trim().toLowerCase();
  const cls = `${preEl.className ?? ''} ${codeEl?.className ?? ''}`;
  const m = /\b(?:language|lang)-([a-z0-9+#_-]+)\b/i.exec(cls);
  return m?.[1]?.toLowerCase() ?? 'plain';
}

function parseTableElement(tableEl: Element): SliceNodeWire | null {
  const trEls = Array.from(tableEl.querySelectorAll('tr'));
  if (trEls.length === 0) return null;
  let maxCols = 0;
  const rawRows: string[][] = [];
  let hasHeaderRow = false;

  for (let ri = 0; ri < trEls.length && ri < 512; ri++) {
    const tr = trEls[ri]!;
    const cells = Array.from(tr.children).filter((c) => {
      const t = c.tagName.toLowerCase();
      return t === 'td' || t === 'th';
    });
    if (cells.length === 0) continue;
    if (ri === 0 && (tr.parentElement?.tagName.toLowerCase() === 'thead' || cells.every((c) => c.tagName.toLowerCase() === 'th'))) {
      hasHeaderRow = true;
    }
    const rowTexts = cells.slice(0, 32).map((c) => (c.textContent ?? '').trim());
    if (rowTexts.length > maxCols) maxCols = rowTexts.length;
    rawRows.push(rowTexts);
  }
  if (maxCols === 0 || rawRows.length === 0) return null;
  const normalizedRows = rawRows.map((r) => {
    const copy = r.slice(0, maxCols);
    while (copy.length < maxCols) copy.push('');
    return copy;
  });
  return {
    type: 'core.table',
    content: [],
    properties: {
      columns: maxCols,
      has_header_row: hasHeaderRow,
      rows: normalizedRows,
    },
    children: [],
  };
}

function parseHtmlContainerToNodes(
  container: Element,
  budget: { visited: number; blocks: number },
  inheritedListKind?: 'bullet' | 'numbered',
): SliceNodeWire[] {
  const out: SliceNodeWire[] = [];
  let inlineBuffer: SliceSegmentWire[] = [];

  const flushInlineBuffer = (): void => {
    const segs = coalesceSegments(inlineBuffer);
    inlineBuffer = [];
    const plain = segs.map((s) => (s.kind === 'hardBreak' ? '\n' : s.text ?? '')).join('').trim();
    if (plain.length === 0 || budget.blocks >= MAX_SLICE_BLOCKS) return;
    budget.blocks++;
    out.push({ type: 'core.paragraph', content: segs, children: [] });
  };

  for (let i = 0; i < container.childNodes.length; i++) {
    if (++budget.visited > MAX_HTML_DOM_NODES || budget.blocks >= MAX_SLICE_BLOCKS) break;
    const child = container.childNodes[i]!;

    if (child.nodeType === 3) {
      const txt = (child.textContent ?? '').replace(/\r\n/g, '\n').replace(/\n+/g, ' ');
      if (txt.trim().length > 0) {
        inlineBuffer.push({ kind: 'text', text: txt });
      }
      continue;
    }
    if (child.nodeType !== 1) continue;
    const el = child as Element;
    const tag = el.tagName.toLowerCase();

    if (tag === 'script' || tag === 'style' || tag === 'meta' || tag === 'link' || tag === 'noscript' || tag === 'title') {
      continue;
    }

    if (!BLOCK_TAGS.has(tag)) {
      if (tag === 'br') {
        inlineBuffer.push({ kind: 'hardBreak' });
      } else {
        const segs = collectInlineSegments(el, extractInlineMarks(el), budget);
        inlineBuffer.push(...segs);
      }
      continue;
    }

    flushInlineBuffer();

    if (tag === 'hr') {
      budget.blocks++;
      out.push({ type: 'core.divider', content: [], children: [] });
      continue;
    }

    if (tag === 'table') {
      const tbl = parseTableElement(el);
      if (tbl) {
        budget.blocks++;
        out.push(tbl);
      }
      continue;
    }

    if (tag === 'pre') {
      const codeText = (el.textContent ?? '').replace(/\r\n/g, '\n').replace(/\r/g, '\n');
      const lang = detectCodeLanguage(el);
      budget.blocks++;
      out.push({
        type: 'core.code',
        content: codeText.length > 0 ? [{ kind: 'text', text: codeText }] : [],
        properties: { language: lang },
        children: [],
      });
      continue;
    }

    if (tag === 'h1' || tag === 'h2' || tag === 'h3' || tag === 'h4' || tag === 'h5' || tag === 'h6') {
      const level = Math.min(3, Math.max(1, Number(tag[1])));
      const segs = collectInlineSegments(el, [], budget);
      budget.blocks++;
      out.push({
        type: 'core.heading',
        content: segs,
        properties: { level },
        children: [],
      });
      continue;
    }

    if (tag === 'blockquote') {
      const segs = collectInlineSegments(el, [], budget);
      budget.blocks++;
      out.push({ type: 'core.quote', content: segs, children: [] });
      continue;
    }

    if (tag === 'aside') {
      const segs = collectInlineSegments(el, [], budget);
      budget.blocks++;
      out.push({
        type: 'core.callout',
        content: segs,
        properties: { tone: 'info' },
        children: [],
      });
      continue;
    }

    if (tag === 'ul' || tag === 'ol') {
      const listKind: 'bullet' | 'numbered' = tag === 'ol' ? 'numbered' : 'bullet';
      const nested = parseHtmlContainerToNodes(el, budget, listKind);
      out.push(...nested);
      continue;
    }

    if (tag === 'li') {
      const checkbox = el.querySelector('input[type="checkbox"]') as HTMLInputElement | null;
      const isTodo = checkbox !== null || el.getAttribute('data-ravz-block-kind') === 'core.todo_item';
      const segs = collectInlineSegments(el, [], budget);
      const childLists: SliceNodeWire[] = [];
      for (let ci = 0; ci < el.children.length; ci++) {
        const sub = el.children[ci]!;
        const subTag = sub.tagName.toLowerCase();
        if (subTag === 'ul' || subTag === 'ol') {
          childLists.push(...parseHtmlContainerToNodes(sub, budget, subTag === 'ol' ? 'numbered' : 'bullet'));
        }
      }
      budget.blocks++;
      if (isTodo) {
        const checked = Boolean(checkbox?.checked || el.getAttribute('data-ravz-checked') === 'true');
        out.push({
          type: 'core.todo_item',
          content: segs,
          properties: { checked },
          children: childLists,
        });
      } else if (inheritedListKind === 'numbered') {
        out.push({
          type: 'core.numbered_list_item',
          content: segs,
          children: childLists,
        });
      } else {
        out.push({
          type: 'core.bullet_list_item',
          content: segs,
          children: childLists,
        });
      }
      continue;
    }

    // Generic container (`div`, `section`, `article`, etc.)
    if (tag !== 'p' && hasBlockChild(el)) {
      out.push(...parseHtmlContainerToNodes(el, budget, inheritedListKind));
      continue;
    }

    const segs = collectInlineSegments(el, extractInlineMarks(el), budget);
    const plain = segs.map((s) => (s.kind === 'hardBreak' ? '\n' : s.text ?? '')).join('').trim();
    if (plain.length > 0 || tag === 'p') {
      budget.blocks++;
      out.push({ type: 'core.paragraph', content: segs, children: [] });
    }
  }

  flushInlineBuffer();
  return out;
}

/**
 * Converts untrusted HTML into a canonical Ravz `DocumentSlice` JSON string, or `null` when empty.
 */
export function decodeHtmlToSliceJson(rawHtml: string): string | null {
  if (typeof DOMParser === 'undefined') return null;
  const trimmed = rawHtml.trim();
  if (trimmed.length === 0) return null;
  const doc = new DOMParser().parseFromString(trimmed, 'text/html');
  const body = doc.body;
  if (!body) return null;

  const budget = { visited: 0, blocks: 0 };
  const nodes = parseHtmlContainerToNodes(body, budget);
  if (nodes.length === 0) return null;

  const envelope: SliceEnvelopeWire = { sliceVersion: 1, nodes };
  return JSON.stringify(envelope);
}

function encodeSegmentsToHtml(segments: readonly SliceSegmentWire[]): string {
  let html = '';
  for (const seg of segments) {
    if (seg.kind === 'hardBreak') {
      html += '<br>';
      continue;
    }
    let chunk = escapeHtml(seg.text ?? '');
    for (const m of seg.marks ?? []) {
      if (m.type === 'bold') chunk = `<strong>${chunk}</strong>`;
      else if (m.type === 'italic') chunk = `<em>${chunk}</em>`;
      else if (m.type === 'underline') chunk = `<u>${chunk}</u>`;
      else if (m.type === 'strikethrough') chunk = `<s>${chunk}</s>`;
      else if (m.type === 'code') chunk = `<code>${chunk}</code>`;
      else if (m.type === 'link' && m.href) {
        const safe = sanitizeLinkUrl(m.href);
        if (safe) {
          const titleAttr = m.title ? ` title="${escapeHtml(m.title)}"` : '';
          chunk = `<a href="${escapeHtml(safe)}"${titleAttr}>${chunk}</a>`;
        }
      } else if (m.type === 'textColor' && m.color) {
        chunk = `<span data-ravz-text-color="${escapeHtml(m.color)}" style="color:${escapeHtml(m.color)}">${chunk}</span>`;
      } else if (m.type === 'highlight' && m.color) {
        chunk = `<mark data-ravz-highlight-color="${escapeHtml(m.color)}" style="background-color:${escapeHtml(m.color)}">${chunk}</mark>`;
      }
    }
    html += chunk;
  }
  return html;
}

function encodeSliceNodeToHtml(node: SliceNodeWire): string {
  const inner = encodeSegmentsToHtml(node.content ?? []);
  const childrenHtml = (node.children ?? []).map(encodeSliceNodeToHtml).join('');
  const props = node.properties ?? {};

  switch (node.type) {
    case 'core.heading': {
      const lvl = Math.min(3, Math.max(1, Number(props.level ?? 1)));
      return `<h${lvl}>${inner}</h${lvl}>`;
    }
    case 'core.bullet_list_item':
      return `<ul><li>${inner}${childrenHtml}</li></ul>`;
    case 'core.numbered_list_item':
      return `<ol><li>${inner}${childrenHtml}</li></ol>`;
    case 'core.todo_item': {
      const checked = props.checked === true ? ' checked' : '';
      return `<ul><li data-ravz-block-kind="core.todo_item" data-ravz-checked="${props.checked === true ? 'true' : 'false'}"><input type="checkbox"${checked}>${inner}${childrenHtml}</li></ul>`;
    }
    case 'core.quote':
      return `<blockquote>${inner}${childrenHtml}</blockquote>`;
    case 'core.callout':
      return `<aside>${inner}${childrenHtml}</aside>`;
    case 'core.code': {
      const lang = typeof props.language === 'string' && props.language.length > 0 ? props.language : 'plain';
      return `<pre data-ravz-code-language="${escapeHtml(lang)}"><code class="language-${escapeHtml(lang)}">${inner}</code></pre>`;
    }
    case 'core.divider':
      return '<hr>';
    case 'core.table': {
      const rows = Array.isArray(props.rows) ? (props.rows as string[][]) : [];
      const hasHeader = props.has_header_row === true;
      const rowsHtml = rows
        .map((r, ri) => {
          const cellTag = hasHeader && ri === 0 ? 'th' : 'td';
          const cells = r.map((c) => `<${cellTag}>${escapeHtml(String(c ?? ''))}</${cellTag}>`).join('');
          return `<tr>${cells}</tr>`;
        })
        .join('');
      return `<table><tbody>${rowsHtml}</tbody></table>`;
    }
    default:
      return `<p>${inner}</p>${childrenHtml}`;
  }
}

/**
 * Encodes a Ravz `DocumentSlice` JSON payload into semantic HTML for external clipboard interoperability.
 */
export function encodeSliceJsonToHtml(sliceJson: string): string | null {
  try {
    const parsed = JSON.parse(sliceJson) as Partial<SliceEnvelopeWire>;
    if (!parsed || !Array.isArray(parsed.nodes) || parsed.nodes.length === 0) return null;
    return parsed.nodes.map(encodeSliceNodeToHtml).join('');
  } catch {
    return null;
  }
}

/**
 * Built-in zero-dependency HTML rich-text clipboard codec (`text/html`).
 * @public
 */
export const htmlClipboardCodec: ClipboardCodec = Object.freeze<ClipboardCodec>({
  id: 'ravz.html',
  mimeTypes: ['text/html'],
  encode(exported: ExportedSelectionPayload): Readonly<Record<string, string>> {
    if (exported.isEmpty || !exported.sliceJson) return {};
    const html = encodeSliceJsonToHtml(exported.sliceJson);
    return html ? { 'text/html': html } : {};
  },
  decode(payloads: Readonly<Record<string, string>>): DecodedClipboardIntent | null {
    const rawHtml = payloads['text/html'];
    if (typeof rawHtml !== 'string' || rawHtml.trim().length === 0) return null;
    const sliceJson = decodeHtmlToSliceJson(rawHtml);
    return sliceJson ? { kind: 'slice', sliceJson } : null;
  },
});
