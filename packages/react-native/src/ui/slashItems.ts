import type { CommandInput, PropertyValueJson } from '../types/wire';

export interface SlashCommandItem {
  readonly id: string;
  readonly label: string;
  readonly description?: string | undefined;
  readonly icon?: string | undefined;
  readonly keywords: string;
  readonly targetBlockType?: string | undefined;
  readonly targetProperties?: Readonly<Record<string, PropertyValueJson>> | undefined;
  readonly command: CommandInput;
}

export const BUILTIN_SLASH_ITEMS: readonly SlashCommandItem[] = [
  {
    id: 'paragraph',
    label: 'Text',
    description: 'Plain rich-text paragraph',
    icon: '¶',
    keywords: 'text paragraph body plain p',
    targetBlockType: 'core.paragraph',
    command: { type: 'InsertBlockAfter', blockType: 'core.paragraph' },
  },
  {
    id: 'h1',
    label: 'Heading 1',
    description: 'Large section heading',
    icon: 'H1',
    keywords: 'h1 heading title large',
    targetBlockType: 'core.heading',
    targetProperties: { level: 1 },
    command: { type: 'InsertBlockAfter', blockType: 'core.heading', properties: { level: 1 } },
  },
  {
    id: 'h2',
    label: 'Heading 2',
    description: 'Medium section heading',
    icon: 'H2',
    keywords: 'h2 heading subtitle medium',
    targetBlockType: 'core.heading',
    targetProperties: { level: 2 },
    command: { type: 'InsertBlockAfter', blockType: 'core.heading', properties: { level: 2 } },
  },
  {
    id: 'h3',
    label: 'Heading 3',
    description: 'Small section heading',
    icon: 'H3',
    keywords: 'h3 heading subheading small',
    targetBlockType: 'core.heading',
    targetProperties: { level: 3 },
    command: { type: 'InsertBlockAfter', blockType: 'core.heading', properties: { level: 3 } },
  },
  {
    id: 'todo',
    label: 'To-do list',
    description: 'Track tasks with a checkbox',
    icon: '☑',
    keywords: 'todo task check checkbox checklist',
    targetBlockType: 'core.todo_item',
    command: { type: 'InsertBlockAfter', blockType: 'core.todo_item' },
  },
  {
    id: 'bullet',
    label: 'Bulleted list',
    description: 'Create a simple bulleted list',
    icon: '•',
    keywords: 'bullet ul list unordered',
    targetBlockType: 'core.bullet_list_item',
    command: { type: 'InsertBlockAfter', blockType: 'core.bullet_list_item' },
  },
  {
    id: 'number',
    label: 'Numbered list',
    description: 'Create a list with numbering',
    icon: '1.',
    keywords: 'number ol list ordered',
    targetBlockType: 'core.numbered_list_item',
    command: { type: 'InsertBlockAfter', blockType: 'core.numbered_list_item' },
  },
  {
    id: 'toggle',
    label: 'Toggle list',
    description: 'Collapsible block with nested content',
    icon: '▶',
    keywords: 'toggle collapse accordion details',
    targetBlockType: 'core.toggle',
    command: { type: 'InsertBlockAfter', blockType: 'core.toggle' },
  },
  {
    id: 'quote',
    label: 'Quote',
    description: 'Capture a quotation',
    icon: '❝',
    keywords: 'quote blockquote citation',
    targetBlockType: 'core.quote',
    command: { type: 'InsertBlockAfter', blockType: 'core.quote' },
  },
  {
    id: 'callout',
    label: 'Callout',
    description: 'Make writing stand out',
    icon: '💡',
    keywords: 'callout note info alert box',
    targetBlockType: 'core.callout',
    targetProperties: { tone: 'info', icon: '💡' },
    command: { type: 'InsertBlockAfter', blockType: 'core.callout', properties: { tone: 'info', icon: '💡' } },
  },
  {
    id: 'code',
    label: 'Code',
    description: 'Capture a code snippet',
    icon: '</>',
    keywords: 'code snippet pre rust ts',
    targetBlockType: 'core.code',
    targetProperties: { language: 'typescript' },
    command: { type: 'InsertBlockAfter', blockType: 'core.code', properties: { language: 'typescript' } },
  },
  {
    id: 'divider',
    label: 'Divider',
    description: 'Visually divide blocks',
    icon: '―',
    keywords: 'divider hr line separator',
    targetBlockType: 'core.divider',
    command: { type: 'InsertBlockAfter', blockType: 'core.divider' },
  },
  {
    id: 'table',
    label: 'Table',
    description: 'Add simple tabular rows and columns',
    icon: '⊞',
    keywords: 'table grid spreadsheet matrix',
    targetBlockType: 'core.table',
    targetProperties: {
      columns: 2,
      has_header_row: true,
      rows: [
        ['Column 1', 'Column 2'],
        ['', ''],
      ],
    },
    command: {
      type: 'InsertBlockAfter',
      blockType: 'core.table',
      properties: {
        columns: 2,
        has_header_row: true,
        rows: [
          ['Column 1', 'Column 2'],
          ['', ''],
        ],
      },
    },
  },
  {
    id: 'bookmark',
    label: 'Bookmark',
    description: 'Save a web link preview card',
    icon: '🔗',
    keywords: 'bookmark link embed url card',
    targetBlockType: 'core.bookmark',
    targetProperties: { url: 'https://example.com', title: 'Web Bookmark' },
    command: {
      type: 'InsertBlockAfter',
      blockType: 'core.bookmark',
      properties: { url: 'https://example.com', title: 'Web Bookmark' },
    },
  },
  {
    id: 'image',
    label: 'Image',
    description: 'Embed an image with caption',
    icon: '🖼',
    keywords: 'image photo picture media',
    targetBlockType: 'core.image',
    targetProperties: { asset_id: 'img_placeholder', alt: 'Embedded image', caption: '' },
    command: {
      type: 'InsertBlockAfter',
      blockType: 'core.image',
      properties: { asset_id: 'img_placeholder', alt: 'Embedded image', caption: '' },
    },
  },
  {
    id: 'file',
    label: 'File',
    description: 'Attach a document reference',
    icon: '📎',
    keywords: 'file attachment pdf download',
    targetBlockType: 'core.file',
    targetProperties: {
      asset_id: 'file_placeholder',
      file_name: 'attachment.pdf',
      mime: 'application/pdf',
      byte_size: 24576,
    },
    command: {
      type: 'InsertBlockAfter',
      blockType: 'core.file',
      properties: {
        asset_id: 'file_placeholder',
        file_name: 'attachment.pdf',
        mime: 'application/pdf',
        byte_size: 24576,
      },
    },
  },
];

/** Filters built-in and custom slash menu entries deterministically by query substring. */
export function filterSlashItems(
  items: readonly SlashCommandItem[],
  query: string,
): SlashCommandItem[] {
  const q = query.trim().toLowerCase();
  if (!q) return [...items];
  return items.filter(
    (item) =>
      item.label.toLowerCase().includes(q) ||
      item.keywords.toLowerCase().includes(q) ||
      item.id.toLowerCase().includes(q) ||
      (item.description ? item.description.toLowerCase().includes(q) : false),
  );
}
