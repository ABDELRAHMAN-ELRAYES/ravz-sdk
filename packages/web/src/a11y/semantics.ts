/**
 * Table-driven WAI-ARIA 1.2 semantics projection aligned 1:1 with `contracts/a11y/semantics.json`
 * (all 23 canonical `A11yRole` entries) plus coalesced polite live-region announcements
 * (`@ravz/web/src/a11y/semantics.ts`, §11.1–§11.2, ADR-W09).
 */

import { applyCssomStyles, DOM_CONTRACT_ATTRIBUTES, FUNCTIONAL_STYLE_CONTRACT } from '../contract/attributes';
import type { MessageCatalog } from './messages';

export interface WireSemanticsState {
  readonly readOnly?: boolean;
  readonly disabled?: boolean;
  readonly checked?: boolean;
  readonly expanded?: boolean;
  readonly selected?: boolean;
}

export interface WireSemanticsTable {
  readonly rowCount?: number;
  readonly colCount?: number;
  readonly rowIndex?: number;
  readonly colIndex?: number;
  readonly rowSpan?: number;
  readonly colSpan?: number;
}

export interface WireSemantics {
  readonly role?: string;
  readonly name?: string | null;
  readonly description?: string | null;
  readonly level?: number | null;
  readonly posInSet?: number | null;
  readonly setSize?: number | null;
  readonly direction?: 'ltr' | 'rtl' | 'auto' | string;
  readonly language?: string | null;
  readonly state?: WireSemanticsState;
  readonly table?: WireSemanticsTable | null;
}

interface RoleMappingSpec {
  readonly ariaRole: string | null;
  readonly omitRoleWhenNativeTagMatches?: readonly string[];
  readonly hiddenFromA11y?: boolean;
}

/**
 * Exact 23-role table corresponding to `contracts/a11y/semantics.json`.
 */
export const SEMANTICS_ROLE_TABLE: Readonly<Record<string, RoleMappingSpec>> = Object.freeze({
  document: { ariaRole: 'document' },
  paragraph: { ariaRole: null, omitRoleWhenNativeTagMatches: ['p'] },
  heading: { ariaRole: 'heading', omitRoleWhenNativeTagMatches: ['h1', 'h2', 'h3', 'h4', 'h5', 'h6'] },
  listItem: { ariaRole: 'listitem', omitRoleWhenNativeTagMatches: ['li'] },
  checkboxItem: { ariaRole: 'checkbox' },
  disclosure: { ariaRole: 'group' },
  blockquote: { ariaRole: 'blockquote', omitRoleWhenNativeTagMatches: ['blockquote'] },
  note: { ariaRole: 'note' },
  codeBlock: { ariaRole: null, omitRoleWhenNativeTagMatches: ['pre'] },
  separator: { ariaRole: 'separator', omitRoleWhenNativeTagMatches: ['hr'] },
  image: { ariaRole: 'figure', omitRoleWhenNativeTagMatches: ['figure', 'img'] },
  attachment: { ariaRole: 'group' },
  bookmark: { ariaRole: 'article' },
  table: { ariaRole: 'table', omitRoleWhenNativeTagMatches: ['table'] },
  row: { ariaRole: 'row', omitRoleWhenNativeTagMatches: ['tr'] },
  cell: { ariaRole: 'cell', omitRoleWhenNativeTagMatches: ['td'] },
  columnHeader: { ariaRole: 'columnheader', omitRoleWhenNativeTagMatches: ['th'] },
  rowHeader: { ariaRole: 'rowheader', omitRoleWhenNativeTagMatches: ['th'] },
  link: { ariaRole: 'link', omitRoleWhenNativeTagMatches: ['a'] },
  island: { ariaRole: 'region' },
  group: { ariaRole: 'group' },
  unsupported: { ariaRole: 'group' },
  decorativeHidden: { ariaRole: 'presentation', hiddenFromA11y: true },
});

function setOrRemoveAttr(el: Element, name: string, value: string | null | undefined): void {
  if (value === null || value === undefined || value === '') {
    el.removeAttribute(name);
  } else {
    el.setAttribute(name, value);
  }
}

const ARIA_SELECTED_ROLES = new Set([
  'row',
  'columnheader',
  'rowheader',
  'gridcell',
  'option',
  'tab',
  'treeitem',
]);
const ARIA_CHECKED_ROLES = new Set([
  'checkbox',
  'menuitemcheckbox',
  'option',
  'radio',
  'switch',
]);
const ARIA_EXPANDED_ROLES = new Set([
  'application',
  'button',
  'checkbox',
  'combobox',
  'gridcell',
  'link',
  'listbox',
  'menuitem',
  'row',
  'rowheader',
  'tab',
  'treeitem',
]);
const ARIA_READONLY_ROLES = new Set([
  'checkbox',
  'combobox',
  'grid',
  'gridcell',
  'listbox',
  'radiogroup',
  'slider',
  'spinbutton',
  'textbox',
  'columnheader',
  'rowheader',
  'searchbox',
  'switch',
  'treegrid',
]);

export function applyBlockSemantics(
  el: HTMLElement,
  semantics: WireSemantics | undefined,
  kind: string,
  messages: MessageCatalog,
): void {
  if (!semantics || !semantics.role) return;
  const spec = SEMANTICS_ROLE_TABLE[semantics.role] ?? SEMANTICS_ROLE_TABLE.group!;
  const tag = el.tagName.toLowerCase();

  if (spec.hiddenFromA11y) {
    el.setAttribute('aria-hidden', 'true');
    el.setAttribute('role', 'presentation');
    return;
  }
  el.removeAttribute('aria-hidden');

  const nativeMatches = spec.omitRoleWhenNativeTagMatches?.includes(tag) ?? false;
  if (spec.ariaRole && !nativeMatches) {
    el.setAttribute('role', spec.ariaRole);
  } else {
    el.removeAttribute('role');
  }
  const effectiveRole = spec.ariaRole ?? tag;

  // Name resolution with fallback for unsupported/island roles
  let resolvedName = semantics.name ?? null;
  if (!resolvedName && semantics.role === 'unsupported') {
    resolvedName = messages.unsupportedBlockLabel({ kind });
  } else if (!resolvedName && semantics.role === 'island') {
    resolvedName = messages.islandDefaultLabel({ kind });
  }
  if (tag !== 'figure' && tag !== 'img') {
    setOrRemoveAttr(el, 'aria-label', resolvedName);
  }

  // Direction & language
  if (semantics.direction === 'rtl' || semantics.direction === 'ltr' || semantics.direction === 'auto') {
    el.setAttribute('dir', semantics.direction);
  }
  setOrRemoveAttr(el, 'lang', semantics.language ?? null);

  // Hierarchical / list coordinates
  if (typeof semantics.level === 'number' && !nativeMatches) {
    el.setAttribute('aria-level', String(semantics.level));
  } else if (semantics.role === 'listItem' && typeof semantics.level === 'number') {
    el.setAttribute('aria-level', String(semantics.level));
  } else {
    el.removeAttribute('aria-level');
  }
  setOrRemoveAttr(
    el,
    'aria-posinset',
    typeof semantics.posInSet === 'number' ? String(semantics.posInSet) : null,
  );
  setOrRemoveAttr(
    el,
    'aria-setsize',
    typeof semantics.setSize === 'number' ? String(semantics.setSize) : null,
  );

  // States: only apply ARIA state attributes permitted by WAI-ARIA 1.2 on `effectiveRole`
  const st = semantics.state;
  setOrRemoveAttr(
    el,
    'aria-checked',
    typeof st?.checked === 'boolean' && ARIA_CHECKED_ROLES.has(effectiveRole)
      ? String(st.checked)
      : null,
  );
  if (typeof st?.expanded === 'boolean') {
    el.setAttribute('data-ravz-expanded', String(st.expanded));
    setOrRemoveAttr(
      el,
      'aria-expanded',
      ARIA_EXPANDED_ROLES.has(effectiveRole) ? String(st.expanded) : null,
    );
  } else {
    el.removeAttribute('data-ravz-expanded');
    el.removeAttribute('aria-expanded');
  }
  setOrRemoveAttr(
    el,
    'aria-selected',
    typeof st?.selected === 'boolean' && ARIA_SELECTED_ROLES.has(effectiveRole)
      ? String(st.selected)
      : null,
  );
  setOrRemoveAttr(
    el,
    'aria-disabled',
    st?.disabled === true ? 'true' : null,
  );
  if (semantics.role === 'unsupported' && ARIA_READONLY_ROLES.has(effectiveRole)) {
    el.setAttribute('aria-readonly', 'true');
  } else {
    el.removeAttribute('aria-readonly');
  }

  // Table coordinates (`contracts/a11y/semantics.json` 1-based ARIA row/col indices)
  const tbl = semantics.table;
  if (tbl) {
    setOrRemoveAttr(el, 'aria-rowcount', typeof tbl.rowCount === 'number' ? String(tbl.rowCount) : null);
    setOrRemoveAttr(el, 'aria-colcount', typeof tbl.colCount === 'number' ? String(tbl.colCount) : null);
    setOrRemoveAttr(el, 'aria-rowindex', typeof tbl.rowIndex === 'number' ? String(tbl.rowIndex + 1) : null);
    setOrRemoveAttr(el, 'aria-colindex', typeof tbl.colIndex === 'number' ? String(tbl.colIndex + 1) : null);
    if (tag === 'th') {
      el.setAttribute('scope', semantics.role === 'rowHeader' ? 'row' : 'col');
    }
  }
}

export interface LiveAnnouncer {
  announce(message: string, options?: { readonly isComposing?: boolean }): void;
  dispose(): void;
}

/**
 * Single polite `aria-live` region per surface; coalesces announcements across microtasks/timers
 * and suppresses announcements during IME composition (`§11.2`).
 */
export function createLiveAnnouncer(
  container: HTMLElement,
  doc: Document,
  trackResource?: (category: 'announcer' | 'timer', label: string) => () => void,
): LiveAnnouncer {
  const region = doc.createElement('div');
  region.setAttribute(DOM_CONTRACT_ATTRIBUTES.announcer, 'true');
  region.setAttribute('role', 'status');
  region.setAttribute('aria-live', 'polite');
  region.setAttribute('aria-atomic', 'true');
  applyCssomStyles(region, FUNCTIONAL_STYLE_CONTRACT.liveAnnouncer);
  container.appendChild(region);

  const releaseRegion = trackResource ? trackResource('announcer', 'live-region') : () => {};
  let timerId: ReturnType<typeof setTimeout> | null = null;
  let releaseTimer: (() => void) | null = null;
  let disposed = false;

  const clearPendingTimer = (): void => {
    if (timerId !== null) {
      clearTimeout(timerId);
      timerId = null;
    }
    if (releaseTimer) {
      releaseTimer();
      releaseTimer = null;
    }
  };

  return {
    announce(message: string, options?: { readonly isComposing?: boolean }): void {
      if (disposed || options?.isComposing || !message) return;
      clearPendingTimer();
      releaseTimer = trackResource ? trackResource('timer', 'live-announce-coalesce') : null;
      timerId = setTimeout(() => {
        timerId = null;
        if (releaseTimer) {
          releaseTimer();
          releaseTimer = null;
        }
        if (!disposed) {
          region.textContent = message;
        }
      }, 40);
    },
    dispose(): void {
      if (disposed) return;
      disposed = true;
      clearPendingTimer();
      if (region.parentNode) {
        region.parentNode.removeChild(region);
      }
      releaseRegion();
    },
  };
}
