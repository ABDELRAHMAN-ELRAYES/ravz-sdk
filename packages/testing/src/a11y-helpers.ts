/**
 * Accessibility tree snapshot and keyboard focus-order assertion helpers (`§11.4`).
 */

export interface AriaNodeSnapshot {
  readonly tag: string;
  readonly role: string | null;
  readonly label: string | null;
  readonly labelledBy: string | null;
  readonly states: Readonly<Record<string, string>>;
  readonly children: readonly AriaNodeSnapshot[];
}

const ARIA_STATE_KEYS = [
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
  'aria-live',
] as const;

export function collectAriaTree(root: Element): AriaNodeSnapshot {
  const states: Record<string, string> = {};
  for (const k of ARIA_STATE_KEYS) {
    const v = root.getAttribute(k);
    if (v !== null) states[k] = v;
  }
  const children: AriaNodeSnapshot[] = [];
  for (let c = root.firstElementChild; c !== null; c = c.nextElementSibling) {
    if (c.getAttribute('aria-hidden') === 'true') continue;
    children.push(collectAriaTree(c));
  }
  return {
    tag: root.tagName.toLowerCase(),
    role: root.getAttribute('role'),
    label: root.getAttribute('aria-label'),
    labelledBy: root.getAttribute('aria-labelledby'),
    states,
    children,
  };
}
