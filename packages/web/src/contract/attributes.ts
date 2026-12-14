/**
 * Public DOM Contract & Functional CSSOM Style Vocabulary (`@ravz/web`, §6.4, ADR-W07, ADR-W11).
 *
 * Phase 7 (`@ravz/react-kit`) and consumer stylesheets target these attributes exclusively.
 * Zero CSS files or inline `style="..."` attribute strings are ever written; functional styles
 * required for editing behavior are applied strictly via CSSOM property assignments (`element.style.*`).
 */

/**
 * Documented `data-ravz-*` attribute names emitted on surface and block DOM elements.
 * @public
 */
export const DOM_CONTRACT_ATTRIBUTES = Object.freeze({
  surface: 'data-ravz-surface',
  mode: 'data-ravz-mode',
  composing: 'data-ravz-composing',
  placeholder: 'data-ravz-placeholder',
  empty: 'data-ravz-empty',
  blockId: 'data-ravz-block-id',
  blockKind: 'data-ravz-block-kind',
  blockRole: 'data-ravz-block-role',
  blockClass: 'data-ravz-block-class',
  contentSlot: 'data-ravz-content',
  childrenSlot: 'data-ravz-children',
  nestingDepth: 'data-ravz-depth',
  level: 'data-ravz-level',
  listMarker: 'data-ravz-list-marker',
  listStyle: 'data-ravz-list-style',
  selected: 'data-ravz-selected',
  mark: 'data-ravz-mark',
  inlineRole: 'data-ravz-inline-role',
  atom: 'data-ravz-atom',
  filler: 'data-ravz-filler',
  hardBreak: 'data-ravz-hard-break',
  decoration: 'data-ravz-decoration',
  island: 'data-ravz-island',
  islandSupported: 'data-ravz-island-supported',
  announcer: 'data-ravz-announcer',
  textColor: 'data-ravz-text-color',
  highlightColor: 'data-ravz-highlight',
} as const);

/**
 * Closed list of CSSOM functional style assignments permitted in `@ravz/web` (§6.4).
 * Tested under strict `style-src 'none'` CSP to verify zero inline-style violations.
 * @public
 */
export const FUNCTIONAL_STYLE_CONTRACT = Object.freeze({
  surfaceEditable: Object.freeze({
    whiteSpace: 'pre-wrap',
    wordBreak: 'break-word',
    overflowWrap: 'anywhere',
    outline: 'none',
  }),
  nonEditableAtom: Object.freeze({
    userSelect: 'none',
  }),
  islandContainer: Object.freeze({
    userSelect: 'none',
  }),
  liveAnnouncer: Object.freeze({
    position: 'absolute',
    width: '1px',
    height: '1px',
    padding: '0',
    margin: '-1px',
    overflow: 'hidden',
    clipPath: 'inset(50%)',
    whiteSpace: 'nowrap',
    borderWidth: '0',
  }),
} as const);

export function applyCssomStyles(
  el: HTMLElement,
  spec: Readonly<Record<string, string>>,
): void {
  const styleObj = el.style as unknown as Record<string, string>;
  for (const [prop, val] of Object.entries(spec)) {
    styleObj[prop] = val;
  }
}

/**
 * Semantic HTML element tag mapping for built-in `BlockRole` / `kind` (`§6.3.4`).
 * @public
 */
export function resolveBlockTagName(kind: string, role: string, attrs: Readonly<Record<string, unknown>>): string {
  if (kind === 'core.heading' || role === 'block.heading') {
    const rawLevel = Number(attrs.headingLevel ?? attrs.level ?? 1);
    const level = rawLevel >= 1 && rawLevel <= 6 ? Math.floor(rawLevel) : 1;
    return `h${Math.min(level, 3)}`;
  }
  if (kind === 'core.paragraph' || role === 'block.paragraph') return 'p';
  if (kind === 'core.quote' || role === 'block.blockquote') return 'blockquote';
  if (kind === 'core.code' || role === 'block.code') return 'pre';
  if (kind === 'core.divider' || role === 'block.divider') return 'hr';
  if (kind === 'core.image' || role === 'block.image') return 'figure';
  if (kind === 'core.table' || role === 'block.table') return 'div';
  if (kind === 'core.table_row' || role === 'block.table_row') return 'tr';
  if (kind === 'core.table_cell' || role === 'block.table_cell') {
    return attrs.header === true ? 'th' : 'td';
  }
  return 'div';
}

/**
 * Semantic inline element mapping for `InlineRole` / mark names (`§6.3.4`).
 * @public
 */
export function resolveInlineRoleTag(role: string): {
  readonly tag: 'strong' | 'em' | 'u' | 's' | 'code' | 'mark' | 'span';
  readonly markName: string;
} {
  switch (role) {
    case 'inline.bold':
    case 'bold':
      return { tag: 'strong', markName: 'bold' };
    case 'inline.italic':
    case 'italic':
      return { tag: 'em', markName: 'italic' };
    case 'inline.underline':
    case 'underline':
      return { tag: 'u', markName: 'underline' };
    case 'inline.strikethrough':
    case 'strikethrough':
      return { tag: 's', markName: 'strikethrough' };
    case 'inline.code':
    case 'code':
      return { tag: 'code', markName: 'code' };
    case 'inline.highlight':
    case 'highlight':
      return { tag: 'mark', markName: 'highlight' };
    case 'inline.text_color':
    case 'inline.textColor':
    case 'textColor':
      return { tag: 'span', markName: 'textColor' };
    default:
      return { tag: 'span', markName: role };
  }
}
