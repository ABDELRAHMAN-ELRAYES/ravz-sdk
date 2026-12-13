/**
 * Deterministic, whitespace-normalized canonical DOM serializer and projection extractor
 * for `WEB-001` consistency checking, golden DOM contract tests, and XSS canary verification.
 */

export interface CanonicalDomNode {
  readonly kind: 'element' | 'text';
  readonly tag?: string;
  readonly attrs?: Readonly<Record<string, string>>;
  readonly text?: string;
  readonly children?: readonly CanonicalDomNode[];
}

const CONTRACT_ATTR_ALLOWLIST = new Set([
  'role',
  'dir',
  'lang',
  'href',
  'rel',
  'target',
  'alt',
  'src',
  'scope',
  'tabindex',
  'contenteditable',
  'spellcheck',
  'translate',
  'aria-label',
  'aria-labelledby',
  'aria-describedby',
  'aria-multiline',
  'aria-readonly',
  'aria-disabled',
  'aria-checked',
  'aria-expanded',
  'aria-pressed',
  'aria-selected',
  'aria-orientation',
  'aria-level',
  'aria-posinset',
  'aria-setsize',
  'aria-rowcount',
  'aria-colcount',
  'aria-rowindex',
  'aria-colindex',
  'aria-hidden',
  'aria-live',
  'aria-atomic',
  'aria-haspopup',
  'aria-controls',
]);

export function isContractAttribute(name: string): boolean {
  return (
    name.startsWith('data-ravz-') ||
    name.startsWith('data-state') ||
    name.startsWith('data-disabled') ||
    name.startsWith('data-active') ||
    name.startsWith('data-orientation') ||
    name.startsWith('data-focus-visible') ||
    CONTRACT_ATTR_ALLOWLIST.has(name)
  );
}

export function extractCanonicalDomTree(node: Node): CanonicalDomNode | null {
  if (node.nodeType === 3) {
    // TEXT_NODE
    const text = node.nodeValue ?? '';
    if (text.length === 0) return null;
    return { kind: 'text', text };
  }
  if (node.nodeType !== 1) {
    return null;
  }
  const el = node as Element;
  if (el.getAttribute('data-ravz-announcer') === 'true') {
    return null;
  }
  const tag = el.tagName.toLowerCase();
  const attrNames = el
    .getAttributeNames()
    .filter((n) => isContractAttribute(n))
    .sort();
  const attrs: Record<string, string> = {};
  for (const name of attrNames) {
    const val = el.getAttribute(name);
    if (val !== null) {
      attrs[name] = val;
    }
  }
  // Island inner developer DOM is opaque to engine render tree (WEB-005)
  if (el.hasAttribute('data-ravz-island')) {
    return { kind: 'element', tag, attrs, children: [] };
  }
  const children: CanonicalDomNode[] = [];
  for (let child = el.firstChild; child !== null; child = child.nextSibling) {
    const converted = extractCanonicalDomTree(child);
    if (converted !== null) {
      // Coalesce adjacent text nodes so split text nodes compare canonically
      const prev = children[children.length - 1];
      if (prev && prev.kind === 'text' && converted.kind === 'text') {
        children[children.length - 1] = {
          kind: 'text',
          text: (prev.text ?? '') + (converted.text ?? ''),
        };
      } else {
        children.push(converted);
      }
    }
  }
  return { kind: 'element', tag, attrs, children };
}

function escapeXml(raw: string): string {
  return raw
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

export function serializeCanonicalDom(root: Element): string {
  const tree = extractCanonicalDomTree(root);
  if (!tree) return '';
  const render = (n: CanonicalDomNode): string => {
    if (n.kind === 'text') {
      return escapeXml(n.text ?? '');
    }
    const attrPairs = Object.entries(n.attrs ?? {})
      .map(([k, v]) => `${k}="${escapeXml(v)}"`)
      .join(' ');
    const open = attrPairs.length > 0 ? `<${n.tag} ${attrPairs}>` : `<${n.tag}>`;
    if (n.tag === 'br' || n.tag === 'hr' || n.tag === 'img') {
      return open.slice(0, -1) + '/>';
    }
    const inner = (n.children ?? []).map(render).join('');
    return `${open}${inner}</${n.tag}>`;
  };
  return render(tree);
}

/**
 * Scans a live surface DOM subtree for any unexpected tags or attributes (for example `script`,
 * `iframe`, `object`, `embed`, `style`, or `on*` event handler attributes) during XSS corpus runs.
 */
export function scanDomForUnexpectedSinks(root: Element): readonly string[] {
  const FORBIDDEN_TAGS = new Set([
    'script',
    'style',
    'iframe',
    'object',
    'embed',
    'applet',
    'meta',
    'link',
    'base',
    'svg',
    'math',
  ]);
  const findings: string[] = [];
  const walk = (el: Element): void => {
    const tag = el.tagName.toLowerCase();
    if (FORBIDDEN_TAGS.has(tag)) {
      findings.push(`forbidden-tag:${tag}`);
    }
    for (const attr of el.getAttributeNames()) {
      const lower = attr.toLowerCase();
      if (lower.startsWith('on')) {
        findings.push(`event-handler-attr:${tag}[${lower}]`);
      }
      if (lower === 'srcdoc') {
        findings.push(`srcdoc-attr:${tag}`);
      }
      if (lower === 'href' || lower === 'src') {
        const val = (el.getAttribute(attr) ?? '').trim().toLowerCase();
        if (val.startsWith('javascript:') || val.startsWith('vbscript:')) {
          findings.push(`script-url:${tag}[${lower}]=${val}`);
        }
      }
    }
    if (!el.hasAttribute('data-ravz-island')) {
      for (let c = el.firstElementChild; c !== null; c = c.nextElementSibling) {
        walk(c);
      }
    }
  };
  walk(root);
  return findings;
}
