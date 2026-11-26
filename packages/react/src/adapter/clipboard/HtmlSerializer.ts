import type { DocumentSliceWire, WireSegmentInput } from '../../types/wire';
import { escapeHtml } from '../../utils/html';
import { isSafeHref } from '../../utils/url';

function serializeSegmentsHtml(segs: readonly WireSegmentInput[]): string {
  return segs
    .map((seg) => {
      if (seg.kind === 'hard_break') return '<br />';
      if (seg.kind === 'inline_node') {
        const label =
          typeof seg.attrs.label === 'string'
            ? seg.attrs.label
            : typeof seg.attrs.handle === 'string'
              ? seg.attrs.handle
              : `[${seg.nodeType}]`;
        return `<span data-inline-node="${escapeHtml(seg.nodeType)}">${escapeHtml(label)}</span>`;
      }
      let html = escapeHtml(seg.text);
      for (const m of seg.marks) {
        switch (m.type) {
          case 'bold':
            html = `<strong>${html}</strong>`;
            break;
          case 'italic':
            html = `<em>${html}</em>`;
            break;
          case 'underline':
            html = `<u>${html}</u>`;
            break;
          case 'strikethrough':
            html = `<s>${html}</s>`;
            break;
          case 'code':
            html = `<code>${html}</code>`;
            break;
          case 'link':
            if (isSafeHref(m.href)) {
              html = `<a href="${escapeHtml(m.href)}">${html}</a>`;
            }
            break;
          case 'textColor':
            html = `<span data-text-color="${escapeHtml(m.color)}">${html}</span>`;
            break;
          case 'highlight':
            html = `<mark data-highlight="${escapeHtml(m.color)}">${html}</mark>`;
            break;
        }
      }
      return html;
    })
    .join('');
}

/** Serializes a `DocumentSliceWire` into clean semantic HTML for external clipboard consumers. */
export function serializeSliceToHtml(slice: DocumentSliceWire): string {
  return slice.nodes
    .map((node) => {
      const inner = serializeSegmentsHtml(node.content);
      const kids = node.children.length > 0 ? serializeSliceToHtml({ nodes: node.children }) : '';
      switch (node.blockType) {
        case 'core.heading': {
          const lv = typeof node.properties.level === 'number' ? node.properties.level : 1;
          return `<h${lv}>${inner}</h${lv}>`;
        }
        case 'core.bullet_list_item':
          return `<ul><li>${inner}${kids}</li></ul>`;
        case 'core.numbered_list_item':
          return `<ol><li>${inner}${kids}</li></ol>`;
        case 'core.todo_item': {
          const checked = node.properties.checked === true ? '[x] ' : '[ ] ';
          return `<p>${checked}${inner}</p>${kids}`;
        }
        case 'core.quote':
          return `<blockquote>${inner}${kids}</blockquote>`;
        case 'core.code':
          return `<pre><code>${inner}</code></pre>`;
        case 'core.divider':
          return '<hr />';
        default:
          return `<p>${inner}</p>${kids}`;
      }
    })
    .join('');
}
