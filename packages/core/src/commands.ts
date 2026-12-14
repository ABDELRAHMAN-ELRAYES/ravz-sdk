/**
 * Typed command & intent builders (`@ravz/core/commands.ts`, §13.5).
 */

import type {
  CommandPayload,
  DeleteUnitWire,
  IntentPayload,
  MarkKindWire,
  WireOffset,
} from './generated/protocol';

export const commands = {
  insertText(text: string): CommandPayload {
    return { name: 'InsertText', text };
  },
  deleteBackward(): CommandPayload {
    return { name: 'DeleteBackward' };
  },
  deleteForward(): CommandPayload {
    return { name: 'DeleteForward' };
  },
  toggleMark(mark: MarkKindWire): CommandPayload {
    return { name: 'ToggleMark', mark };
  },
  applyMark(
    mark:
      | { readonly kind: 'bold' | 'italic' | 'underline' | 'strikethrough' | 'code' }
      | { readonly kind: 'textColor' | 'highlight'; readonly color: string }
      | { readonly kind: 'link'; readonly href: string; readonly title?: string },
  ): CommandPayload {
    return { name: 'ApplyMark', mark } as unknown as CommandPayload;
  },
  applyTextColor(color: string): CommandPayload {
    return { name: 'ApplyMark', mark: { kind: 'textColor', color } } as unknown as CommandPayload;
  },
  applyHighlight(color: string): CommandPayload {
    return { name: 'ApplyMark', mark: { kind: 'highlight', color } } as unknown as CommandPayload;
  },
  removeMark(mark: MarkKindWire): CommandPayload {
    return { name: 'RemoveMark', mark };
  },
  applyLink(href: string, title?: string): CommandPayload {
    return title !== undefined ? { name: 'ApplyLink', href, title } : { name: 'ApplyLink', href };
  },
  removeLink(): CommandPayload {
    return { name: 'RemoveLink' };
  },
  insertBlockBefore(
    blockType: string,
    targetBlockId?: string | null,
    properties?: Record<string, unknown>,
  ): CommandPayload {
    return {
      name: 'InsertBlockBefore',
      blockType,
      ...(targetBlockId !== undefined ? { targetBlockId } : {}),
      ...(properties !== undefined ? { properties } : {}),
    };
  },
  insertBlockAfter(blockType: string, properties?: Record<string, unknown>): CommandPayload {
    return properties !== undefined
      ? { name: 'InsertBlockAfter', blockType, properties }
      : { name: 'InsertBlockAfter', blockType };
  },
  insertBlockAfterTarget(
    targetBlockId: string,
    blockType: string,
    properties?: Record<string, unknown>,
  ): CommandPayload {
    return properties !== undefined
      ? { name: 'InsertBlockAfterTarget', targetBlockId, blockType, properties }
      : { name: 'InsertBlockAfterTarget', targetBlockId, blockType };
  },
  deleteBlocks(blockIds: readonly string[]): CommandPayload {
    return { name: 'DeleteBlocks', blockIds };
  },
  duplicateBlocks(blockIds: readonly string[]): CommandPayload {
    return { name: 'DuplicateBlocks', blockIds };
  },
  moveBlock(
    blockId: string,
    newParent?: string | null,
    afterSibling?: string | null,
  ): CommandPayload {
    return {
      name: 'MoveBlock',
      blockId,
      ...(newParent !== undefined ? { newParent } : {}),
      ...(afterSibling !== undefined ? { afterSibling } : {}),
    };
  },
  moveBlocks(
    blockIds: readonly string[],
    newParent?: string | null,
    afterSibling?: string | null,
  ): CommandPayload {
    return {
      name: 'MoveBlocks',
      blockIds,
      ...(newParent !== undefined ? { newParent } : {}),
      ...(afterSibling !== undefined ? { afterSibling } : {}),
    } as unknown as CommandPayload;
  },
  moveBlockUp(blockId: string): CommandPayload {
    return { name: 'MoveBlockUp', blockId };
  },
  moveBlockDown(blockId: string): CommandPayload {
    return { name: 'MoveBlockDown', blockId };
  },
  changeBlockType(
    blockId: string,
    newType: string,
    newProperties?: Record<string, unknown>,
    childPolicy?: 'rejectIfDisallowed' | 'liftToParent' | 'cascadeDelete',
  ): CommandPayload {
    return {
      name: 'ChangeBlockType',
      blockId,
      newType,
      ...(newProperties !== undefined ? { newProperties } : {}),
      ...(childPolicy !== undefined ? { childPolicy } : {}),
    };
  },
  transformBlocks(
    blockIds: readonly string[],
    newType: string,
    newProperties?: Record<string, unknown>,
    childPolicy?: 'rejectIfDisallowed' | 'liftToParent' | 'cascadeDelete',
  ): CommandPayload {
    return {
      name: 'TransformBlocks',
      blockIds,
      newType,
      ...(newProperties !== undefined ? { newProperties } : {}),
      ...(childPolicy !== undefined ? { childPolicy } : {}),
    } as unknown as CommandPayload;
  },
  updateBlockProperties(blockId: string, patch: Record<string, unknown>): CommandPayload {
    return { name: 'UpdateBlockProperties', blockId, patch };
  },
  executeSlashCommand(params: {
    readonly blockId: string;
    readonly slashStartUtf16: number;
    readonly slashEndUtf16: number;
    readonly blockType?: string | null;
    readonly properties?: Record<string, unknown>;
    readonly customCommand?: string | null;
    readonly customArgs?: Record<string, unknown>;
  }): CommandPayload {
    return {
      name: 'ExecuteSlashCommand',
      blockId: params.blockId,
      slashStartUtf16: params.slashStartUtf16,
      slashEndUtf16: params.slashEndUtf16,
      ...(params.blockType !== undefined ? { blockType: params.blockType } : {}),
      ...(params.properties !== undefined ? { properties: params.properties } : {}),
      ...(params.customCommand !== undefined ? { customCommand: params.customCommand } : {}),
      ...(params.customArgs !== undefined ? { customArgs: params.customArgs } : {}),
    };
  },
  splitBlock(): CommandPayload {
    return { name: 'SplitBlockAtSelection' };
  },
  mergeWithPrevious(): CommandPayload {
    return { name: 'MergeWithPreviousBlock' };
  },
  indentBlock(blockId: string): CommandPayload {
    return { name: 'IndentBlock', blockId };
  },
  outdentBlock(blockId: string): CommandPayload {
    return { name: 'OutdentBlock', blockId };
  },
  toggleTodo(blockId: string): CommandPayload {
    return { name: 'ToggleTodo', blockId };
  },
  toggleCollapse(blockId: string): CommandPayload {
    return { name: 'ToggleCollapse', blockId };
  },
  undo(): CommandPayload {
    return { name: 'Undo' };
  },
  redo(): CommandPayload {
    return { name: 'Redo' };
  },
  custom(customName: string, args?: Record<string, unknown>): CommandPayload {
    return args !== undefined ? { name: 'Custom', customName, args } : { name: 'Custom', customName };
  },
} as const;

export const intents = {
  insertText(text: string): IntentPayload {
    return { intentKind: 'insert_text', text };
  },
  deleteBackward(unit: DeleteUnitWire = 'grapheme'): IntentPayload {
    return { intentKind: 'delete_backward', unit };
  },
  deleteForward(unit: DeleteUnitWire = 'grapheme'): IntentPayload {
    return { intentKind: 'delete_forward', unit };
  },
  insertParagraph(): IntentPayload {
    return { intentKind: 'insert_paragraph' };
  },
  insertHardBreak(): IntentPayload {
    return { intentKind: 'insert_hard_break' };
  },
  replaceRange(blockId: string, start: WireOffset, end: WireOffset, text: string): IntentPayload {
    return { intentKind: 'replace_range', blockId, start, end, text };
  },
  startComposition(blockId: string, offset: WireOffset): IntentPayload {
    return { intentKind: 'start_composition', blockId, offset };
  },
  updateComposition(text: string, selectionUtf16: number): IntentPayload {
    return { intentKind: 'update_composition', text, selectionUtf16 };
  },
  commitComposition(finalText: string): IntentPayload {
    return { intentKind: 'commit_composition', finalText };
  },
  cancelComposition(): IntentPayload {
    return { intentKind: 'cancel_composition' };
  },
  pastePlainText(text: string): IntentPayload {
    return { intentKind: 'paste_plain_text', text };
  },
  pasteSlice(sliceJson: string): IntentPayload {
    return { intentKind: 'paste_slice', sliceJson };
  },
} as const;
