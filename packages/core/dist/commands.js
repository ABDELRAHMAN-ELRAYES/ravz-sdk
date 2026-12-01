/**
 * Typed command & intent builders (`@ravz/core/commands.ts`, §13.5).
 */
export const commands = {
    insertText(text) {
        return { name: 'InsertText', text };
    },
    deleteBackward() {
        return { name: 'DeleteBackward' };
    },
    deleteForward() {
        return { name: 'DeleteForward' };
    },
    toggleMark(mark) {
        return { name: 'ToggleMark', mark };
    },
    removeMark(mark) {
        return { name: 'RemoveMark', mark };
    },
    applyLink(href, title) {
        return title !== undefined ? { name: 'ApplyLink', href, title } : { name: 'ApplyLink', href };
    },
    removeLink() {
        return { name: 'RemoveLink' };
    },
    insertBlockAfter(blockType, properties) {
        return properties !== undefined
            ? { name: 'InsertBlockAfter', blockType, properties }
            : { name: 'InsertBlockAfter', blockType };
    },
    splitBlock() {
        return { name: 'SplitBlockAtSelection' };
    },
    mergeWithPrevious() {
        return { name: 'MergeWithPreviousBlock' };
    },
    indentBlock(blockId) {
        return { name: 'IndentBlock', blockId };
    },
    outdentBlock(blockId) {
        return { name: 'OutdentBlock', blockId };
    },
    toggleTodo(blockId) {
        return { name: 'ToggleTodo', blockId };
    },
    toggleCollapse(blockId) {
        return { name: 'ToggleCollapse', blockId };
    },
    undo() {
        return { name: 'Undo' };
    },
    redo() {
        return { name: 'Redo' };
    },
    custom(customName, args) {
        return args !== undefined ? { name: 'Custom', customName, args } : { name: 'Custom', customName };
    },
};
export const intents = {
    insertText(text) {
        return { intentKind: 'insert_text', text };
    },
    deleteBackward(unit = 'grapheme') {
        return { intentKind: 'delete_backward', unit };
    },
    deleteForward(unit = 'grapheme') {
        return { intentKind: 'delete_forward', unit };
    },
    insertParagraph() {
        return { intentKind: 'insert_paragraph' };
    },
    insertHardBreak() {
        return { intentKind: 'insert_hard_break' };
    },
    replaceRange(blockId, start, end, text) {
        return { intentKind: 'replace_range', blockId, start, end, text };
    },
    startComposition(blockId, offset) {
        return { intentKind: 'start_composition', blockId, offset };
    },
    updateComposition(text, selectionUtf16) {
        return { intentKind: 'update_composition', text, selectionUtf16 };
    },
    commitComposition(finalText) {
        return { intentKind: 'commit_composition', finalText };
    },
    cancelComposition() {
        return { intentKind: 'cancel_composition' };
    },
    pastePlainText(text) {
        return { intentKind: 'paste_plain_text', text };
    },
};
