/**
 * Typed command & intent builders (`@ravz/core/commands.ts`, §13.5).
 */
import type { CommandPayload, DeleteUnitWire, IntentPayload, MarkKindWire, WireOffset } from './generated/protocol.js';
export declare const commands: {
    readonly insertText: (text: string) => CommandPayload;
    readonly deleteBackward: () => CommandPayload;
    readonly deleteForward: () => CommandPayload;
    readonly toggleMark: (mark: MarkKindWire) => CommandPayload;
    readonly removeMark: (mark: MarkKindWire) => CommandPayload;
    readonly applyLink: (href: string, title?: string) => CommandPayload;
    readonly removeLink: () => CommandPayload;
    readonly insertBlockAfter: (blockType: string, properties?: Record<string, unknown>) => CommandPayload;
    readonly splitBlock: () => CommandPayload;
    readonly mergeWithPrevious: () => CommandPayload;
    readonly indentBlock: (blockId: string) => CommandPayload;
    readonly outdentBlock: (blockId: string) => CommandPayload;
    readonly toggleTodo: (blockId: string) => CommandPayload;
    readonly toggleCollapse: (blockId: string) => CommandPayload;
    readonly undo: () => CommandPayload;
    readonly redo: () => CommandPayload;
    readonly custom: (customName: string, args?: Record<string, unknown>) => CommandPayload;
};
export declare const intents: {
    readonly insertText: (text: string) => IntentPayload;
    readonly deleteBackward: (unit?: DeleteUnitWire) => IntentPayload;
    readonly deleteForward: (unit?: DeleteUnitWire) => IntentPayload;
    readonly insertParagraph: () => IntentPayload;
    readonly insertHardBreak: () => IntentPayload;
    readonly replaceRange: (blockId: string, start: WireOffset, end: WireOffset, text: string) => IntentPayload;
    readonly startComposition: (blockId: string, offset: WireOffset) => IntentPayload;
    readonly updateComposition: (text: string, selectionUtf16: number) => IntentPayload;
    readonly commitComposition: (finalText: string) => IntentPayload;
    readonly cancelComposition: () => IntentPayload;
    readonly pastePlainText: (text: string) => IntentPayload;
};
