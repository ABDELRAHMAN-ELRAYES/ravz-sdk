import type { BlockSnapshot } from '../types/wire';

export interface BlockAccessibilityProps {
  readonly accessible: boolean;
  readonly accessibilityRole: 'none' | 'button' | 'link' | 'header' | 'image' | 'text' | 'checkbox' | 'summary';
  readonly accessibilityLabel: string;
  readonly accessibilityHint?: string;
  readonly accessibilityState?: {
    checked?: boolean;
    expanded?: boolean;
    selected?: boolean;
  };
}

export function formatFileSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

/**
 * Generates semantic VoiceOver / TalkBack properties (`A11Y-001`) for any canonical block.
 */
export function buildBlockAccessibilityProps(
  block: BlockSnapshot,
  selected: boolean,
  siblingIndex?: number,
): BlockAccessibilityProps {
  switch (block.blockType) {
    case 'core.heading': {
      const level = typeof block.properties.level === 'number' ? block.properties.level : 1;
      return {
        accessible: true,
        accessibilityRole: 'header',
        accessibilityLabel: `Heading ${level}: ${block.plainText}`,
        accessibilityState: { selected },
      };
    }
    case 'core.todo_item': {
      const checked = block.properties.checked === true;
      return {
        accessible: true,
        accessibilityRole: 'checkbox',
        accessibilityLabel: block.plainText || 'To-do item',
        accessibilityHint: 'Double tap to toggle completion',
        accessibilityState: { checked, selected },
      };
    }
    case 'core.toggle': {
      const collapsed = block.properties.collapsed_default === true;
      return {
        accessible: true,
        accessibilityRole: 'button',
        accessibilityLabel: block.plainText || 'Toggle section',
        accessibilityHint: 'Double tap to expand or collapse nested blocks',
        accessibilityState: { expanded: !collapsed, selected },
      };
    }
    case 'core.image': {
      const alt = typeof block.properties.alt === 'string' && block.properties.alt.length > 0
        ? block.properties.alt
        : 'Image block';
      return {
        accessible: true,
        accessibilityRole: 'image',
        accessibilityLabel: alt,
        accessibilityState: { selected },
      };
    }
    case 'core.file': {
      const title =
        typeof block.properties.file_name === 'string' && block.properties.file_name.length > 0
          ? block.properties.file_name
          : typeof block.properties.title === 'string'
            ? block.properties.title
            : 'Attachment';
      const sizeBytes =
        typeof block.properties.byte_size === 'number'
          ? block.properties.byte_size
          : typeof block.properties.size_bytes === 'number'
            ? block.properties.size_bytes
            : 0;
      return {
        accessible: true,
        accessibilityRole: 'button',
        accessibilityLabel: `${title} (${formatFileSize(sizeBytes)})`,
        accessibilityState: { selected },
      };
    }
    case 'core.bookmark': {
      const title =
        typeof block.properties.title === 'string' && block.properties.title.length > 0
          ? block.properties.title
          : typeof block.properties.url === 'string'
            ? block.properties.url
            : 'Bookmark';
      return {
        accessible: true,
        accessibilityRole: 'link',
        accessibilityLabel: `Bookmark: ${title}`,
        accessibilityState: { selected },
      };
    }
    case 'core.table': {
      const cols = typeof block.properties.columns === 'number' ? block.properties.columns : 2;
      return {
        accessible: true,
        accessibilityRole: 'summary',
        accessibilityLabel: `Table with ${cols} columns`,
        accessibilityState: { selected },
      };
    }
    case 'core.divider':
      return {
        accessible: true,
        accessibilityRole: 'summary',
        accessibilityLabel: 'Section divider',
        accessibilityState: { selected },
      };
    case 'core.bullet_list_item':
      return {
        accessible: true,
        accessibilityRole: 'text',
        accessibilityLabel: `Bullet item: ${block.plainText}`,
        accessibilityState: { selected },
      };
    case 'core.numbered_list_item':
      return {
        accessible: true,
        accessibilityRole: 'text',
        accessibilityLabel: `Item ${(siblingIndex ?? 0) + 1}: ${block.plainText}`,
        accessibilityState: { selected },
      };
    case 'core.code': {
      const lang = typeof block.properties.language === 'string' ? block.properties.language : 'plain text';
      return {
        accessible: true,
        accessibilityRole: 'text',
        accessibilityLabel: `Code block in ${lang}: ${block.plainText}`,
        accessibilityState: { selected },
      };
    }
    default:
      return {
        accessible: true,
        accessibilityRole: 'text',
        accessibilityLabel: block.plainText || block.blockType,
        accessibilityState: { selected },
      };
  }
}

export function buildStructuralAnnouncement(
  action: 'moved' | 'deleted' | 'inserted' | 'undone' | 'redone',
  label: string,
): string {
  switch (action) {
    case 'moved':
      return `Moved ${label}`;
    case 'deleted':
      return `Deleted ${label}`;
    case 'inserted':
      return `Inserted ${label}`;
    case 'undone':
      return `Undid ${label}`;
    case 'redone':
      return `Redid ${label}`;
  }
}
