import type { ToolbarItem, ToolbarPreset } from './config';

/** @public */
export const DEFAULT_TOOLBAR_ITEMS: readonly ToolbarItem[] = Object.freeze([
  {
    type: 'group',
    id: 'history',
    label: 'toolbar.group.history',
    items: ['undo', 'redo'],
  },
  { type: 'separator' },
  {
    type: 'group',
    id: 'blockType',
    label: 'toolbar.group.blockType',
    items: ['block-type'],
  },
  { type: 'separator' },
  {
    type: 'group',
    id: 'marks',
    label: 'toolbar.group.marks',
    items: ['bold', 'italic', 'underline', 'strikethrough', 'code', 'link'],
  },
  { type: 'separator' },
  {
    type: 'group',
    id: 'lists',
    label: 'toolbar.group.lists',
    items: ['bulleted-list', 'numbered-list', 'todo-list', 'quote', 'callout', 'code-block'],
  },
  { type: 'separator' },
  {
    type: 'group',
    id: 'align',
    label: 'toolbar.group.align',
    items: ['align-left', 'align-center', 'align-right'],
  },
  { type: 'separator' },
  {
    type: 'group',
    id: 'structure',
    label: 'toolbar.group.structure',
    items: ['indent', 'outdent'],
  },
  { type: 'separator' },
  {
    type: 'group',
    id: 'insert',
    label: 'toolbar.group.insert',
    items: ['image', 'table', 'divider'],
  },
]);

/** @public */
export const DOCUMENT_TOOLBAR_ITEMS: readonly ToolbarItem[] = Object.freeze([
  {
    type: 'group',
    id: 'history',
    label: 'toolbar.group.history',
    items: ['undo', 'redo'],
  },
  { type: 'separator' },
  {
    type: 'group',
    id: 'blockType',
    label: 'toolbar.group.blockType',
    items: ['block-type'],
  },
  { type: 'separator' },
  {
    type: 'group',
    id: 'marks',
    label: 'toolbar.group.marks',
    items: ['bold', 'italic', 'underline', 'strikethrough', 'code'],
  },
  { type: 'separator' },
  {
    type: 'group',
    id: 'insert',
    label: 'toolbar.group.insert',
    items: ['link', 'image', 'table', 'divider'],
  },
  { type: 'separator' },
  {
    type: 'group',
    id: 'lists',
    label: 'toolbar.group.lists',
    items: ['bulleted-list', 'numbered-list', 'todo-list', 'quote', 'callout', 'code-block'],
  },
  { type: 'separator' },
  {
    type: 'group',
    id: 'align',
    label: 'toolbar.group.align',
    items: ['align-left', 'align-center', 'align-right'],
  },
  { type: 'separator' },
  {
    type: 'group',
    id: 'structure',
    label: 'toolbar.group.structure',
    items: ['indent', 'outdent'],
  },
]);

/** @public */
export const MINIMAL_TOOLBAR_ITEMS: readonly ToolbarItem[] = Object.freeze([
  {
    type: 'group',
    id: 'marks',
    label: 'toolbar.group.marks',
    items: ['bold', 'italic', 'underline', 'code', 'link'],
  },
  { type: 'separator' },
  {
    type: 'group',
    id: 'history',
    label: 'toolbar.group.history',
    items: ['undo', 'redo'],
  },
]);

/** @public */
export const COMPACT_TOOLBAR_ITEMS: readonly ToolbarItem[] = Object.freeze([
  {
    type: 'group',
    id: 'blockType',
    label: 'toolbar.group.blockType',
    items: ['block-type'],
  },
  { type: 'separator' },
  {
    type: 'group',
    id: 'marks',
    label: 'toolbar.group.marks',
    items: ['bold', 'italic', 'link'],
  },
  { type: 'separator' },
  {
    type: 'group',
    id: 'history',
    label: 'toolbar.group.history',
    items: ['undo', 'redo'],
  },
]);

/** @public */
export const DEFAULT_SELECTION_TOOLBAR_ITEMS: readonly ToolbarItem[] = Object.freeze([
  'bold',
  'italic',
  'underline',
  'strikethrough',
  'code',
  'link',
  { type: 'separator' },
  'block-type',
]);

export function getPresetItems(preset: ToolbarPreset): readonly ToolbarItem[] {
  if (preset === 'document') return DOCUMENT_TOOLBAR_ITEMS;
  if (preset === 'minimal') return MINIMAL_TOOLBAR_ITEMS;
  if (preset === 'compact') return COMPACT_TOOLBAR_ITEMS;
  return DEFAULT_TOOLBAR_ITEMS;
}
