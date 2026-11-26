import type { PropertyValueJson } from '../types/wire';

export const CALLOUT_ICONS = ['💡', '📌', '⚡', '✅', '⚠️', '🚀'] as const;

export const CODE_LANGUAGES = [
  'plain',
  'typescript',
  'javascript',
  'rust',
  'python',
  'json',
  'bash',
  'sql',
  'css',
  'html',
] as const;

export const TURN_INTO_SPECS: ReadonlyArray<{
  readonly id: string;
  readonly label: string;
  readonly newType: string;
  readonly newProperties?: Record<string, PropertyValueJson>;
}> = [
  { id: 'turn-p', label: 'Text', newType: 'core.paragraph' },
  { id: 'turn-h1', label: 'Heading 1', newType: 'core.heading', newProperties: { level: 1 } },
  { id: 'turn-h2', label: 'Heading 2', newType: 'core.heading', newProperties: { level: 2 } },
  { id: 'turn-h3', label: 'Heading 3', newType: 'core.heading', newProperties: { level: 3 } },
  { id: 'turn-todo', label: 'To-do list', newType: 'core.todo_item', newProperties: { checked: false } },
  { id: 'turn-bullet', label: 'Bulleted list', newType: 'core.bullet_list_item' },
  { id: 'turn-number', label: 'Numbered list', newType: 'core.numbered_list_item' },
  { id: 'turn-quote', label: 'Quote', newType: 'core.quote' },
  { id: 'turn-code', label: 'Code', newType: 'core.code', newProperties: { language: 'plain' } },
  { id: 'turn-toggle', label: 'Toggle', newType: 'core.toggle', newProperties: { collapsed: false } },
  { id: 'turn-callout', label: 'Callout', newType: 'core.callout', newProperties: { icon: '💡' } },
];
