import { BlockRendererRegistry } from '../BlockRendererRegistry';
import { UnknownBlockFallback } from '../UnknownBlockFallback';
import { CodeBlock } from './codeBlock';
import { BulletedListItemBlock, NumberedListItemBlock, ToDoListItemBlock } from './listBlocks';
import { BookmarkBlock, FileBlock, ImageBlock } from './mediaBlocks';
import { DividerBlock, TableBlock, ToggleBlock } from './structuralBlocks';
import { CalloutBlock, HeadingBlock, ParagraphBlock, QuoteBlock } from './textBlocks';

export { CalloutBlock, HeadingBlock, ParagraphBlock, QuoteBlock } from './textBlocks';
export { BulletedListItemBlock, NumberedListItemBlock, ToDoListItemBlock } from './listBlocks';
export { DividerBlock, TableBlock, ToggleBlock } from './structuralBlocks';
export { CodeBlock } from './codeBlock';
export { BookmarkBlock, FileBlock, ImageBlock } from './mediaBlocks';

export function createDefaultRendererRegistry(): BlockRendererRegistry {
  const registry = new BlockRendererRegistry();
  registry.register('core.paragraph', ParagraphBlock);
  registry.register('core.heading', HeadingBlock);
  registry.register('core.bullet_list_item', BulletedListItemBlock);
  registry.register('core.numbered_list_item', NumberedListItemBlock);
  registry.register('core.todo_item', ToDoListItemBlock);
  registry.register('core.quote', QuoteBlock);
  registry.register('core.callout', CalloutBlock);
  registry.register('core.toggle', ToggleBlock);
  registry.register('core.divider', DividerBlock);
  registry.register('core.image', ImageBlock);
  registry.register('core.file', FileBlock);
  registry.register('core.code', CodeBlock);
  registry.register('core.bookmark', BookmarkBlock);
  registry.register('core.table', TableBlock);
  registry.setFallback(UnknownBlockFallback);
  return registry;
}
