import assert from 'node:assert/strict';

import { createEditor } from '../../../../packages/react-native/src/public/createEditor.ts';
import { getInternalEditorAccess } from '../../../../packages/react-native/src/public/internalAccess.ts';
import { RavzSdkError } from '../../../../packages/react-native/src/types/wire.ts';
import { nativeHost, readJson } from './helpers.mjs';

export function runImeCompositionViaFfi() {
  const data = readJson('contracts/vectors/editor/ime-composition/v1-ime-composition.json');
  let count = 0;

  for (const vec of data.vectors) {
    count += 1;
    const ed = createEditor({ emptyDocument: true, seed: 88, manualClockMs: 1000, nativeHost });
    const ordinalToId = new Map();
    let nextOrdinal = 1;

    try {
      for (let i = 0; i < vec.steps.length; i++) {
        const s = vec.steps[i];
        const exec = () => {
          switch (s.intent) {
            case 'insert_block_paragraph': {
              const cs = ed.dispatchCommand({ type: 'InsertBlockAfter', blockType: 'core.paragraph' });
              for (const id of cs.insertedBlocks) {
                ordinalToId.set(nextOrdinal++, id);
              }
              break;
            }
            case 'insert_text':
              ed.dispatchIntent({ type: 'InsertText', text: s.text });
              break;
            case 'start_composition':
              getInternalEditorAccess(ed).adapter.startComposition(ordinalToId.get(s.block), s.utf16Offset);
              break;
            case 'update_composition':
              getInternalEditorAccess(ed).adapter.updateComposition(s.text, s.selectionUtf16);
              break;
            case 'split_conflict':
              ed.dispatchCommand({ type: 'SplitBlockAtSelection' });
              break;
            case 'commit_composition':
              getInternalEditorAccess(ed).adapter.commitComposition(s.finalText);
              break;
            case 'cancel_composition':
              getInternalEditorAccess(ed).adapter.cancelComposition();
              break;
            case 'set_cursor_utf16':
              ed.setSelection({
                kind: 'collapsed',
                blockId: ordinalToId.get(s.block),
                offsetUtf16: s.utf16Offset,
              });
              break;
            case 'delete_backward_grapheme':
              ed.dispatchIntent({ type: 'DeleteBackward', unit: 'grapheme' });
              break;
            case 'replace_range_utf16':
              ed.dispatchIntent({
                type: 'ReplaceRange',
                blockId: ordinalToId.get(s.block),
                startUtf16: s.startUtf16,
                endUtf16: s.endUtf16,
                text: s.text,
              });
              break;
            case 'undo':
              ed.undo();
              break;
            case 'redo':
              ed.redo();
              break;
            default:
              throw new Error(`Unknown IME step ${s.intent}`);
          }
        };

        if (s.expectError) {
          assert.throws(
            exec,
            (err) => err instanceof RavzSdkError && err.code === s.expectError,
            `${vec.id} step ${i}: expected ${s.expectError}`,
          );
        } else {
          exec();
        }
      }

      const b1 = ordinalToId.get(1);
      assert.equal(ed.getBlock(b1).plainText, vec.expectedPlainText, `${vec.id}: plainText`);
      assert.equal(ed.getToolbarState().undoLen, vec.expectedUndoCount, `${vec.id}: undoLen`);
    } finally {
      ed.destroy();
    }
  }
  return count;
}
