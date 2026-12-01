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
  removeMark(mark: MarkKindWire): CommandPayload {
    return { name: 'RemoveMark', mark };
  },
  applyLink(href: string, title?: string): CommandPayload {
    return title !== undefined ? { name: 'ApplyLink', href, title } : { name: 'ApplyLink', href };
  },
  removeLink(): CommandPayload {
    return { name: 'RemoveLink' };
  },
  insertBlockAfter(blockType: string, properties?: Record<string, unknown>): CommandPayload {
    return properties !== undefined
      ? { name: 'InsertBlockAfter', blockType, properties }
      : { name: 'InsertBlockAfter', blockType };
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
} as const;
