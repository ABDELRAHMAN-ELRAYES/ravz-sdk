import type { ToolbarItemSpec } from '../../types/ui';
import type { MarkKindName } from '../../types/wire';

export type { ToolbarItemSpec };

export const INLINE_MARKS: ReadonlyArray<{
  readonly mark: MarkKindName;
  readonly label: string;
  readonly title: string;
  readonly fontStyle?: 'italic';
  readonly textDecoration?: string;
}> = [
  { mark: 'bold', label: 'B', title: 'Bold (⌘B)' },
  { mark: 'italic', label: 'I', title: 'Italic (⌘I)', fontStyle: 'italic' },
  { mark: 'underline', label: 'U', title: 'Underline (⌘U)', textDecoration: 'underline' },
  { mark: 'strikethrough', label: 'S', title: 'Strikethrough (⌘⇧X)', textDecoration: 'line-through' },
  { mark: 'code', label: '</>', title: 'Inline code (⌘E)' },
];
