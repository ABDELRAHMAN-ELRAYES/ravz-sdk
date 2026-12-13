import type { IconName } from '@ravz/icons';
import type { MarkKindWire } from '@ravz/react';
import type { MessageKey } from '../i18n/messages';

/**
 * Closed union of built-in toolbar control identifiers (`§9.1`, `ADR-K04`).
 * Unknown identifiers fail at compile time.
 * @public
 */
export type BuiltInItemId =
  | 'undo'
  | 'redo'
  | 'block-type'
  | 'bold'
  | 'italic'
  | 'underline'
  | 'strikethrough'
  | 'code'
  | 'link'
  | 'clear-formatting'
  | 'bulleted-list'
  | 'numbered-list'
  | 'todo-list'
  | 'quote'
  | 'callout'
  | 'code-block'
  | 'divider'
  | 'image'
  | 'table'
  | 'align-left'
  | 'align-center'
  | 'align-right'
  | 'indent'
  | 'outdent';

/** @public */
export type BuiltInControlKind = 'button' | 'toggle' | 'dropdown';

/** @public */
export interface BuiltInItemMetadata {
  readonly id: BuiltInItemId;
  readonly kind: BuiltInControlKind;
  readonly commandName: string;
  readonly icon: IconName;
  readonly labelKey: MessageKey;
  readonly shortcutId?: string | undefined;
  readonly defaultGroup: string;
  /** Higher priority stays visible longer when overflowing into the More menu. */
  readonly overflowPriority: number;
  readonly estimatedWidthPx: number;
  readonly requiredMark?: MarkKindWire | undefined;
  readonly requiredBlockKind?: string | undefined;
  readonly requiresAlignment?: boolean | undefined;
  readonly requiresAssetAdapter?: boolean | undefined;
  readonly isEditingControl: boolean;
}

/** @public */
export const BUILTIN_TOOLBAR_ITEMS: Readonly<Record<BuiltInItemId, BuiltInItemMetadata>> = Object.freeze({
  undo: {
    id: 'undo',
    kind: 'button',
    commandName: 'Undo',
    icon: 'undo',
    labelKey: 'toolbar.undo',
    shortcutId: 'undo',
    defaultGroup: 'history',
    overflowPriority: 95,
    estimatedWidthPx: 34,
    isEditingControl: true,
  },
  redo: {
    id: 'redo',
    kind: 'button',
    commandName: 'Redo',
    icon: 'redo',
    labelKey: 'toolbar.redo',
    shortcutId: 'redo',
    defaultGroup: 'history',
    overflowPriority: 90,
    estimatedWidthPx: 34,
    isEditingControl: true,
  },
  'block-type': {
    id: 'block-type',
    kind: 'dropdown',
    commandName: 'ChangeBlockType',
    icon: 'text',
    labelKey: 'toolbar.blockType',
    defaultGroup: 'blockType',
    overflowPriority: 92,
    estimatedWidthPx: 112,
    isEditingControl: true,
  },
  bold: {
    id: 'bold',
    kind: 'toggle',
    commandName: 'ToggleMark',
    icon: 'bold',
    labelKey: 'toolbar.bold',
    shortcutId: 'bold',
    defaultGroup: 'marks',
    overflowPriority: 100,
    estimatedWidthPx: 34,
    requiredMark: 'bold',
    isEditingControl: true,
  },
  italic: {
    id: 'italic',
    kind: 'toggle',
    commandName: 'ToggleMark',
    icon: 'italic',
    labelKey: 'toolbar.italic',
    shortcutId: 'italic',
    defaultGroup: 'marks',
    overflowPriority: 98,
    estimatedWidthPx: 34,
    requiredMark: 'italic',
    isEditingControl: true,
  },
  underline: {
    id: 'underline',
    kind: 'toggle',
    commandName: 'ToggleMark',
    icon: 'underline',
    labelKey: 'toolbar.underline',
    shortcutId: 'underline',
    defaultGroup: 'marks',
    overflowPriority: 84,
    estimatedWidthPx: 34,
    requiredMark: 'underline',
    isEditingControl: true,
  },
  strikethrough: {
    id: 'strikethrough',
    kind: 'toggle',
    commandName: 'ToggleMark',
    icon: 'strikethrough',
    labelKey: 'toolbar.strikethrough',
    shortcutId: 'strikethrough',
    defaultGroup: 'marks',
    overflowPriority: 70,
    estimatedWidthPx: 34,
    requiredMark: 'strikethrough',
    isEditingControl: true,
  },
  code: {
    id: 'code',
    kind: 'toggle',
    commandName: 'ToggleMark',
    icon: 'code',
    labelKey: 'toolbar.code',
    shortcutId: 'code',
    defaultGroup: 'marks',
    overflowPriority: 78,
    estimatedWidthPx: 34,
    requiredMark: 'code',
    isEditingControl: true,
  },
  link: {
    id: 'link',
    kind: 'toggle',
    commandName: 'ApplyLink',
    icon: 'link',
    labelKey: 'toolbar.link',
    shortcutId: 'link',
    defaultGroup: 'marks',
    overflowPriority: 88,
    estimatedWidthPx: 34,
    requiredMark: 'link',
    isEditingControl: true,
  },
  'clear-formatting': {
    id: 'clear-formatting',
    kind: 'button',
    commandName: 'RemoveMark',
    icon: 'remove-formatting',
    labelKey: 'toolbar.clearFormatting',
    defaultGroup: 'marks',
    overflowPriority: 42,
    estimatedWidthPx: 34,
    isEditingControl: true,
  },
  'bulleted-list': {
    id: 'bulleted-list',
    kind: 'toggle',
    commandName: 'ChangeBlockType',
    icon: 'bulleted-list',
    labelKey: 'toolbar.bulletedList',
    defaultGroup: 'lists',
    overflowPriority: 82,
    estimatedWidthPx: 34,
    requiredBlockKind: 'core.bullet_list_item',
    isEditingControl: true,
  },
  'numbered-list': {
    id: 'numbered-list',
    kind: 'toggle',
    commandName: 'ChangeBlockType',
    icon: 'numbered-list',
    labelKey: 'toolbar.numberedList',
    defaultGroup: 'lists',
    overflowPriority: 76,
    estimatedWidthPx: 34,
    requiredBlockKind: 'core.numbered_list_item',
    isEditingControl: true,
  },
  'todo-list': {
    id: 'todo-list',
    kind: 'toggle',
    commandName: 'ChangeBlockType',
    icon: 'todo-list',
    labelKey: 'toolbar.todoList',
    defaultGroup: 'lists',
    overflowPriority: 74,
    estimatedWidthPx: 34,
    requiredBlockKind: 'core.todo_item',
    isEditingControl: true,
  },
  quote: {
    id: 'quote',
    kind: 'toggle',
    commandName: 'ChangeBlockType',
    icon: 'quote',
    labelKey: 'toolbar.quote',
    defaultGroup: 'lists',
    overflowPriority: 64,
    estimatedWidthPx: 34,
    requiredBlockKind: 'core.quote',
    isEditingControl: true,
  },
  callout: {
    id: 'callout',
    kind: 'toggle',
    commandName: 'ChangeBlockType',
    icon: 'callout',
    labelKey: 'toolbar.callout',
    defaultGroup: 'lists',
    overflowPriority: 52,
    estimatedWidthPx: 34,
    requiredBlockKind: 'core.callout',
    isEditingControl: true,
  },
  'code-block': {
    id: 'code-block',
    kind: 'toggle',
    commandName: 'ChangeBlockType',
    icon: 'code-block',
    labelKey: 'toolbar.codeBlock',
    defaultGroup: 'lists',
    overflowPriority: 60,
    estimatedWidthPx: 34,
    requiredBlockKind: 'core.code',
    isEditingControl: true,
  },
  divider: {
    id: 'divider',
    kind: 'button',
    commandName: 'InsertBlockAfter',
    icon: 'divider',
    labelKey: 'toolbar.divider',
    defaultGroup: 'insert',
    overflowPriority: 48,
    estimatedWidthPx: 34,
    requiredBlockKind: 'core.divider',
    isEditingControl: true,
  },
  image: {
    id: 'image',
    kind: 'button',
    commandName: 'InsertBlockAfter',
    icon: 'image',
    labelKey: 'toolbar.image',
    defaultGroup: 'insert',
    overflowPriority: 66,
    estimatedWidthPx: 34,
    requiredBlockKind: 'core.image',
    requiresAssetAdapter: true,
    isEditingControl: true,
  },
  table: {
    id: 'table',
    kind: 'button',
    commandName: 'InsertBlockAfter',
    icon: 'table',
    labelKey: 'toolbar.table',
    defaultGroup: 'insert',
    overflowPriority: 56,
    estimatedWidthPx: 34,
    requiredBlockKind: 'core.table',
    isEditingControl: true,
  },
  'align-left': {
    id: 'align-left',
    kind: 'toggle',
    commandName: 'UpdateBlockProperties',
    icon: 'align-left',
    labelKey: 'toolbar.alignLeft',
    defaultGroup: 'align',
    overflowPriority: 46,
    estimatedWidthPx: 34,
    requiresAlignment: true,
    isEditingControl: true,
  },
  'align-center': {
    id: 'align-center',
    kind: 'toggle',
    commandName: 'UpdateBlockProperties',
    icon: 'align-center',
    labelKey: 'toolbar.alignCenter',
    defaultGroup: 'align',
    overflowPriority: 44,
    estimatedWidthPx: 34,
    requiresAlignment: true,
    isEditingControl: true,
  },
  'align-right': {
    id: 'align-right',
    kind: 'toggle',
    commandName: 'UpdateBlockProperties',
    icon: 'align-right',
    labelKey: 'toolbar.alignRight',
    defaultGroup: 'align',
    overflowPriority: 40,
    estimatedWidthPx: 34,
    requiresAlignment: true,
    isEditingControl: true,
  },
  indent: {
    id: 'indent',
    kind: 'button',
    commandName: 'IndentBlock',
    icon: 'indent',
    labelKey: 'toolbar.indent',
    shortcutId: 'indent',
    defaultGroup: 'structure',
    overflowPriority: 58,
    estimatedWidthPx: 34,
    isEditingControl: true,
  },
  outdent: {
    id: 'outdent',
    kind: 'button',
    commandName: 'OutdentBlock',
    icon: 'outdent',
    labelKey: 'toolbar.outdent',
    shortcutId: 'outdent',
    defaultGroup: 'structure',
    overflowPriority: 54,
    estimatedWidthPx: 34,
    isEditingControl: true,
  },
});

/** @public */
export function isBuiltInItemId(value: string): value is BuiltInItemId {
  return Object.prototype.hasOwnProperty.call(BUILTIN_TOOLBAR_ITEMS, value);
}
