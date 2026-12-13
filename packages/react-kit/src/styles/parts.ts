/**
 * Closed, documented styling-contract part vocabulary (`data-ravz-part="<name>"`) (`§7.4`, `ADR-K02`).
 * Renaming or removing a part is a breaking change guarded by `tools/styling-docs/generate.mjs --check`.
 */

/** @public */
export const RAVZ_PART_NAMES = Object.freeze([
  'root',
  'toolbar',
  'toolbar-group',
  'toolbar-button',
  'toolbar-separator',
  'toolbar-overflow',
  'menu',
  'menu-item',
  'popover',
  'dialog',
  'tooltip',
  'content',
  'selection-toolbar',
  'slash-menu',
  'block-handle',
  'block-menu',
  'link-popover',
  'image-dialog',
  'table-controls',
  'status-slot',
  'loading',
  'error',
  'header',
  'page-title',
  'meta',
  'badge',
  'stepper',
  'mode-pill',
  'color-swatch',
  'outline-panel',
  'insert-panel',
  'table-grid',
] as const);

/** @public */
export type PartName = (typeof RAVZ_PART_NAMES)[number];

/** @public */
export type PartClassNames = Partial<Record<PartName, string>>;

/**
 * Documented state data attributes mirrored by `@ravz/react-kit` parts (`§7.4`).
 * @public
 */
export const RAVZ_STATE_ATTRIBUTES = Object.freeze([
  'data-ravz-root',
  'data-ravz-portal',
  'data-ravz-theme',
  'data-ravz-part',
  'data-ravz-scroll-mode',
  'data-ravz-content-width',
  'data-ravz-toolbar-placement',
  'data-ravz-canvas',
  'data-ravz-variant',
  'data-ravz-readonly',
  'data-ravz-menu-target',
  'data-ravz-mirror-rtl',
  'data-size',
  'data-dir',
  'data-state',
  'data-active',
  'data-disabled',
  'data-variant',
  'data-orientation',
  'data-placement',
] as const);
