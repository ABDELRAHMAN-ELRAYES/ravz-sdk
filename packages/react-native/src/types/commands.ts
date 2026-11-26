import type { BlockIdString, ChildConversionPolicyName, MarkKindName, ParentKey } from './primitives';
import type { MarkSnapshot, PropertyValueJson } from './primitives';
import type { WireSegmentInput } from './slice';

export type CommandInput =
  | { type: 'InsertText'; text: string }
  | { type: 'DeleteBackward' }
  | { type: 'DeleteForward' }
  | { type: 'ToggleMark'; mark: MarkKindName }
  | { type: 'ApplyMark'; mark: MarkSnapshot }
  | { type: 'RemoveMark'; mark: MarkKindName }
  | { type: 'ApplyLink'; href: string; title?: string | null }
  | { type: 'RemoveLink' }
  | {
      type: 'InsertBlockBefore';
      targetBlockId?: BlockIdString | null;
      blockType: string;
      properties?: Record<string, PropertyValueJson> | null;
    }
  | {
      type: 'InsertBlockAfter';
      targetBlockId?: BlockIdString | null;
      blockType: string;
      properties?: Record<string, PropertyValueJson> | null;
    }
  | {
      type: 'InsertChildBlock';
      parentBlockId: BlockIdString;
      blockType: string;
      properties?: Record<string, PropertyValueJson> | null;
    }
  | { type: 'DeleteSelectionOrBlock' }
  | { type: 'DeleteBlocks'; blockIds: BlockIdString[] }
  | { type: 'DuplicateBlocks'; blockIds?: BlockIdString[] }
  | { type: 'SplitBlockAtSelection' }
  | { type: 'MergeWithPreviousBlock' }
  | {
      type: 'MoveBlock';
      blockId: BlockIdString;
      newParent: ParentKey | null;
      afterSibling?: BlockIdString | null;
    }
  | {
      type: 'MoveBlocks';
      blockIds: BlockIdString[];
      newParent: ParentKey | null;
      afterSibling?: BlockIdString | null;
    }
  | { type: 'MoveBlockUp'; blockId: BlockIdString }
  | { type: 'MoveBlockDown'; blockId: BlockIdString }
  | {
      type: 'ChangeBlockType';
      blockId: BlockIdString;
      newType: string;
      newProperties?: Record<string, PropertyValueJson> | null;
      childPolicy?: ChildConversionPolicyName;
    }
  | {
      type: 'TransformBlocks';
      blockIds: BlockIdString[];
      newType: string;
      newProperties?: Record<string, PropertyValueJson> | null;
      childPolicy?: ChildConversionPolicyName;
    }
  | {
      type: 'ReplaceBlock';
      blockId: BlockIdString;
      blockType: string;
      properties?: Record<string, PropertyValueJson> | null;
      content?: WireSegmentInput[] | null;
    }
  | {
      type: 'ExecuteSlashCommand';
      blockId: BlockIdString;
      slashStartUtf16: number;
      slashEndUtf16: number;
      blockType?: string | null;
      properties?: Record<string, PropertyValueJson> | null;
      customCommand?: string | null;
      customArgs?: Record<string, PropertyValueJson> | null;
    }
  | { type: 'IndentBlock'; blockId: BlockIdString }
  | { type: 'OutdentBlock'; blockId: BlockIdString }
  | { type: 'ToggleTodo'; blockId: BlockIdString }
  | { type: 'ToggleCollapse'; blockId: BlockIdString }
  | { type: 'Undo' }
  | { type: 'Redo' }
  | {
      type: 'InsertInlineNode';
      kind: string;
      attrs?: Record<string, boolean | number | string>;
    }
  | {
      type: 'UpdateBlockProperties';
      blockId: BlockIdString;
      patch: Record<string, PropertyValueJson>;
    }
  | {
      type: 'UpdateBlockContent';
      blockId: BlockIdString;
      content: WireSegmentInput[];
    }
  | {
      type: 'UpdateDocumentMetadata';
      patch: Record<string, PropertyValueJson>;
    }
  | { type: 'Custom'; name: string; args?: Record<string, PropertyValueJson> };
